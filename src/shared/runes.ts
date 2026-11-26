const RUNE_TREE_NAMES: Readonly<Record<number, string>> = {
  8000: "Précision",
  8100: "Domination",
  8200: "Sorcellerie",
  8300: "Inspiration",
  8400: "Volonté",
};

const RUNE_PERK_NAMES: Readonly<Record<number, string>> = {
  8005: "Attaque soutenue",
  8008: "Tempo mortel",
  8009: "Présence d'esprit",
  8010: "Conquérant",
  8014: "Coup de grâce",
  8017: "Abattage",
  8021: "Jeu de jambes",
  8106: "Chasseur ultime",
  8112: "Électrocution",
  8124: "Moisson noire",
  8128: "Moisson noire",
  8135: "Chasseur de trésors",
  8138: "Arracheur d'œil",
  8139: "Goût du sang",
  8140: "Souvenir macabre",
  8143: "Ruée offensive",
  8210: "Transcendance",
  8214: "Invocation d'Aery",
  8226: "Ruban de mana",
  8229: "Comète arcanique",
  8230: "Rush phasique",
  8236: "Tempête menaçante",
  8237: "Brûlure",
  8304: "Chaussures magiques",
  8345: "Livraison de biscuits",
  8347: "Savoir cosmique",
  8351: "Optimisation glaciale",
  8360: "Grimoire déchaîné",
  8369: "Premier coup",
  8429: "Conditionnement",
  8437: "Poigne de l'immortel",
  8439: "Après-coup",
  8446: "Démolition",
  8451: "Surcroissance",
  8463: "Fontaine de vie",
  8473: "Plaque d'os",
  9104: "Légende : alacrité",
  9105: "Légende : hâte",
  9111: "Triomphe",
  8299: "Baroud d'honneur",
  5001: "PV par niveau",
  5005: "+10% Vit. attaque",
  5007: "+8 Hâte",
  5008: "+9 Force adaptative",
  5010: "+2% Vit. dépl.",
  5011: "+65 PV",
  5013: "+10% Ténacité",
};

const SUMMONER_SPELL_NAMES: Readonly<Record<number, string>> = {
  1: "Purge",
  3: "Épuisement",
  4: "Saut éclair",
  6: "Fantôme",
  7: "Soins",
  11: "Châtiment",
  12: "Téléportation",
  13: "Clarté",
  14: "Embrasement",
  21: "Barrière",
  32: "Marquage",
};

export function runeTreeName(id: number): string {
  return RUNE_TREE_NAMES[id] ?? `Arbre #${String(id)}`;
}

export function runePerkName(id: number): string {
  return RUNE_PERK_NAMES[id] ?? `Rune #${String(id)}`;
}

export function summonerSpellName(id: number): string {
  return SUMMONER_SPELL_NAMES[id] ?? `Sort #${String(id)}`;
}
