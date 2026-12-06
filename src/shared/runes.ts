import { convertFileSrc } from "@tauri-apps/api/core";

const IN_TAURI = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
const BASE = IN_TAURI ? convertFileSrc("", "scio-icon") : null;

export const DDRAGON = BASE === null ? "https://ddragon.leagueoflegends.com/cdn" : `${BASE}ddragon`;
export const CDRAGON = BASE === null ? "https://raw.communitydragon.org/latest" : `${BASE}cdragon`;

const PERK_BASE = `${CDRAGON}/plugins/rcp-be-lol-game-data/global/default/v1/perk-images/`;

const RUNES: Readonly<Record<number, readonly [string, string, string?]>> = {
  8000: ["Précision", "styles/7201_precision.png"],
  8100: ["Domination", "styles/7200_domination.png"],
  8200: ["Sorcellerie", "styles/7202_sorcery.png"],
  8300: ["Inspiration", "styles/7203_whimsy.png"],
  8400: ["Volonté", "styles/7204_resolve.png"],
  8005: ["Attaque soutenue", "styles/precision/presstheattack/presstheattack.png", "3 attaques : la cible subit plus de dégâts"],
  8008: ["Tempo mortel", "styles/precision/lethaltempo/lethaltempotemp.png", "Vitesse d'attaque croissante en combat"],
  8009: ["Présence d'esprit", "styles/precision/presenceofmind/presenceofmind.png", "Mana rendu en touchant un champion"],
  8010: ["Conquérant", "styles/precision/conqueror/conqueror.png", "Force adaptative et soins en combat long"],
  8014: ["Coup de grâce", "styles/precision/coupdegrace/coupdegrace.png", "Plus de dégâts sous 40 % PV"],
  8017: ["Abattage", "styles/precision/cutdown/cutdown.png", "Plus de dégâts contre plus de PV max"],
  8021: ["Jeu de jambes", "styles/precision/fleetfootwork/fleetfootwork.png", "Attaque chargée : soin et vitesse"],
  8105: ["Chasseur acharné", "styles/domination/relentlesshunter/relentlesshunter.png", "Vitesse hors combat par élimination"],
  8106: ["Chasseur ultime", "styles/domination/ultimatehunter/ultimatehunter.png", "Hâte de l'ultime par élimination"],
  8112: ["Électrocution", "styles/domination/electrocute/electrocute.png", "3 coups en 3 s : dégâts bonus"],
  8124: ["Prédateur", "styles/domination/predator/predator.png"],
  8126: ["Coup bas", "styles/domination/cheapshot/cheapshot.png", "Dégâts bruts sur cible contrôlée"],
  8128: ["Moisson noire", "styles/domination/darkharvest/darkharvest.png", "Dégâts bonus sur cible à bas PV"],
  8135: ["Chasseur de trésors", "styles/domination/treasurehunter/treasurehunter.png", "Or bonus par élimination unique"],
  8137: ["Sixième sens", "styles/domination/sixthsense/sixthsense.png"],
  8138: ["Arracheur d'œil", "styles/domination/eyeballcollection/eyeballcollection.png", "Force adaptative par élimination"],
  8139: ["Goût du sang", "styles/domination/tasteofblood/greenterror_tasteofblood.png", "Soin en touchant un champion"],
  8140: ["Souvenirs épouvantables", "styles/domination/grislymementos/grislymementos.png"],
  8141: ["Balise de profondeur", "styles/domination/deepward/deepward.png"],
  8143: ["Ruée offensive", "styles/domination/suddenimpact/suddenimpact.png", "Pénétration après un saut"],
  8210: ["Transcendance", "styles/sorcery/transcendence/transcendence.png", "Hâte, puis délais réduits par élimination"],
  8214: ["Invocation d'Aery", "styles/sorcery/summonaery/summonaery.png", "Dégâts ou bouclier à chaque sort"],
  8224: ["Arcaniste axiomatique", "styles/sorcery/nullifyingorb/axiom_arcanist.png"],
  8226: ["Ruban de mana", "styles/sorcery/manaflowband/manaflowband.png", "Mana max et régénération"],
  8229: ["Comète arcanique", "styles/sorcery/arcanecomet/arcanecomet.png", "Comète sur la cible d'un sort"],
  8230: ["Assaut du maraudeur", "styles/sorcery/phaserush/stormraiderssurgeruneicon2.png", "3 coups : vitesse de déplacement"],
  8232: ["Marche sur l'eau", "styles/sorcery/waterwalking/waterwalking.png"],
  8233: ["Concentration absolue", "styles/sorcery/absolutefocus/absolutefocus.png", "Force adaptative au-dessus de 70 % PV"],
  8234: ["Célérité", "styles/sorcery/celerity/celeritytemp.png", "Vitesse de déplacement bonus"],
  8236: ["Tempête menaçante", "styles/sorcery/gatheringstorm/gatheringstorm.png", "Force adaptative croissante avec le temps"],
  8237: ["Brûlure", "styles/sorcery/scorch/scorch.png", "Brûle la cible d'un sort"],
  8242: ["Inébranlable", "styles/sorcery/unflinching/unflinching.png"],
  8275: ["Manteau nuageux", "styles/sorcery/nimbuscloak/6361.png", "Vitesse après un sort d'invocateur"],
  8299: ["Baroud d'honneur", "styles/sorcery/laststand/laststand.png", "Plus de dégâts à bas PV"],
  8304: ["Chaussures magiques", "styles/inspiration/magicalfootwear/magicalfootwear.png", "Bottes gratuites à 12 min"],
  8306: ["Canaliportation Hextech", "styles/inspiration/hextechflashtraption/hextechflashtraption.png"],
  8313: ["Triple tonique", "styles/inspiration/perfecttiming/alchemistcabinet.png"],
  8316: ["Polyvalence", "styles/inspiration/jackofalltrades/jackofalltrades2.png"],
  8321: ["Remise immédiate", "styles/inspiration/cashback/cashback2.png", "Rembourse une part des achats"],
  8345: ["Livraison de biscuits", "styles/inspiration/biscuitdelivery/biscuitdelivery.png", "Biscuits : PV et mana"],
  8347: ["Savoir cosmique", "styles/inspiration/cosmicinsight/cosmicinsight.png", "Hâte des sorts d'invocateur et objets"],
  8351: ["Optimisation glaciale", "styles/inspiration/glacialaugment/glacialaugment.png", "Ralentit après un contrôle"],
  8352: ["Philtre de chronodistorsion", "styles/inspiration/timewarptonic/timewarptonic.png"],
  8360: ["Grimoire déchaîné", "styles/inspiration/unsealedspellbook/unsealedspellbook.png", "Change de sort d'invocateur"],
  8369: ["Premier coup", "styles/inspiration/firststrike/firststrike.png", "Or et dégâts en ouvrant le combat"],
  8401: ["Coup de bouclier", "styles/resolve/mirrorshell/mirrorshell.png", "Dégâts quand tu reçois un bouclier"],
  8410: ["Vitesse d'approche", "styles/resolve/approachvelocity/approachvelocity.png", "Vitesse vers les ennemis contrôlés"],
  8429: ["Conditionnement", "styles/resolve/conditioning/conditioning.png", "Résistances bonus après 12 min"],
  8437: ["Poigne de l'immortel", "styles/resolve/graspoftheundying/graspoftheundying.png", "Dégâts et PV max en combat"],
  8439: ["Après-coup", "styles/resolve/veteranaftershock/veteranaftershock.png", "Résistances puis onde après un contrôle"],
  8444: ["Second souffle", "styles/resolve/secondwind/secondwind.png", "Soin après des dégâts d'un champion"],
  8446: ["Démolition", "styles/resolve/demolish/demolish.png", "Dégâts bonus aux tourelles"],
  8451: ["Surcroissance", "styles/resolve/overgrowth/overgrowth.png", "PV max croissants"],
  8453: ["Revitalisation", "styles/resolve/revitalize/revitalize.png", "Soins et boucliers renforcés"],
  8463: ["Fontaine de vie", "styles/resolve/fontoflife/fontoflife.png", "Soigne un allié sur cible ralentie"],
  8465: ["Gardien", "styles/resolve/guardian/guardian.png", "Bouclier pour toi et un allié proche"],
  8473: ["Plaque d'os", "styles/resolve/boneplating/boneplating.png", "Réduit les dégâts du prochain combo"],
  8992: ["Toucher de feu mortel", "styles/sorcery/deathfiretouch/deathfire_touch_keystone.png"],
  9101: ["Absorption vitale", "styles/precision/absorblife/absorblife.png", "Soin par élimination"],
  9103: ["Légende\u00A0: sangsue", "styles/precision/legendbloodline/legendbloodline.png", "Vol de vie par cumul"],
  9104: ["Légende : alacrité", "styles/precision/legendalacrity/legendalacrity.png", "Vitesse d'attaque par cumul"],
  9105: ["Légende : accélération", "styles/precision/legendhaste/legendhaste.png", "Hâte par cumul"],
  9111: ["Triomphe", "styles/precision/triumph.png", "Soin et or par élimination"],
  9923: ["Déluge de lames", "styles/domination/hailofblades/hailofblades.png", "Attaques rapides à l'engagement"],
  5001: ["PV par niveau", "statmods/statmodshealthplusicon.png"],
  5005: ["+10% Vit. attaque", "statmods/statmodsattackspeedicon.png"],
  5007: ["+8 Hâte", "statmods/statmodscdrscalingicon.png"],
  5008: ["+9 Force adaptative", "statmods/statmodsadaptiveforceicon.png"],
  5010: ["+2% Vit. dépl.", "statmods/statmodsmovementspeedicon.png"],
  5011: ["+65 PV", "statmods/statmodshealthscalingicon.png"],
  5013: ["+10% Ténacité", "statmods/statmodstenacityicon.png"],
};

