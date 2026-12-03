import { CDRAGON } from "./icon-sources";

const PERK_BASE = `${CDRAGON}/plugins/rcp-be-lol-game-data/global/default/v1/perk-images/`;

const RUNES: Readonly<Record<number, readonly [string, string]>> = {
  8000: ["Précision", "styles/7201_precision.png"],
  8100: ["Domination", "styles/7200_domination.png"],
  8200: ["Sorcellerie", "styles/7202_sorcery.png"],
  8300: ["Inspiration", "styles/7203_whimsy.png"],
  8400: ["Volonté", "styles/7204_resolve.png"],
  8005: ["Attaque soutenue", "styles/precision/presstheattack/presstheattack.png"],
  8008: ["Tempo mortel", "styles/precision/lethaltempo/lethaltempotemp.png"],
  8009: ["Présence d'esprit", "styles/precision/presenceofmind/presenceofmind.png"],
  8010: ["Conquérant", "styles/precision/conqueror/conqueror.png"],
  8014: ["Coup de grâce", "styles/precision/coupdegrace/coupdegrace.png"],
  8017: ["Abattage", "styles/precision/cutdown/cutdown.png"],
  8021: ["Jeu de jambes", "styles/precision/fleetfootwork/fleetfootwork.png"],
  8106: ["Chasseur ultime", "styles/domination/ultimatehunter/ultimatehunter.png"],
  8112: ["Électrocution", "styles/domination/electrocute/electrocute.png"],
  8124: ["Prédateur", "styles/domination/predator/predator.png"],
  8128: ["Moisson noire", "styles/domination/darkharvest/darkharvest.png"],
  8135: ["Chasseur de trésors", "styles/domination/treasurehunter/treasurehunter.png"],
  8138: ["Arracheur d'œil", "styles/domination/eyeballcollection/eyeballcollection.png"],
  8139: ["Goût du sang", "styles/domination/tasteofblood/greenterror_tasteofblood.png"],
  8140: ["Souvenirs épouvantables", "styles/domination/grislymementos/grislymementos.png"],
  8143: ["Ruée offensive", "styles/domination/suddenimpact/suddenimpact.png"],
  8210: ["Transcendance", "styles/sorcery/transcendence/transcendence.png"],
  8214: ["Invocation d'Aery", "styles/sorcery/summonaery/summonaery.png"],
  8226: ["Ruban de mana", "styles/sorcery/manaflowband/manaflowband.png"],
  8229: ["Comète arcanique", "styles/sorcery/arcanecomet/arcanecomet.png"],
  8230: ["Assaut du maraudeur", "styles/sorcery/phaserush/stormraiderssurgeruneicon2.png"],
  8236: ["Tempête menaçante", "styles/sorcery/gatheringstorm/gatheringstorm.png"],
  8237: ["Brûlure", "styles/sorcery/scorch/scorch.png"],
  8299: ["Baroud d'honneur", "styles/sorcery/laststand/laststand.png"],
  8304: ["Chaussures magiques", "styles/inspiration/magicalfootwear/magicalfootwear.png"],
  8345: ["Livraison de biscuits", "styles/inspiration/biscuitdelivery/biscuitdelivery.png"],
  8347: ["Savoir cosmique", "styles/inspiration/cosmicinsight/cosmicinsight.png"],
  8351: ["Optimisation glaciale", "styles/inspiration/glacialaugment/glacialaugment.png"],
  8360: ["Grimoire déchaîné", "styles/inspiration/unsealedspellbook/unsealedspellbook.png"],
  8369: ["Premier coup", "styles/inspiration/firststrike/firststrike.png"],
  8429: ["Conditionnement", "styles/resolve/conditioning/conditioning.png"],
  8437: ["Poigne de l'immortel", "styles/resolve/graspoftheundying/graspoftheundying.png"],
  8444: ["Second souffle", "styles/resolve/secondwind/secondwind.png"],
  8439: ["Après-coup", "styles/resolve/veteranaftershock/veteranaftershock.png"],
  8446: ["Démolition", "styles/resolve/demolish/demolish.png"],
  8451: ["Surcroissance", "styles/resolve/overgrowth/overgrowth.png"],
  8463: ["Fontaine de vie", "styles/resolve/fontoflife/fontoflife.png"],
  8473: ["Plaque d'os", "styles/resolve/boneplating/boneplating.png"],
  9104: ["Légende : alacrité", "styles/precision/legendalacrity/legendalacrity.png"],
  9105: ["Légende : accélération", "styles/precision/legendhaste/legendhaste.png"],
  9111: ["Triomphe", "styles/precision/triumph.png"],
  5001: ["PV par niveau", "statmods/statmodshealthplusicon.png"],
  5005: ["+10% Vit. attaque", "statmods/statmodsattackspeedicon.png"],
  5007: ["+8 Hâte", "statmods/statmodscdrscalingicon.png"],
  5008: ["+9 Force adaptative", "statmods/statmodsadaptiveforceicon.png"],
  5010: ["+2% Vit. dépl.", "statmods/statmodsmovementspeedicon.png"],
  5011: ["+65 PV", "statmods/statmodshealthscalingicon.png"],
  5013: ["+10% Ténacité", "statmods/statmodstenacityicon.png"],
  8105: ["Chasseur acharné", "styles/domination/relentlesshunter/relentlesshunter.png"],
  8126: ["Coup bas", "styles/domination/cheapshot/cheapshot.png"],
  8137: ["Sixième sens", "styles/domination/sixthsense/sixthsense.png"],
  8141: ["Balise de profondeur", "styles/domination/deepward/deepward.png"],
  8224: ["Arcaniste axiomatique", "styles/sorcery/nullifyingorb/axiom_arcanist.png"],
  8232: ["Marche sur l'eau", "styles/sorcery/waterwalking/waterwalking.png"],
  8233: ["Concentration absolue", "styles/sorcery/absolutefocus/absolutefocus.png"],
  8234: ["Célérité", "styles/sorcery/celerity/celeritytemp.png"],
  8242: ["Inébranlable", "styles/sorcery/unflinching/unflinching.png"],
  8275: ["Manteau nuageux", "styles/sorcery/nimbuscloak/6361.png"],
  8306: ["Canaliportation Hextech", "styles/inspiration/hextechflashtraption/hextechflashtraption.png"],
  8313: ["Triple tonique", "styles/inspiration/perfecttiming/alchemistcabinet.png"],
  8316: ["Polyvalence", "styles/inspiration/jackofalltrades/jackofalltrades2.png"],
  8321: ["Remise immédiate", "styles/inspiration/cashback/cashback2.png"],
  8352: ["Philtre de chronodistorsion", "styles/inspiration/timewarptonic/timewarptonic.png"],
  8401: ["Coup de bouclier", "styles/resolve/mirrorshell/mirrorshell.png"],
  8410: ["Vitesse d'approche", "styles/resolve/approachvelocity/approachvelocity.png"],
  8453: ["Revitalisation", "styles/resolve/revitalize/revitalize.png"],
  8465: ["Gardien", "styles/resolve/guardian/guardian.png"],
  8992: ["Toucher de feu mortel", "styles/sorcery/deathfiretouch/deathfire_touch_keystone.png"],
  9101: ["Absorption vitale", "styles/precision/absorblife/absorblife.png"],
  9103: ["Légende : sangsue", "styles/precision/legendbloodline/legendbloodline.png"],
  9923: ["Déluge de lames", "styles/domination/hailofblades/hailofblades.png"],
};

