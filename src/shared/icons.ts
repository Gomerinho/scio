import { createRoot, createSignal } from "solid-js";

import { normalizeKey, summonerSpellKeyById, summonerSpellKeyByName } from "./runes";
import type { PoolRoleKey } from "./types";

export interface IconManifest {
  readonly patch: string;
  readonly champions: Readonly<Record<string, string>>;
  readonly augments: Readonly<Record<string, string>>;
}

// shortcut: icônes servies par Data Dragon / CommunityDragon + cache HTTP du WebView, passer à un protocole Tauri avec cache disque si le hors-ligne strict devient nécessaire
const DDRAGON = "https://ddragon.leagueoflegends.com/cdn";
const CDRAGON = "https://raw.communitydragon.org/latest";
const FALLBACK_PATCH = "16.23.1";

const [manifest, setManifest] = createRoot(() => createSignal<IconManifest | null>(null));

export { setManifest as setIconManifest };

let indexedManifest: IconManifest | null = null;
let indexedKeys = new Map<string, string>();

function championKeys(): ReadonlyMap<string, string> {
  const current = manifest();
  if (current !== indexedManifest) {
    indexedManifest = current;
    indexedKeys = new Map();
    for (const [name, key] of Object.entries(current?.champions ?? {})) {
      indexedKeys.set(normalizeKey(name), key);
      indexedKeys.set(normalizeKey(key), key);
    }
  }
  return indexedKeys;
}

function patch(): string {
  return manifest()?.patch ?? FALLBACK_PATCH;
}

function championKey(name: string): string | null {
  const norm = normalizeKey(name);
  if (norm.length === 0) {
    return null;
  }
  return championKeys().get(norm) ?? name.replaceAll(/[^A-Za-z0-9]/gu, "");
}

export function championIconUrl(name: string): string | null {
  const key = championKey(name);
  return key === null ? null : `${DDRAGON}/${patch()}/img/champion/${key}.png`;
}

export function championSplashUrl(name: string): string | null {
  const key = championKey(name);
  return key === null ? null : `${DDRAGON}/img/champion/centered/${key}_0.jpg`;
}

export function itemIconUrl(itemId: number): string | null {
  return itemId > 0 ? `${DDRAGON}/${patch()}/img/item/${String(itemId)}.png` : null;
}

function spellUrl(key: string | null): string | null {
  return key === null ? null : `${DDRAGON}/${patch()}/img/spell/${key}.png`;
}

export function summonerIconByName(name: string): string | null {
  return spellUrl(summonerSpellKeyByName(name));
}

export function summonerIconById(id: number): string | null {
  return spellUrl(summonerSpellKeyById(id));
}

export function augmentIconUrl(idOrName: string, name: string): string | null {
  const augments = manifest()?.augments ?? {};
  const path = augments[idOrName] ?? augments[name];
  return path === undefined ? null : `${CDRAGON}/plugins/rcp-be-lol-game-data/global/default/${path}`;
}

const ROLE_ICON: Readonly<Record<PoolRoleKey, string>> = {
  top: "top",
  jungle: "jungle",
  mid: "middle",
  bottom: "bottom",
  support: "utility",
};

export function roleKey(role: string): PoolRoleKey | null {
  const norm = normalizeKey(role);
  if (norm.startsWith("top")) {
    return "top";
  }
  if (norm.startsWith("jung")) {
    return "jungle";
  }
  if (norm.startsWith("mid")) {
    return "mid";
  }
  if (norm.startsWith("bot") || norm === "adc") {
    return "bottom";
  }
  if (norm.startsWith("util") || norm.startsWith("sup")) {
    return "support";
  }
  return null;
}

export function roleIconUrl(role: PoolRoleKey): string {
  return `${CDRAGON}/plugins/rcp-fe-lol-clash/global/default/assets/images/position-selector/positions/icon-position-${ROLE_ICON[role]}.png`;
}

const OBJECTIVE_ICONS: Readonly<Record<string, string>> = import.meta.glob<string>("../assets/objectives/*.png", {
  eager: true,
  import: "default",
});

function objectiveAsset(file: string): string {
  return OBJECTIVE_ICONS[`../assets/objectives/${file}.png`] ?? "";
}

const OBJECTIVE_KEYWORDS: readonly (readonly [string, string])[] = [
  ["baron", "baron"],
  ["heraut", "riftherald"],
  ["herald", "riftherald"],
  ["larve", "grub"],
  ["grub", "grub"],
  ["atakhan", "atakhan"],
  ["ancestral", "dragon_elder"],
  ["elder", "dragon_elder"],
  ["infernal", "dragon_infernal"],
  ["montagne", "dragon_mountain"],
  ["ocean", "dragon_ocean"],
  ["nuage", "dragon_cloud"],
  ["hextech", "dragon_hextech"],
  ["chimique", "dragon_chemtech"],
];

export function objectiveIconUrl(name: string): string {
  const norm = normalizeKey(name);
  return objectiveAsset(OBJECTIVE_KEYWORDS.find(([keyword]) => norm.includes(keyword))?.[1] ?? "dragon");
}
