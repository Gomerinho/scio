import { createRoot, createSignal } from "solid-js";

import { CDRAGON, DDRAGON } from "./icon-sources";
import { normalizeKey, summonerSpellKeyById, summonerSpellKeyByName } from "./runes";
import type { StatKind } from "./meta-types";
import type { PoolRoleKey } from "./types";

export interface IconManifest {
  readonly patch: string;
  readonly champions: Readonly<Record<string, string>>;
  readonly augments: Readonly<Record<string, string>>;
}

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

export function championLoadingUrl(name: string): string | null {
  const key = championKey(name);
  return key === null ? null : `${DDRAGON}/img/champion/loading/${key}_0.jpg`;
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

const TEXT_ICONS = `${CDRAGON}/plugins/rcp-be-lol-game-data/global/default/assets/ux/fonts/texticons/lol`;

const STAT_ICON: Readonly<Record<StatKind, string>> = {
  attackDamage: "statsicon/scalead",
  abilityPower: "statsicon/scaleap",
  adaptiveForce: "statsicon/scaleadaptiveforce",
  health: "statsicon/scalehealth",
  healthRegen: "statsicon/scalehpregen",
  armor: "statsicon/scalearmor",
  magicResist: "statsicon/scalemr",
  attackSpeed: "statsicon/scaleas",
  critChance: "statsicon/scalecrit",
  critDamage: "statsicon/scalecritmult",
  abilityHaste: "statsicon/scaleah",
  armorPen: "statsicon/scaleapen",
  magicPen: "statsicon/scalempen",
  moveSpeed: "statsicon/scalems",
  mana: "statsicon/scalemana",
  manaRegen: "statsicon/scalemanaregen",
  lifeSteal: "statsicon/scalels",
  omnivamp: "statsicon/scalesv",
  healShieldPower: "statsicon/scalehealshield",
  tenacity: "statsicon/scaletenacity",
  range: "statsicon/scalerange",
  gold: "gameplay/goldcoins",
};

export function statIconUrl(kind: StatKind): string {
  return `${TEXT_ICONS}/${STAT_ICON[kind]}.png`;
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
