const MODIFIER_KEYS = new Set(["Control", "Alt", "Shift", "Meta"]);

const MODIFIER_ALIASES: Readonly<Record<string, string>> = {
  ctrl: "Ctrl",
  control: "Ctrl",
  alt: "Alt",
  shift: "Shift",
  meta: "Meta",
  super: "Meta",
};

const MODIFIER_ORDER: readonly string[] = ["Ctrl", "Alt", "Shift", "Meta"];

export interface KeyInputState {
  readonly key: string;
  readonly ctrlKey: boolean;
  readonly altKey: boolean;
  readonly shiftKey: boolean;
  readonly metaKey: boolean;
}

function normalizeKeyName(rawKey: string): string {
  if (rawKey.length === 1) {
    return rawKey.toUpperCase();
  }
  if (/^F([1-9]|1[0-2])$/iu.test(rawKey)) {
    return rawKey.toUpperCase();
  }
  if (rawKey === " ") {
    return "Space";
  }
  return rawKey;
}

export function eventToHotkey(event: KeyInputState): string | null {
  if (MODIFIER_KEYS.has(event.key)) {
    return null;
  }
  const key = normalizeKeyName(event.key);
  if (key === "Escape" || key === "Tab" || key === "Enter") {
    return null;
  }
  const parts: string[] = [];
  if (event.ctrlKey) {
    parts.push("Ctrl");
  }
  if (event.altKey) {
    parts.push("Alt");
  }
  if (event.shiftKey) {
    parts.push("Shift");
  }
  if (event.metaKey) {
    parts.push("Meta");
  }
  parts.push(key);
  return parts.join("+");
}

function normalizeHotkeyString(spec: string): string {
  const modifiers = new Set<string>();
  let mainKey = "";
  for (const raw of spec.split("+")) {
    const token = raw.trim();
    if (token.length === 0) {
      continue;
    }
    const alias = MODIFIER_ALIASES[token.toLowerCase()];
    if (alias === undefined) {
      mainKey = normalizeKeyName(token);
    } else {
      modifiers.add(alias);
    }
  }
  const ordered = MODIFIER_ORDER.filter((mod) => modifiers.has(mod));
  if (mainKey.length > 0) {
    ordered.push(mainKey);
  }
  return ordered.join("+");
}

export function matchesHotkey(event: KeyInputState, configured: string): boolean {
  const pressed = eventToHotkey(event);
  if (pressed === null) {
    return false;
  }
  return pressed === normalizeHotkeyString(configured);
}

export function isEditableTarget(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) {
    return false;
  }
  const tag = target.tagName;
  return tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT" || target.isContentEditable;
}