export const RUNE_TREES: Readonly<Record<number, readonly (readonly number[])[]>> = {
  8100: [[8112, 8128, 9923], [8126, 8139, 8143], [8137, 8140, 8141], [8135, 8105, 8106]],
  8000: [[8005, 8008, 8021, 8010], [9101, 9111, 8009], [9104, 9105, 9103], [8014, 8017, 8299]],
  8200: [[8214, 8229, 8230, 8992], [8224, 8226, 8275], [8210, 8234, 8233], [8237, 8232, 8236]],
  8300: [[8351, 8360, 8369], [8306, 8304, 8321], [8313, 8352, 8345], [8347, 8410, 8316]],
  8400: [[8437, 8439, 8465], [8446, 8463, 8401], [8429, 8444, 8473], [8451, 8453, 8242]],
};

export const STAT_SHARD_ROWS: readonly (readonly number[])[] = [
  [5008, 5005, 5007],
  [5008, 5010, 5001],
  [5011, 5013, 5001],
];

const SUMMONER_SPELLS: Readonly<Record<number, readonly [string, string, readonly string[]]>> = {
  1: ["Purge", "SummonerBoost", ["purge", "cleanse"]],
  3: ["Fatigue", "SummonerExhaust", ["fatigue", "epuisement", "exhaust"]],
  4: ["Saut éclair", "SummonerFlash", ["sauteclair", "flash"]],
  6: ["Fantôme", "SummonerHaste", ["fantome", "ghost"]],
  7: ["Soins", "SummonerHeal", ["soin", "heal"]],
  11: ["Châtiment", "SummonerSmite", ["chatiment", "smite"]],
  12: ["Téléportation", "SummonerTeleport", ["teleport"]],
  13: ["Clarté", "SummonerMana", ["clarte", "clarity"]],
  14: ["Embrasement", "SummonerDot", ["embrasement", "ignite"]],
  21: ["Barrière", "SummonerBarrier", ["barriere", "barrier"]],
  32: ["Boule de neige", "SummonerSnowball", ["bouledeneige", "snowball", "marquage", "mark"]],
};

