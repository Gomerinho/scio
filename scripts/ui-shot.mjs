import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";

import { ensureMockServer, ensureVite, Session, startDisplay, startDriver, waitUntil } from "./ui-env.mjs";

const APP = "http://localhost:1420";
const OUT_DIR = resolve("target/ui-shots");
const KEYS = { Enter: "", Escape: "", Tab: "", ArrowDown: "" };
const MINI_BROWSER = ["/usr/libexec/webkit2gtk-4.1/MiniBrowser", "/usr/libexec/webkit2gtk-4.0/MiniBrowser"].find((path) => existsSync(path));

const MEASURE = `return Object.fromEntries(Object.entries(arguments[0]).map(([key, selector]) => [key,
  [...document.querySelectorAll(selector)].map((el) => {
    const r = el.getBoundingClientRect();
    return [Math.round(r.x), Math.round(r.y), Math.round(r.width), Math.round(r.height)];
  })]));`;

const LAYOUT_CHECK = `
const describe = (el) => (el.getAttribute("aria-label") || el.innerText || el.tagName).trim().replace(/\\s+/gu, " ").slice(0, 40);
const shown = (el) => {
  const style = getComputedStyle(el);
  const rect = el.getBoundingClientRect();
  return rect.width > 0 && rect.height > 0 && style.visibility !== "hidden" && Number(style.opacity) > 0;
};
const all = [...document.body.querySelectorAll("*")].filter((el) => el instanceof HTMLElement && shown(el));
const issues = [];
if (document.documentElement.scrollWidth > innerWidth + 1) {
  issues.push(\`page plus large que la fenêtre : \${document.documentElement.scrollWidth} px\`);
}
const spilling = all.filter((el) => {
  const style = getComputedStyle(el);
  return style.display !== "inline" && style.overflowX === "visible" && el.clientWidth > 0 && el.scrollWidth > el.clientWidth + 1;
});
for (const el of spilling.filter((el) => !spilling.some((other) => other !== el && el.contains(other)))) {
  issues.push(\`déborde de \${el.scrollWidth - el.clientWidth} px : « \${describe(el)} »\`);
}
const texts = all.filter((el) => [...el.childNodes].some((node) => node.nodeType === Node.TEXT_NODE && node.textContent.trim() !== ""));
const rects = texts.map((el) => el.getBoundingClientRect());
for (let i = 0; i < texts.length; i += 1) {
  for (let j = i + 1; j < texts.length; j += 1) {
    const [a, b] = [rects[i], rects[j]];
    const overlap = Math.min(a.right, b.right) - Math.max(a.left, b.left) > 2 && Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top) > 2;
    if (overlap && !texts[i].contains(texts[j]) && !texts[j].contains(texts[i])) {
      issues.push(\`chevauchement : « \${describe(texts[i])} » / « \${describe(texts[j])} »\`);
    }
  }
}
return [...new Set(issues)];`;

async function runStep(session, step, ctx) {
  const [kind, arg] = Object.entries(step)[0];
  switch (kind) {
    case "open":
      await session.cmd("POST", "/url", { url: `${APP}${String(arg)}` });
      await session.run("const style = document.createElement('style'); style.textContent = '[data-dev-bar] { display: none !important; }'; document.head.append(style);");
      return;
    case "click":
      await session.cmd("POST", `/element/${String(await session.find(arg))}/click`, {});
      return;
    case "clickText":
      await session.cmd("POST", `/element/${String(await session.findText(arg))}/click`, {});
      return;
    case "hover":
      await session.cmd("POST", "/actions", { actions: [{ type: "pointer", id: "mouse", actions: [{ type: "pointerMove", duration: 0, origin: { "element-6066-11e4-a52e-4f735466cecf": await session.find(arg) }, x: 0, y: 0 }] }] });
      return;
    case "type":
      await session.cmd("POST", `/element/${String(await session.find(arg[0]))}/value`, { text: arg[1] });
      return;
    case "key": {
      const active = Object.values(await session.cmd("GET", "/element/active"))[0];
      await session.cmd("POST", `/element/${String(active)}/value`, { text: KEYS[arg] ?? arg });
      return;
    }
    case "waitFor":
      await session.waitFor(arg);
      return;
    case "wait":
      await sleep(arg);
      return;
    case "shot": {
      await waitUntil("images", () => session.run("return [...document.images].every((img) => img.complete)"), 10_000).catch(() => undefined);
      await sleep(300);
      const file = join(OUT_DIR, `${ctx.name}--${String(arg)}.png`);
      await session.screenshot(file);
      ctx.shots.push({ name: arg, file, measures: await session.run(MEASURE, ctx.measure), layout: await session.run(LAYOUT_CHECK) });
      return;
    }
    default:
      throw new Error(`étape inconnue : ${kind}`);
  }
}

function problemsOf(ctx) {
  const [first, ...rest] = ctx.shots;
  const moved = (ctx.stable ?? []).flatMap((key) =>
    rest.filter((shot) => JSON.stringify(shot.measures[key]) !== JSON.stringify(first?.measures[key]))
      .map((shot) => `bouge : ${key} ${JSON.stringify(first?.measures[key])} (${String(first?.name)}) ≠ ${JSON.stringify(shot.measures[key])} (${String(shot.name)})`));
  return [...moved, ...ctx.shots.flatMap((shot) => shot.layout.map((issue) => `${String(shot.name)} : ${issue}`))];
}

const scenarios = JSON.parse(readFileSync(resolve("scripts/ui-scenarios.json"), "utf8"));
const wanted = process.argv.slice(2);
const selected = wanted.length === 0 ? scenarios : scenarios.filter((scenario) => wanted.includes(scenario.name));
if (selected.length === 0) {
  console.error(`scénario inconnu. Disponibles : ${scenarios.map((scenario) => scenario.name).join(", ")}`);
  process.exit(2);
}

await Promise.all([ensureVite(), ensureMockServer()]);
const display = await startDisplay();
const driver = await startDriver("WebKitWebDriver", ["--port=4490"], 4490, { DISPLAY: display });
mkdirSync(OUT_DIR, { recursive: true });

let failures = 0;
for (const scenario of selected) {
  const ctx = { ...scenario, shots: [], measure: scenario.measure ?? {} };
  const session = await Session.open(driver, { "webkitgtk:browserOptions": { binary: MINI_BROWSER, args: ["--automation"] } });
  try {
    const [width, height] = scenario.viewport ?? [1366, 720];
    await session.resizeViewport(width, height);
    for (const step of scenario.steps) {
      await runStep(session, step, ctx);
    }
    const problems = problemsOf(ctx);
    failures += problems.length;
    writeFileSync(join(OUT_DIR, `${scenario.name}.json`), `${JSON.stringify({ viewport: [width, height], shots: ctx.shots, problems }, null, 1)}\n`);
    console.log(`${problems.length === 0 ? "OK  " : "ÉCHEC"} ${scenario.name}`);
    for (const shot of ctx.shots) {
      console.log(`     ${shot.file}`);
    }
    for (const problem of problems) {
      console.log(`     ${problem}`);
    }
  } catch (error) {
    failures += 1;
    console.log(`ERREUR ${scenario.name} : ${error instanceof Error ? error.message : String(error)}`);
    await session.screenshot(join(OUT_DIR, `${scenario.name}--erreur.png`)).catch(() => undefined);
  } finally {
    await session.close().catch(() => undefined);
  }
}
process.exit(failures === 0 ? 0 : 1);
