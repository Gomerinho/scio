import { spawn } from "node:child_process";
import { writeFileSync } from "node:fs";
import { setTimeout as sleep } from "node:timers/promises";

const children = [];

function cleanup() {
  for (const child of children.toReversed()) {
    try {
      process.kill(-child.pid, "SIGTERM");
    } catch {
      child.kill("SIGTERM");
    }
  }
}

process.on("exit", cleanup);
for (const signal of ["SIGINT", "SIGTERM"]) {
  process.on(signal, () => {
    cleanup();
    process.exit(130);
  });
}

export function start(cmd, args, env = {}) {
  const child = spawn(cmd, args, { stdio: "ignore", env: { ...process.env, ...env }, detached: true });
  children.push(child);
  return child;
}

export async function reachable(url) {
  try {
    const response = await fetch(url);
    return response.status < 500;
  } catch {
    return false;
  }
}

export async function waitUntil(label, check, timeoutMs) {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    if (await check()) {
      return;
    }
    await sleep(200);
  }
  throw new Error(`${label} : pas prêt après ${String(timeoutMs / 1000)} s`);
}

export async function ensureVite() {
  if (await reachable("http://localhost:1420/")) {
    return;
  }
  start("pnpm", ["dev"]);
  await waitUntil("Vite (:1420)", () => reachable("http://localhost:1420/"), 30_000);
}

export async function ensureMockServer() {
  if (await reachable("http://127.0.0.1:1421/config")) {
    return;
  }
  start("pnpm", ["dev:mock"]);
  await waitUntil("mock-server (:1421)", () => reachable("http://127.0.0.1:1421/config"), 600_000);
}

export async function startDisplay() {
  const display = `:${String(90 + (process.pid % 50))}`;
  start("Xvfb", [display, "-screen", "0", "1920x1200x24", "-nolisten", "tcp"]);
  await sleep(400);
  return display;
}

export async function startDriver(cmd, args, port, env) {
  start(cmd, args, env);
  await waitUntil(cmd, () => reachable(`http://127.0.0.1:${String(port)}/status`), 20_000);
  return `http://127.0.0.1:${String(port)}`;
}

export class Session {
  static async open(base, capabilities) {
    const response = await fetch(`${base}/session`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ capabilities: { alwaysMatch: capabilities } }),
    });
    const payload = await response.json();
    if (payload.value?.sessionId === undefined) {
      throw new Error(`session WebDriver refusée : ${JSON.stringify(payload.value)}`);
    }
    return new Session(`${base}/session/${String(payload.value.sessionId)}`);
  }

  constructor(url) {
    this.url = url;
  }

  async cmd(method, path, body) {
    const response = await fetch(`${this.url}${path}`, {
      method,
      headers: { "Content-Type": "application/json" },
      body: body === undefined ? undefined : JSON.stringify(body),
    });
    const payload = await response.json();
    if (!response.ok) {
      throw new Error(`${method} ${path} : ${JSON.stringify(payload.value)}`);
    }
    return payload.value;
  }

  run(script, ...args) {
    return this.cmd("POST", "/execute/sync", { script, args });
  }

  runAsync(script, ...args) {
    return this.cmd("POST", "/execute/async", { script, args });
  }

  async locate(using, value, timeoutMs = 15_000) {
    let id = null;
    await waitUntil(value, async () => {
      const found = await this.cmd("POST", "/elements", { using, value });
      id = found.length > 0 ? Object.values(found[0])[0] : null;
      return id !== null;
    }, timeoutMs);
    return id;
  }

  find(selector) {
    return this.locate("css selector", selector);
  }

  findText(text) {
    return this.locate("xpath", `//*[normalize-space(text())=${JSON.stringify(text)}]`);
  }

  async waitFor(selector, timeoutMs = 15_000) {
    await waitUntil(selector, () => this.run("return document.querySelector(arguments[0]) !== null", selector), timeoutMs);
  }

  async resizeViewport(width, height) {
    await this.cmd("POST", "/window/rect", { width, height });
    const [innerW, innerH] = await this.run("return [innerWidth, innerHeight]");
    await this.cmd("POST", "/window/rect", { width: width * 2 - innerW, height: height * 2 - innerH });
  }

  async screenshot(file) {
    writeFileSync(file, Buffer.from(await this.cmd("GET", "/screenshot"), "base64"));
  }

  close() {
    return this.cmd("DELETE", "");
  }
}
