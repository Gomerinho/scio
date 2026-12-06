const MODIFIER_KEYS = new Set(["Control", "Alt", "Shift", "Meta"]);
const IGNORED_KEYS = new Set(["Escape", "Tab", "Enter"]);
const MODIFIER_ALIASES: Readonly<Record<string, string>> = {
  ctrl: "Ctrl", control: "Ctrl", alt: "Alt", shift: "Shift", meta: "Meta", super: "Meta",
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
  if (rawKey === " ") {
    return "Space";
  }
  return rawKey.length === 1 || /^F([1-9]|1[0-2])$/iu.test(rawKey) ? rawKey.toUpperCase() : rawKey;
}

export function eventToHotkey(event: KeyInputState): string | null {
  if (MODIFIER_KEYS.has(event.key)) {
    return null;
  }
  const key = normalizeKeyName(event.key);
  if (IGNORED_KEYS.has(key)) {
    return null;
  }
  const mods: readonly (readonly [boolean, string])[] = [
    [event.ctrlKey, "Ctrl"], [event.altKey, "Alt"], [event.shiftKey, "Shift"], [event.metaKey, "Meta"],
  ];
  return [...mods.filter(([on]) => on).map(([, name]) => name), key].join("+");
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
  return (mainKey.length > 0 ? [...ordered, mainKey] : ordered).join("+");
}

export function matchesHotkey(event: KeyInputState, configured: string): boolean {
  const pressed = eventToHotkey(event);
  return pressed !== null && pressed === normalizeHotkeyString(configured);
}

export function isEditableTarget(target: EventTarget | null): boolean {
  return target instanceof HTMLElement && (["INPUT", "TEXTAREA", "SELECT"].includes(target.tagName) || target.isContentEditable);
}
