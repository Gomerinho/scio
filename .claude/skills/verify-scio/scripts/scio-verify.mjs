#!/usr/bin/env node
import { spawn, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { appendFileSync, closeSync, cpSync, existsSync, mkdirSync, openSync, readdirSync, readFileSync, readlinkSync, rmSync, statSync, writeFileSync } from "node:fs";
import { createServer } from "node:net";
import { homedir, tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

const SCRIPTS = dirname(fileURLToPath(import.meta.url));
const ROOT = resolve(SCRIPTS, "../../../..");
const HASH = createHash("sha256").update(ROOT).digest("hex");
const PORT = 20000 + (Number.parseInt(HASH.slice(0, 6), 16) % 5000) * 2;
const DEV_URL = `http://localhost:${PORT}`;
const RUN = join(tmpdir(), `scio-verify-${HASH.slice(0, 8)}`);
const STATE = join(RUN, "state.json");
const APP_HOME = join(RUN, "home");
const CONFIG = join(APP_HOME, ".config/dev.gomerinho.scio/config.toml");
const LOGS = join(APP_HOME, ".local/share/dev.gomerinho.scio/logs");
const EVIDENCE_ROOT = join(ROOT, "target/verify-scio");
const BINARY = join(ROOT, "target/debug/scio");
const MARKER = `SCIO_VERIFY_RUN=${RUN}`;
const ELEMENT = "element-6066-11e4-a52e-4f735466cecf";
const KEYS = { Control: "\uE009", Alt: "\uE00A", Shift: "\uE008", Enter: "\uE007", Escape: "\uE00C", Tab: "\uE004", Backspace: "\uE003", ArrowLeft: "\uE012", ArrowRight: "\uE014" };
const F_KEY = /^F([1-9]|1[0-2])$/;
const CARGO_ENV = {
  ...process.env,
  PATH: `${join(homedir(), ".cargo/bin")}:${process.env.PATH}`,
  TAURI_CONFIG: JSON.stringify({ build: { devUrl: DEV_URL } }),
};

const { values: opts, positionals } = parseArgs({
  allowPositionals: true,
  options: {
    window: { type: "string", default: "main" },
    in: { type: "string" },
    nth: { type: "string" },
    right: { type: "boolean", default: false },
    gone: { type: "boolean", default: false },
    root: { type: "boolean", default: false },
    live: { type: "boolean", default: false },
    timeout: { type: "string", default: "10000" },
  },
});

const sleep = (ms) => new Promise((done) => { setTimeout(done, ms); });
const fail = (message) => { throw new Error(message); };
const fold = (text) => text.replaceAll(/\s+/g, " ").toLowerCase();
const readIf = (path) => (existsSync(path) ? readFileSync(path, "utf8") : "");
const appLog = () => (existsSync(LOGS) ? readdirSync(LOGS).map((file) => readFileSync(join(LOGS, file), "utf8")).join("") : "");
const runLog = (name) => readIf(join(RUN, `${name}.log`));

function readState() {
  return existsSync(STATE) ? JSON.parse(readFileSync(STATE, "utf8")) : fail("aucune instance : lancer `launch`");
}

function ownedProcesses() {
  return readdirSync("/proc").filter((entry) => /^\d+$/.test(entry) && Number(entry) !== process.pid).flatMap((pid) => {
    try {
      const owned = readFileSync(`/proc/${pid}/environ`, "utf8").split("\0").includes(MARKER);
      const zombie = readFileSync(`/proc/${pid}/stat`, "utf8").split(") ")[1]?.startsWith("Z");
      return owned && !zombie ? [{ pid: Number(pid), exe: readlinkSync(`/proc/${pid}/exe`) }] : [];
    } catch {
      return [];
    }
  });
}

function saveState(state) {
  writeFileSync(STATE, JSON.stringify(state, null, 2));
}

async function until(label, timeoutMs, probe) {
  const deadline = Date.now() + timeoutMs;
  let last = null;
  while (Date.now() < deadline) {
    try {
      const value = await probe();
      if (value) {
        return value;
      }
    } catch (err) {
      last = err;
    }
    await sleep(150);
  }
  return fail(`délai dépassé (${timeoutMs} ms) : ${label}${last === null ? "" : ` — ${last.message}`}`);
}

function portFree(port) {
  return new Promise((done) => {
    const server = createServer();
    server.once("error", () => { done(false); });
    server.listen(port, "localhost", () => { server.close(() => { done(true); }); });
  });
}

function start(name, command, args, env = {}) {
  const log = openSync(join(RUN, `${name}.log`), "a");
  const child = spawn(command, args, {
    cwd: ROOT,
    detached: true,
    stdio: ["ignore", log, log],
    env: { ...process.env, SCIO_VERIFY_RUN: RUN, ...env },
  });
  closeSync(log);
  child.unref();
}

function runChecked(command, args, env = process.env) {
  const res = spawnSync(command, args, { cwd: ROOT, env, stdio: "inherit" });
  if (res.status !== 0) {
    fail(`${command} ${args.join(" ")} a échoué (${res.status ?? res.error?.message})`);
  }
}

async function http(method, path, body) {
  const init = body === undefined ? { method } : { method, body: JSON.stringify(body), headers: { "content-type": "application/json" } };
  const res = await fetch(`http://127.0.0.1:${PORT + 1}${path}`, init);
  const { value } = await res.json();
  return res.ok ? value : fail(`WebDriver ${path} : ${value?.error} ${value?.message ?? ""}`);
}

const call = (state, method, path, body) => http(method, `/session/${state.sessionId}${path}`, body);
const script = (state, source, ...args) => call(state, "POST", "/execute/sync", { script: source, args });

async function useWindow(state, name) {
  for (const handle of await call(state, "GET", "/window/handles")) {
    await call(state, "POST", "/window", { handle });
    const url = await call(state, "GET", "/url");
    if (url.includes("window=overlay") === (name === "overlay")) {
      return url;
    }
  }
  return fail(`fenêtre « ${name} » introuvable`);
}

const CONTROLS = `
const [name, scope] = arguments;
const norm = (s) => (s ?? "").replace(/\\s+/g, " ").trim();
const visible = (el) => el.getClientRects().length > 0 && getComputedStyle(el).visibility !== "hidden";
const names = (el) => [el.getAttribute("aria-label"), el.labels?.[0]?.innerText, el.innerText, el.getAttribute("placeholder"),
  ...[...el.querySelectorAll("img[alt], span[aria-label]")].map((i) => i.alt ?? i.getAttribute("aria-label")), el.getAttribute("title")].map(norm).filter(Boolean);
const root = scope ? document.querySelector(scope) : document;
const all = [...(root?.querySelectorAll("button, a, input, select, textarea, [role=button], .cursor-move") ?? [])].filter(visible);
if (name === null) {
  return all.map((el) => {
    const label = names(el)[0] ?? "(sans nom)";
    const value = el.type === "checkbox" ? (el.checked ? " [x]" : " [ ]") : el.type === "password" ? "" : "value" in el && el.value !== "" ? " = " + el.value : "";
    return el.tagName.toLowerCase() + " « " + label + " »" + value + (el.disabled ? " (désactivé)" : "");
  });
}
const wanted = norm(name).toLowerCase();
const lower = (el) => names(el).map((n) => n.toLowerCase());
const exact = all.filter((el) => lower(el).includes(wanted));
return exact.length > 0 ? exact : all.filter((el) => lower(el).some((n) => n.startsWith(wanted)));
`;

async function locate(state, name) {
  const hits = name?.startsWith("css=")
    ? await script(state, "return [...document.querySelectorAll(arguments[0])]", name.slice(4))
    : await script(state, CONTROLS, name ?? fail("nom du contrôle manquant"), opts.in ?? null);
  if (hits.length === 0) {
    fail(`aucun contrôle visible nommé « ${name} » (voir \`controls\`)`);
  }
  if (opts.nth === undefined && hits.length > 1) {
    fail(`« ${name} » est ambigu (${hits.length} contrôles) : ajouter --nth 0..${hits.length - 1} ou --in <css>`);
  }
  const hit = hits[Number(opts.nth ?? 0)] ?? fail(`--nth ${opts.nth} hors limites (${hits.length})`);
  await script(state, "arguments[0].scrollIntoView({ block: 'center' })", hit);
  return hit[ELEMENT];
}

function pointer(state, actions) {
  return call(state, "POST", "/actions", { actions: [{ type: "pointer", id: "mouse", parameters: { pointerType: "mouse" }, actions }] });
}

const bodyText = (state) => script(state, "return document.body.innerText");

async function openApp(state) {
  const starts = () => appLog().split("Scio démarré").length;
  const before = starts();
  const created = await http("POST", "/session", { capabilities: { alwaysMatch: { "webkitgtk:browserOptions": { binary: BINARY, args: [] } } } });
  state.sessionId = created.sessionId;
  state.rightButtonStuck = false;
  saveState(state);
  await until("log « Scio démarré »", 20_000, () => starts() > before);
  await until("fenêtre principale", 20_000, async () => {
    await useWindow(state, "main");
    return (await bodyText(state)).includes("Réglages");
  });
}

async function restart() {
  const state = readState();
  await call(state, "DELETE", "");
  await until("arrêt de Scio", 10_000, () => !ownedProcesses().some((proc) => proc.exe === BINARY));
  await openApp(state);
  appendFileSync(join(state.evidence, "journal.log"), `${new Date().toISOString()} ["restart"] OK\n`);
  return "Scio redémarré sur le même HOME jetable";
}

async function launch() {
  if (ownedProcesses().length > 0 || existsSync(STATE)) {
    fail(`une instance de ce worktree existe déjà (${RUN}) : \`doctor\` pour la réutiliser, sinon \`cleanup\``);
  }
  for (const bin of ["Xvfb", "WebKitWebDriver", "dbus-run-session", "import", "pnpm"]) {
    if (spawnSync("which", [bin]).status !== 0) {
      fail(`${bin} introuvable`);
    }
  }
  for (const port of [PORT, PORT + 1]) {
    if (!(await portFree(port))) {
      fail(`port ${port} occupé par un processus étranger : ne pas le piloter`);
    }
  }
  if (!existsSync(join(ROOT, "node_modules"))) {
    runChecked("pnpm", ["install", "--frozen-lockfile"]);
  }
  runChecked("cargo", ["build", "-q", "-p", "scio"], CARGO_ENV);

  rmSync(RUN, { recursive: true, force: true });
  mkdirSync(APP_HOME, { recursive: true });
  mkdirSync(join(RUN, "xdg"), { mode: 0o700 });
  const runId = new Date().toISOString().replaceAll(/[:.]/g, "-");
  const evidence = join(EVIDENCE_ROOT, runId);
  mkdirSync(evidence, { recursive: true });
  const head = spawnSync("git", ["describe", "--always", "--dirty"], { cwd: ROOT, encoding: "utf8" }).stdout.trim();
  const state = { runId, evidence, head, source: opts.live ? "live" : "mock", launchedAt: Date.now(), sessionId: null, display: null };
  saveState(state);

  start("xvfb", "Xvfb", ["-displayfd", "1", "-screen", "0", "1440x900x24", "-nolisten", "tcp"]);
  state.display = `:${await until("Xvfb", 10_000, () => /^(\d+)$/m.exec(runLog("xvfb"))?.[1])}`;
  start("vite", "pnpm", ["exec", "vite", "--port", String(PORT), "--strictPort"]);
  await until("Vite", 20_000, async () => (await fetch(DEV_URL)).ok);
  start("webdriver", "dbus-run-session", ["--", "WebKitWebDriver", "-p", String(PORT + 1)], {
    HOME: APP_HOME,
    XDG_CONFIG_HOME: join(APP_HOME, ".config"),
    XDG_DATA_HOME: join(APP_HOME, ".local/share"),
    XDG_CACHE_HOME: join(APP_HOME, ".cache"),
    XDG_RUNTIME_DIR: join(RUN, "xdg"),
    DBUS_SESSION_BUS_ADDRESS: "",
    WAYLAND_DISPLAY: "",
    DISPLAY: state.display,
    GDK_BACKEND: "x11",
    LANG: "fr_FR.UTF-8",
    WEBKIT_DISABLE_DMABUF_RENDERER: "1",
    WEBKIT_DISABLE_COMPOSITING_MODE: "1",
    TAURI_WEBVIEW_AUTOMATION: "true",
    SCIO_MOCK: opts.live ? "0" : "1",
  });
  await until("WebKitWebDriver", 10_000, async () => await http("GET", "/status"));
  await openApp(state);
  return `prête : ${DEV_URL} display ${state.display} source ${state.source}\npreuves : ${evidence}`;
}

function newestSource() {
  const walk = (path) => (statSync(path).isDirectory() ? Math.max(0, ...readdirSync(path).map((entry) => walk(join(path, entry)))) : statSync(path).mtimeMs);
  return Math.max(...["crates", "rules", "src-tauri/src", "src-tauri/tauri.conf.json", "Cargo.lock"].map((path) => walk(join(ROOT, path))));
}

async function doctor() {
  const checks = [];
  const check = async (label, probe) => {
    try {
      const detail = await probe();
      checks.push({ ok: Boolean(detail), label, detail: detail === true ? "" : String(detail) });
    } catch (err) {
      checks.push({ ok: false, label, detail: err.message });
    }
  };
  await check("état de l'instance", () => readState().runId);
  await check("binaire de ce worktree", () => ownedProcesses().some((proc) => proc.exe === BINARY) && BINARY);
  await check("Rust inchangé depuis le lancement", () => newestSource() < readState().launchedAt || fail("sources plus récentes : cleanup puis launch"));
  await check("Vite de ce run", async () => (await fetch(DEV_URL)).ok && ownedProcesses().some((proc) => proc.exe.endsWith("/node")) && DEV_URL);
  await check("HOME jetable", () => existsSync(join(APP_HOME, ".local/share/dev.gomerinho.scio")) && APP_HOME);
  await check("fenêtre overlay", () => useWindow(readState(), "overlay"));
  await check("fenêtre main", () => useWindow(readState(), "main"));
  await check("log sans ERROR", () => !appLog().includes(" ERROR ") || fail(appLog().split("\n").filter((line) => line.includes(" ERROR ")).join(" | ")));
  for (const { ok, label, detail } of checks) {
    console.log(`${ok ? "OK  " : "FAIL"} ${label}${detail === "" ? "" : ` — ${detail}`}`);
  }
  if (checks.some(({ ok }) => !ok)) {
    process.exitCode = 1;
  }
}

async function cleanup() {
  const evidence = existsSync(STATE) ? readState().evidence : null;
  if (evidence !== null) {
    writeFileSync(join(evidence, "app.log"), appLog());
    writeFileSync(join(evidence, "vite.log"), runLog("vite"));
    writeFileSync(join(evidence, "webdriver.log"), runLog("webdriver"));
    if (existsSync(CONFIG)) {
      cpSync(CONFIG, join(evidence, "config.toml"));
    }
  }
  for (const signal of ["SIGTERM", "SIGKILL"]) {
    for (const { pid } of ownedProcesses()) {
      try {
        process.kill(pid, signal);
      } catch (err) {
        if (err.code !== "ESRCH") {
          throw err;
        }
      }
    }
    await until("arrêt", 3000, () => ownedProcesses().length === 0).catch(() => null);
  }
  const left = ownedProcesses();
  if (left.length > 0) {
    fail(`processus restants : ${left.map(({ pid }) => pid).join(", ")}`);
  }
  rmSync(RUN, { recursive: true, force: true });
  return `nettoyé${evidence === null ? "" : ` ; preuves conservées : ${evidence}`}`;
}

async function capture(state, label = fail("libellé manquant")) {
  const index = String(readdirSync(state.evidence).filter((file) => file.endsWith(".txt")).length + 1).padStart(2, "0");
  if (opts.in !== undefined) {
    await script(state, "document.querySelector(arguments[0]).scrollIntoView({ block: 'start' })", opts.in);
  }
  const base = join(state.evidence, `${index}-${opts.window}-${label}`);
  if (opts.root) {
    runChecked("import", ["-window", "root", `${base}.png`], { ...process.env, DISPLAY: state.display });
  } else {
    writeFileSync(`${base}.png`, Buffer.from(await call(state, "GET", "/screenshot"), "base64"));
  }
  const controls = await script(state, CONTROLS, null, null);
  writeFileSync(`${base}.txt`, `${await call(state, "GET", "/url")}\nbuild ${state.head}\n\n${await bodyText(state)}\n\n--- contrôles ---\n${controls.join("\n")}\n`);
  return `${base}.png\n${base}.txt`;
}

async function fill(state, name, value) {
  const id = await locate(state, name);
  if ((await call(state, "GET", `/element/${id}/name`)).toLowerCase() === "select") {
    const option = await script(state, "return [...arguments[0].options].find((o) => o.text.trim() === arguments[1]) ?? null", { [ELEMENT]: id }, value);
    await call(state, "POST", `/element/${option?.[ELEMENT] ?? fail(`option « ${value} » absente`)}/click`, {});
    return;
  }
  await call(state, "POST", `/element/${id}/clear`, {});
  await call(state, "POST", `/element/${id}/value`, { text: value });
}

async function drag(state, name, dx, dy) {
  if (state.rightButtonStuck) {
    fail("drag impossible après un clic --right (bouton droit bloqué par WebKitWebDriver) : lancer `restart` d'abord");
  }
  const origin = { [ELEMENT]: await locate(state, name) };
  await pointer(state, [
    { type: "pointerMove", origin, x: 0, y: 0, duration: 0 },
    { type: "pointerDown", button: 0 },
    { type: "pointerMove", origin: "pointer", x: Number(dx), y: Number(dy), duration: 200 },
    { type: "pointerUp", button: 0 },
  ]);
}

async function click(state, name) {
  const id = await locate(state, name);
  if (!opts.right) {
    await call(state, "POST", `/element/${id}/click`, {});
    return;
  }
  await pointer(state, [
    { type: "pointerMove", origin: { [ELEMENT]: id }, x: 0, y: 0, duration: 0 },
    { type: "pointerDown", button: 2 },
    { type: "pointerUp", button: 2 },
  ]);
  state.rightButtonStuck = true;
  saveState(state);
}

const DRIVE = {
  text: async (state, css) => await script(state, "const el = document.querySelector(arguments[0]); return el === null ? null : el.innerText", css ?? "body") ?? fail(`aucun élément ${css}`),
  controls: async (state) => (await script(state, CONTROLS, null, opts.in ?? null)).join("\n"),
  click,
  fill,
  drag,
  capture,
  press: (state, combo) => {
    const values = (combo.length > 1 ? combo.split("+") : [combo]).map((key) => (F_KEY.test(key) ? String.fromCodePoint(0xE030 + Number(key.slice(1))) : KEYS[key] ?? key));
    const actions = [...values.map((value) => ({ type: "keyDown", value })), ...values.toReversed().map((value) => ({ type: "keyUp", value }))];
    return call(state, "POST", "/actions", { actions: [{ type: "key", id: "kbd", actions }] });
  },
  wait: async (state, text) => {
    await until(`texte « ${text} » ${opts.gone ? "absent" : "présent"}`, Number(opts.timeout), async () => fold(await bodyText(state)).includes(fold(text)) !== opts.gone);
    return "OK";
  },
  hotkey: (state, combo) => { runChecked("python3", [join(SCRIPTS, "x-hotkey.py"), combo], { ...process.env, DISPLAY: state.display }); },
  log: () => appLog(),
  config: () => (existsSync(CONFIG) ? readFileSync(CONFIG, "utf8") : "(config.toml pas encore écrit)"),
};

async function main() {
  const [command, ...args] = positionals;
  const lifecycle = { launch, doctor, restart, cleanup }[command];
  if (lifecycle !== undefined) {
    return await lifecycle();
  }
  const action = DRIVE[command] ?? fail(`commandes : launch doctor restart cleanup ${Object.keys(DRIVE).join(" ")}`);
  const state = readState();
  const journal = (outcome) => {
    if (["click", "fill", "drag", "press", "hotkey", "wait", "capture"].includes(command)) {
      appendFileSync(join(state.evidence, "journal.log"), `${new Date().toISOString()} ${JSON.stringify(process.argv.slice(2))} ${outcome}\n`);
    }
  };
  try {
    await useWindow(state, opts.window);
    const result = await action(state, ...args);
    journal("OK");
    return typeof result === "string" ? result : "OK";
  } catch (err) {
    journal(`FAIL ${err.message}`);
    throw err;
  }
}

try {
  const output = await main();
  if (output !== undefined) {
    console.log(output);
  }
} catch (err) {
  console.error(`ERREUR ${err.message}`);
  process.exitCode = 1;
}
