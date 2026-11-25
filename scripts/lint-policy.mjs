import { readdirSync, readFileSync, statSync } from "node:fs";
import { extname, join, relative } from "node:path";

const ROOT = process.cwd();
const TARGET_DIRS = ["src", "crates", "src-tauri/src"];
const CHECKED_EXTS = new Set([".ts", ".tsx", ".css", ".rs"]);
const ALLOWED_COMMENT = /^\/\/\s*shortcut:\s+\S+/;
const FORBIDDEN_PATTERNS = [
  { regex: /\bbackdrop-filter\b|\bbackdrop-blur\b/, message: "backdrop-filter/backdrop-blur interdit (budget FPS overlay)" },
  { regex: /eslint-disable|oxlint-disable|@ts-ignore|@ts-nocheck|@ts-expect-error/, message: "contournement de lint interdit" },
  { regex: /#\[allow\(/, message: "#[allow(...)] interdit (corriger le lint à la source)" },
];

function walk(dir, out = []) {
  for (const entry of readdirSync(dir)) {
    const full = join(dir, entry);
    const st = statSync(full);
    if (st.isDirectory()) {
      walk(full, out);
    } else if (CHECKED_EXTS.has(extname(entry))) {
      out.push(full);
    }
  }
  return out;
}

function findComments(source, ext) {
  const findings = [];
  let line = 1;
  let i = 0;
  const len = source.length;
  let state = "code";
  let rawHashes = 0;

  while (i < len) {
    const ch = source[i];
    const next = source[i + 1];

    if (state === "code") {
      if (ch === "\n") {
        line += 1;
        i += 1;
        continue;
      }
      if (ext === ".rs" && (ch === "r" || (ch === "b" && next === "r"))) {
        let j = ch === "b" ? i + 2 : i + 1;
        let hashes = 0;
        while (j < len && source[j] === "#") {
          hashes += 1;
          j += 1;
        }
        if (source[j] === '"') {
          state = "rust_raw";
          rawHashes = hashes;
          i = j + 1;
          continue;
        }
      }
      if (ch === '"') {
        state = "dquote";
        i += 1;
        continue;
      }
      if (ch === "'" && ext !== ".rs") {
        state = "squote";
        i += 1;
        continue;
      }
      if (ch === "`" && (ext === ".ts" || ext === ".tsx")) {
        state = "template";
        i += 1;
        continue;
      }
      if (ch === "/" && next === "/" && ext !== ".css") {
        const start = i;
        while (i < len && source[i] !== "\n") {
          i += 1;
        }
        const text = source.slice(start, i).trim();
        if (!ALLOWED_COMMENT.test(text)) {
          findings.push({ line, message: `commentaire interdit (${text.slice(0, 40)})` });
        }
        continue;
      }
      if (ch === "/" && next === "*") {
        const startLine = line;
        i += 2;
        while (i < len && !(source[i] === "*" && source[i + 1] === "/")) {
          if (source[i] === "\n") {
            line += 1;
          }
          i += 1;
        }
        i += 2;
        findings.push({ line: startLine, message: "commentaire bloc interdit" });
        continue;
      }
      i += 1;
      continue;
    }

    if (state === "rust_raw") {
      if (ch === "\n") {
        line += 1;
      }
      if (ch === '"') {
        let matched = true;
        for (let h = 0; h < rawHashes; h += 1) {
          if (source[i + 1 + h] !== "#") {
            matched = false;
            break;
          }
        }
        if (matched) {
          state = "code";
          i += 1 + rawHashes;
          continue;
        }
      }
      i += 1;
      continue;
    }

    if (ch === "\\") {
      i += 2;
      continue;
    }
    if (ch === "\n") {
      line += 1;
    }
    if (
      (state === "dquote" && ch === '"') ||
      (state === "squote" && ch === "'") ||
      (state === "template" && ch === "`")
    ) {
      state = "code";
    }
    i += 1;
  }

  return findings;
}

const errors = [];

for (const dir of TARGET_DIRS) {
  const abs = join(ROOT, dir);
  let files = [];
  try {
    files = walk(abs);
  } catch {
    continue;
  }
  for (const file of files) {
    const content = readFileSync(file, "utf8");
    const rel = relative(ROOT, file);
    const ext = extname(file);

    for (const c of findComments(content, ext)) {
      errors.push(`${rel}:${c.line}: ${c.message}`);
    }

    const lines = content.split("\n");
    for (let idx = 0; idx < lines.length; idx += 1) {
      for (const rule of FORBIDDEN_PATTERNS) {
        if (rule.regex.test(lines[idx])) {
          errors.push(`${rel}:${idx + 1}: ${rule.message}`);
        }
      }
    }
  }
}

if (errors.length > 0) {
  process.stderr.write(`${errors.join("\n")}\n`);
  process.exit(1);
}
process.stdout.write("lint:policy OK\n");