const SPELL_ENTRIES = Object.values(SUMMONER_SPELLS);

export function normalizeKey(value: string): string {
  return value.normalize("NFD").replaceAll(/\p{Diacritic}/gu, "").replaceAll(/[^a-z0-9]/giu, "").toLowerCase();
}

export function runeName(id: number): string {
  return RUNES[id]?.[0] ?? `Rune #${String(id)}`;
}

export function runeEffect(id: number): string | null {
  return RUNES[id]?.[2] ?? null;
}

export function runeIdByName(name: string): number | null {
  const key = normalizeKey(name);
  const match = Object.entries(RUNES).find(([, [label]]) => normalizeKey(label) === key);
  return match === undefined ? null : Number(match[0]);
}

export function runeIconUrl(id: number): string | null {
  const path = RUNES[id]?.[1];
  return path === undefined ? null : `${PERK_BASE}${path}`;
}

export function summonerSpellName(id: number): string {
  return SUMMONER_SPELLS[id]?.[0] ?? `Sort #${String(id)}`;
}

export function summonerSpellKeyById(id: number): string | null {
  return SUMMONER_SPELLS[id]?.[1] ?? null;
}

export function summonerSpellKeyByName(name: string): string | null {
  const norm = normalizeKey(name);
  return SPELL_ENTRIES.find(([, , keywords]) => keywords.some((kw) => norm.includes(kw)))?.[1] ?? null;
}
