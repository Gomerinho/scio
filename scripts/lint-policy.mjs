import { readdirSync, readFileSync, statSync } from "node:fs";
import { extname, join, relative } from "node:path";

const ROOT = process.cwd();
const TARGET_DIRS = ["src", "crates", "src-tauri/src"];
const CHECKED_EXTS = new Set([".ts", ".tsx", ".css", ".rs"]);
const ALLOWED_COMMENT = /^\/\/\s*shortcut:\s+\S+/;

const GLOBAL_FORBIDDEN = [
  { regex: /\bbackdrop-filter\b|\bbackdrop-blur\b|filter\s*:\s*blur\(|\bblur-(?:xs|sm|md|lg|xl|2xl|3xl)\b/, message: "flou / backdrop-filter interdit (budget FPS overlay)" },
  { regex: /eslint-disable|oxlint-disable|@ts-ignore|@ts-nocheck|@ts-expect-error/, message: "contournement de lint interdit" },
  { regex: /#\[allow\(/, message: "#[allow(...)] interdit (corriger le lint à la source)" },
];

const UI_FORBIDDEN = [
  { regex: /\bshadow-(?:2xs|xs|sm|md|lg|xl|2xl|inner)\b|\bbox-shadow\s*:/, message: "ombre portée interdite (DESIGN: --depth 0)" },
  {
    regex: /\b(?:bg|text|border|ring|from|via|to|fill|stroke)-(?:slate|gray|zinc|neutral|stone|red|orange|amber|yellow|lime|green|emerald|teal|cyan|sky|blue|indigo|violet|purple|fuchsia|pink|rose)-\d{2,3}\b/,
    message: "couleur Tailwind hors palette interdite (utiliser un jeton de src/styles/app.css)",
  },
  { regex: /[↻✓✔✕✖]/, message: "glyphe texte interdit pour une icône (utiliser <Icon />)" },
];

const OVERLAY_SCALE_FILES = /^src\/overlay\/(?!OverlayStudio|Studio)|^src\/shared\/(?:GameIcon|Gold|ItemIcon|MatchupNote)\.tsx$/;
const TOKEN_FORBIDDEN = [
  { regex: /(?<![\w-])text-(?:base|[2-9]?xl|\[[\d.]+(?:px|rem|em)\])(?![\w-])/, message: "taille de texte hors jetons (xs, sm, lg, title, hero)" },
  {
    regex: /(?<![\w-])-?(?:[pm][xytrbl]?|gap(?:-[xy])?|space-[xy])-(?!(?:0|1|2|3|4|6|8|12)(?![\w.]))[\d[]/,
    message: "espacement hors jetons (1, 2, 3, 4, 6, 8, 12)",
  },
  { regex: /\bhover:(?:bg-(?:panel|base-\d00)|brightness-)/, message: "survol hors jetons (utiliser scio-hover)" },
  { regex: /(?<![\w-])rounded(?:-[trbl]{1,2})?(?:-(?:md|lg|[2-4]?xl|box|field|selector|\[)|(?=[\s"`]))/, message: "arrondi hors jetons (xs, sm, full)" },
];

const LEGACY_BUTTON = /(?<![\w-])btn(?![\w-])/;
const SURFACES = ["ground", "base-100", "panel", "base-200"];

const RUST_FORBIDDEN = [
  {
    regex: /\b(?:ReadProcessMemory|WriteProcessMemory|VirtualAllocEx|CreateRemoteThread|NtReadVirtualMemory|NtWriteVirtualMemory)\b/,
    message: "API mémoire/injection interdite (conformité Riot/Vanguard)",
  },
  {
    regex: /\/lol-champ-select\/v1\/session\/actions|\/lol-matchmaking\/v1\/ready-check\/accept/,
    message: "automatisation de draft/matchmaking interdite (conformité Riot)",
  },
];

const LOCAL_LLM_CRATES = /^\s*(?:llama[-_a-z0-9]*|candle[-_a-z0-9]*|ort|ggml[-_a-z0-9]*|whisper-rs|ollama[-_a-z0-9]*)\s*=/m;
const CORE_FORBIDDEN_DEPS = /^\s*(?:tauri[-_a-z0-9]*|gtk[-_a-z0-9]*|webkit[-_a-z0-9]*)\s*=/m;
const AUDITED_LCU_WRITE_FILES = new Set([
  "crates/scio-core/src/lcu/mod.rs",
  "crates/scio-core/src/http.rs",
  "crates/scio-core/src/connector.rs",
  "crates/scio-core/src/replay.rs",
]);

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

function checkManifests(errors) {
  const coreToml = readFileSync(join(ROOT, "crates/scio-core/Cargo.toml"), "utf8");
  const tauriToml = readFileSync(join(ROOT, "src-tauri/Cargo.toml"), "utf8");
  if (CORE_FORBIDDEN_DEPS.test(coreToml)) {
    errors.push("crates/scio-core/Cargo.toml: dépendance Tauri/GTK/WebKit interdite dans scio-core");
  }
  if (LOCAL_LLM_CRATES.test(coreToml)) {
    errors.push("crates/scio-core/Cargo.toml: dépendance LLM local interdite");
  }
  if (LOCAL_LLM_CRATES.test(tauriToml)) {
    errors.push("src-tauri/Cargo.toml: dépendance LLM local interdite");
  }
}

function checkTauriWindows(errors) {
  const conf = JSON.parse(readFileSync(join(ROOT, "src-tauri/tauri.conf.json"), "utf8"));
  const windows = conf?.app?.windows ?? [];
  const labels = windows.map((w) => w.label).sort();
  if (windows.length !== 2 || labels[0] !== "main" || labels[1] !== "overlay") {
    errors.push(`src-tauri/tauri.conf.json: exactement 2 fenêtres attendues (main + overlay), trouvé: [${labels.join(", ")}]`);
    return;
  }
  const main = windows.find((w) => w.label === "main");
  const overlay = windows.find((w) => w.label === "overlay");
  if (main.width !== 1120 || main.height !== 740 || main.minWidth !== 900 || main.minHeight !== 620) {
    errors.push("src-tauri/tauri.conf.json: dimensions main attendues 1120x740 (min 900x620)");
  }
  if (overlay.transparent !== true || overlay.decorations !== false || overlay.shadow !== false) {
    errors.push("src-tauri/tauri.conf.json: fenêtre overlay doit être transparent=true, decorations=false, shadow=false");
  }
}

function checkDesignCss(errors) {
  const css = readFileSync(join(ROOT, "src/styles/app.css"), "utf8");
  const required = [
    ["--depth: 0;", "--depth: 0 requis"],
    ["prefers-reduced-motion: reduce", "media query prefers-reduced-motion requise"],
    [":focus-visible", "style :focus-visible requis"],
    ["unicode-range: U+0000-0025, U+0027-FFFF;", "Sporting Grotesque doit exclure U+0026 (&)"],
  ];
  for (const [needle, msg] of required) {
    if (!css.includes(needle)) {
      errors.push(`src/styles/app.css: ${msg}`);
    }
  }
  const levels = SURFACES.map((name) => parseInt(css.match(new RegExp(`--color-${name}: #([0-9a-f]{6});`))?.[1] ?? "", 16));
  if (!levels.every((level, idx) => idx === 0 ? level === 0 : level > levels[idx - 1])) {
    errors.push(`src/styles/app.css: surfaces attendues du noir vers le clair (${SURFACES.join(" < ")})`);
  }
}

function checkFocusI18n(errors) {
  const hud = readFileSync(join(ROOT, "src/overlay/adaptive-hud.ts"), "utf8");
  const en = readFileSync(join(ROOT, "src/shared/en.json"), "utf8");
  const block = hud.match(/const FOCUS_TEMPLATES\b[\s\S]*?=\s*\{([\s\S]*?)\};/)?.[1] ?? "";
  for (const match of block.matchAll(/:\s*"([^"]+)"/g)) {
    const template = match[1];
    if (!en.includes(`"${template}":`)) {
      errors.push(`src/shared/en.json: traduction EN manquante pour le template focus "${template}"`);
    }
  }
}

const errors = [];

checkManifests(errors);
checkTauriWindows(errors);
checkDesignCss(errors);
checkFocusI18n(errors);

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
    const rel = relative(ROOT, file).replaceAll("\\", "/");
    const ext = extname(file);

    for (const c of findComments(content, ext)) {
      errors.push(`${rel}:${c.line}: ${c.message}`);
    }

    const lines = content.split("\n");
    for (let idx = 0; idx < lines.length; idx += 1) {
      const lineText = lines[idx];
      for (const rule of GLOBAL_FORBIDDEN) {
        if (rule.regex.test(lineText)) {
          errors.push(`${rel}:${idx + 1}: ${rule.message}`);
        }
      }
      if (dir === "src") {
        for (const rule of UI_FORBIDDEN) {
          if (rule.regex.test(lineText)) {
            errors.push(`${rel}:${idx + 1}: ${rule.message}`);
          }
        }
        if ((ext === ".ts" || ext === ".tsx") && !OVERLAY_SCALE_FILES.test(rel)) {
          for (const rule of TOKEN_FORBIDDEN) {
            if (rule.regex.test(lineText)) {
              errors.push(`${rel}:${idx + 1}: ${rule.message}`);
            }
          }
          if (rel !== "src/shell/DebugBar.tsx" && LEGACY_BUTTON.test(lineText)) {
            errors.push(`${rel}:${idx + 1}: bouton daisyUI interdit (utiliser scio-cta ou scio-btn)`);
          }
        }
        if ((ext === ".ts" || ext === ".tsx") && /#[0-9a-fA-F]{3,8}\b/.test(lineText.replaceAll(/\[text-shadow:[^\]]+\]/g, ""))) {
          errors.push(`${rel}:${idx + 1}: couleur hexadécimale brute interdite hors src/styles/app.css`);
        }
      }
      if (ext === ".rs") {
        for (const rule of RUST_FORBIDDEN) {
          if (rule.regex.test(lineText)) {
            errors.push(`${rel}:${idx + 1}: ${rule.message}`);
          }
        }
        if (rel.startsWith("crates/scio-core/src/") && /\b(?:tauri|gtk|webkit2gtk)\s*::/.test(lineText)) {
          errors.push(`${rel}:${idx + 1}: dépendance Tauri/GTK interdite dans scio-core`);
        }
        if (rel.startsWith("src-tauri/src/") && /WebviewWindowBuilder::new\b/.test(lineText)) {
          errors.push(`${rel}:${idx + 1}: fenêtre overlay supplémentaire interdite (utiliser from_config)`);
        }
        const isProdRust = rel.startsWith("crates/scio-core/src/") || rel.startsWith("src-tauri/src/");
        if (isProdRust && /HttpMethod::(?:Post|Put|Delete|Patch)\b/.test(lineText) && !AUDITED_LCU_WRITE_FILES.has(rel)) {
          errors.push(`${rel}:${idx + 1}: écriture HTTP LCU non auditée`);
        }
        if (rel === "crates/scio-core/src/lcu/mod.rs" && /HttpMethod::Delete\b/.test(lineText)) {
          errors.push(`${rel}:${idx + 1}: HttpMethod::Delete interdit dans lcu/mod.rs (R1: ne jamais supprimer une page)`);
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