const RUNE_EFFECTS: Readonly<Record<number, string>> = {
  8005: "3 attaques : la cible subit plus de dégâts",
  8008: "Vitesse d'attaque croissante en combat",
  8009: "Mana rendu en touchant un champion",
  8010: "Force adaptative et soins en combat long",
  8014: "Plus de dégâts sous 40 % PV",
  8017: "Plus de dégâts contre plus de PV max",
  8021: "Attaque chargée : soin et vitesse",
  8105: "Vitesse hors combat par élimination",
  8106: "Hâte de l'ultime par élimination",
  8112: "3 coups en 3 s : dégâts bonus",
  8126: "Dégâts bruts sur cible contrôlée",
  8128: "Dégâts bonus sur cible à bas PV",
  8135: "Or bonus par élimination unique",
  8138: "Force adaptative par élimination",
  8139: "Soin en touchant un champion",
  8143: "Pénétration après un saut",
  8210: "Hâte, puis délais réduits par élimination",
  8214: "Dégâts ou bouclier à chaque sort",
  8226: "Mana max et régénération",
  8229: "Comète sur la cible d'un sort",
  8230: "3 coups : vitesse de déplacement",
  8233: "Force adaptative au-dessus de 70 % PV",
  8234: "Vitesse de déplacement bonus",
  8236: "Force adaptative croissante avec le temps",
  8237: "Brûle la cible d'un sort",
  8275: "Vitesse après un sort d'invocateur",
  8299: "Plus de dégâts à bas PV",
  8304: "Bottes gratuites à 12 min",
  8321: "Rembourse une part des achats",
  8345: "Biscuits : PV et mana",
  8347: "Hâte des sorts d'invocateur et objets",
  8351: "Ralentit après un contrôle",
  8360: "Change de sort d'invocateur",
  8369: "Or et dégâts en ouvrant le combat",
  8401: "Dégâts quand tu reçois un bouclier",
  8410: "Vitesse vers les ennemis contrôlés",
  8429: "Résistances bonus après 12 min",
  8437: "Dégâts et PV max en combat",
  8439: "Résistances puis onde après un contrôle",
  8444: "Soin après des dégâts d'un champion",
  8446: "Dégâts bonus aux tourelles",
  8451: "PV max croissants",
  8453: "Soins et boucliers renforcés",
  8463: "Soigne un allié sur cible ralentie",
  8465: "Bouclier pour toi et un allié proche",
  8473: "Réduit les dégâts du prochain combo",
  9101: "Soin par élimination",
  9103: "Vol de vie par cumul",
  9104: "Vitesse d'attaque par cumul",
  9105: "Hâte par cumul",
  9111: "Soin et or par élimination",
  9923: "Attaques rapides à l'engagement",
};

