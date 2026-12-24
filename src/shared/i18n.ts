import { createRoot, createSignal } from "solid-js";

import en from "./en.json";
import type { Language } from "./types";

const EN: Readonly<Record<string, string>> = en;

const [language, setLanguage] = createRoot(() => createSignal<Language>("fr"));

export { language, setLanguage };

export function t(fr: string): string {
  return language() === "en" ? (EN[fr] ?? fr) : fr;
}
