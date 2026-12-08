import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";

import { ensureVite, Session, startDisplay, startDriver } from "./ui-env.mjs";

const ROLES = new Map([
  ["top", "top"], ["jungle", "jungle"], ["mid", "mid"], ["bottom", "bottom"], ["support", "support"],
  ["aram", "aram"], ["mayhem", "aramMayhem"], ["aramMayhem", "aramMayhem"],
]);
const OUT_DIR = resolve("fixtures/explore");
const CARGO = { ...process.env, PATH: `${process.env.HOME ?? ""}/.cargo/bin:${process.env.PATH ?? ""}` };

const slug = (name) => name.normalize("NFD").replaceAll(/[^a-z0-9]/giu, "").toLowerCase();

function parseTarget(arg) {
  const [champion, rawRole = "mid", opponent = null] = arg.split("/");
  const role = ROLES.get(rawRole);
  if (champion === undefined || champion === "" || role === undefined) {
    throw new Error(`cible invalide « ${arg} » : Champion/rôle[/Adversaire], rôle parmi ${[...ROLES.keys()].join(", ")}`);
  }
  return { champion, role, opponent };
}

async function invoke(session, cmd, args = {}) {
  const script = `const done = arguments[arguments.length - 1];
    window.__TAURI_INTERNALS__.invoke(arguments[0], arguments[1]).then((value) => done({ value }), (error) => done({ error: String(error) }));`;
  let last = "";
  for (let attempt = 0; attempt < 20; attempt += 1) {
    const reply = await session.runAsync(script, cmd, args);
    if (reply.value !== undefined) {
      return reply.value;
    }
    last = reply.error;
    await sleep(1500);
  }
  throw new Error(`${cmd} : ${last}`);
}

const targets = process.argv.slice(2).map(parseTarget);
if (targets.length === 0) {
  console.error("usage : pnpm fixtures:record Corki/mid Corki/mid/Irelia Corki/aram");
  process.exit(2);
}

execFileSync("cargo", ["build", "-q", "-p", "scio"], { stdio: "inherit", env: CARGO });
await ensureVite();
const display = await startDisplay();
const home = mkdtempSync(join(tmpdir(), "scio-record-"));
const driver = await startDriver(`${process.env.HOME ?? ""}/.cargo/bin/tauri-driver`, ["--port", "4480", "--native-port", "4481"], 4480, {
  HOME: home,
  XDG_CONFIG_HOME: join(home, ".config"),
  XDG_DATA_HOME: join(home, ".local/share"),
  XDG_CACHE_HOME: join(home, ".cache"),
  DISPLAY: display,
  GDK_BACKEND: "x11",
  WEBKIT_DISABLE_DMABUF_RENDERER: "1",
  WEBKIT_DISABLE_COMPOSITING_MODE: "1",
});
const session = await Session.open(driver, { "tauri:options": { application: resolve("target/debug/scio") } });
try {
  await session.waitFor("body", 30_000);
  mkdirSync(OUT_DIR, { recursive: true });
  for (const target of targets) {
    const result = await invoke(session, "explore_champion", target);
    const file = join(OUT_DIR, `${slug(result.champion)}-${target.role}${result.opponent === null ? "" : `-vs-${slug(result.opponent)}`}.json`);
    writeFileSync(file, `${JSON.stringify(result, null, 2)}\n`);
    console.log(`${file} : ${String(result.games)} parties, ${String(result.matchups.length)} matchups`);
  }
  for (const [cmd, name] of [["list_champions", "champions"], ["get_icon_manifest", "icons"]]) {
    writeFileSync(resolve(`fixtures/${name}.json`), `${JSON.stringify(await invoke(session, cmd), null, 1)}\n`);
  }
} finally {
  await session.close().catch(() => undefined);
  rmSync(home, { recursive: true, force: true });
}
process.exit(0);