const SUMMONER_SPELLS: Readonly<Record<number, readonly [string, string]>> = {
  1: ["Purge", "SummonerBoost"],
  3: ["Fatigue", "SummonerExhaust"],
  4: ["Saut éclair", "SummonerFlash"],
  6: ["Fantôme", "SummonerHaste"],
  7: ["Soins", "SummonerHeal"],
  11: ["Châtiment", "SummonerSmite"],
  12: ["Téléportation", "SummonerTeleport"],
  13: ["Clarté", "SummonerMana"],
  14: ["Embrasement", "SummonerDot"],
  21: ["Barrière", "SummonerBarrier"],
  32: ["Boule de neige", "SummonerSnowball"],
};

const SPELL_KEYWORDS: readonly (readonly [string, string])[] = [
  ["sauteclair", "SummonerFlash"],
  ["flash", "SummonerFlash"],
  ["teleport", "SummonerTeleport"],
  ["embrasement", "SummonerDot"],
  ["ignite", "SummonerDot"],
  ["barriere", "SummonerBarrier"],
  ["barrier", "SummonerBarrier"],
  ["chatiment", "SummonerSmite"],
  ["smite", "SummonerSmite"],
  ["fantome", "SummonerHaste"],
  ["ghost", "SummonerHaste"],
  ["soin", "SummonerHeal"],
  ["heal", "SummonerHeal"],
  ["purge", "SummonerBoost"],
  ["cleanse", "SummonerBoost"],
  ["fatigue", "SummonerExhaust"],
  ["epuisement", "SummonerExhaust"],
  ["exhaust", "SummonerExhaust"],
  ["bouledeneige", "SummonerSnowball"],
  ["snowball", "SummonerSnowball"],
  ["marquage", "SummonerSnowball"],
  ["mark", "SummonerSnowball"],
  ["clarte", "SummonerMana"],
  ["clarity", "SummonerMana"],
];

export function normalizeKey(value: string): string {
  return value
    .normalize("NFD")
    .replaceAll(/\p{Diacritic}/gu, "")
    .replaceAll(/[^a-z0-9]/giu, "")
    .toLowerCase();
}

export function runeName(id: number): string {
  return RUNES[id]?.[0] ?? `Rune #${String(id)}`;
}

export function runeEffect(id: number): string | null {
  return RUNE_EFFECTS[id] ?? null;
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
  return SPELL_KEYWORDS.find(([keyword]) => norm.includes(keyword))?.[1] ?? null;
}
