use std::collections::BTreeMap;

use crate::data::semantics::ItemSemantics;
use crate::data::types::{
    AramBalanceModifiers, AugmentEntry, AugmentRarity, ChampionArchetype, ChampionBaseStats,
    ChampionProfile, DamageProfile, FunctionalTag, ItemEntry, ItemGold, ItemSheet, ItemTier,
    MapMask, NormalizedStats, PatchDatabase, ScalingCurve, known_champion_primary_role,
};

const ITEMS_TABLE: &str = "\
1001|Bottes|B|300|300|*||ms=25.0
2003|Potion de soin|C|50|50|*||
2055|Balise de contrôle|C|75|75|R||
1056|Anneau de Doran|S|400|400|R||ap=18.0,hp=90.0
1055|Lame de Doran|S|450|450|R||ad=10.0,hp=80.0,ls=0.035
1054|Bouclier de Doran|S|450|450|R||hp=110.0
2051|Corne du gardien|S|950|950|A||hp=150.0
1026|Baguette explosive|b|850|850|*||ap=45.0
1027|Cristal de saphir|b|300|300|*||mana=300.0
1028|Cristal de rubis|b|400|400|*||hp=150.0
1031|Cotte de mailles|b|800|800|*||armor=40.0
1033|Cape de néant|b|400|400|*||mr=20.0
1057|Manteau de négatron|b|850|850|*|1033|mr=45.0
1036|Épée longue|b|350|350|*||ad=10.0
1037|Pioche|b|875|875|*||ad=25.0
1038|BF Glaive|b|1300|1300|*||ad=40.0
1018|Cape d'agilité|b|600|600|*||crit=0.15
1052|Tome d'amplification|b|400|400|*||ap=20.0
1058|Baguette trop grosse|b|1200|1200|*||ap=65.0
2022|Particule brillante|b|250|250|*||ah=5.0
3070|Larme de la déesse|b|400|400|*||mana=240.0
3802|Chapitre perdu|E|250|1200|*|1052,1027,2022|ap=40.0,mana=300.0,ah=10.0
3145|Alternateur Hextech|E|300|1100|*|1052,1052|ap=45.0
4632|Barrière verdoyante|E|400|1600|*|1052,1052,1033|ap=40.0,mr=25.0
2420|Protège-bras du savant|E|500|1600|*|1052,1052|ap=40.0,armor=25.0
3155|Hexterminateur|E|200|1300|*|1036,1033,1036|ad=25.0,mr=25.0
3133|Marteau de Caulfield|E|350|1050|*|1036,1036|ad=20.0,ah=10.0
3044|Phage|E|350|1100|*|1028,1036|ad=15.0,hp=200.0
3067|Gemme exaltante|E|150|800|*|1028,2022|hp=200.0,ah=10.0
3916|Orbe de l'oubli|E|400|800|*|1052|ap=25.0
3123|Marque du bourreau|E|450|800|*|1036|ad=15.0
3076|Armure roncière|E|200|800|*||armor=30.0
3140|Ceinture de mercure|E|900|1300|*|1033|mr=30.0
3020|Chaussures de sorcier|B|800|1100|*|1001|mpen_flat=12.0,ms=45.0
3111|Sandales de Mercure|B|950|1250|*|1001|mr=20.0,tenacity=0.30,ms=45.0
3047|Coques en acier|B|900|1200|*|1001|armor=25.0,ms=45.0
3006|Jambières du berzerker|B|800|1100|*|1001|as=0.25,ms=45.0
3158|Bottes de lucidité|B|600|900|*|1001|ah=10.0,ms=45.0
3009|Bottes de célérité|B|700|1000|*|1001|ms=55.0
3118|Malignité|L|650|2700|*|3802,1026|ap=85.0,mana=600.0,ah=15.0
6655|Compagnon de Luden|L|150|2850|*|3802,3145,1052|ap=100.0,mana=600.0,ah=10.0
4645|Flamme-ombre|L|900|3200|*|1058,3145|ap=110.0,mpen_flat=15.0
4628|Concentration lointaine|L|550|2700|*|3145,1026|ap=90.0,ah=25.0
3157|Sablier de Zhonya|L|450|3250|*|2420,1058|ap=105.0,armor=50.0
3102|Voile de la banshee|L|200|3000|*|4632,1058|ap=105.0,mr=40.0
6653|Tourment de Liandry|L|950|3000|*|1026,1028|ap=70.0,hp=300.0
3135|Bâton du vide|L|1300|3000|*|1026|ap=95.0,mpen_pct=0.40
3165|Morellonomicon|L|800|2850|*|3916,1026,1028|ap=75.0,hp=350.0,ah=15.0
3089|Coiffe de Rabadon|L|1200|3600|*|1058,1058|ap=130.0
3115|Dent de Nashor|L|700|2900|*|1026|ap=80.0,as=0.50,ah=15.0
3087|Poignard de Statikk|L|600|2700|*|1037|ad=50.0,as=0.35
3031|Lame d'infini|L|625|3400|*|1038,1037,1018|ad=70.0,crit=0.25
3032|Flèches sauvages de Yun Tal|L|800|3000|*|1038,1036|ad=55.0,as=0.35,crit=0.25
3085|Ouragan de Runaan|L|850|2650|*|1018|as=0.40,crit=0.25
3046|Danseur fantôme|L|850|2650|*|1018|as=0.60,crit=0.25
6672|Tueur de krakens|L|700|3100|*|1037|ad=45.0,as=0.40
3036|Salutations de Dominik|L|700|3100|*|1018,1036|ad=35.0,crit=0.25,apen=0.35
3033|Rappel mortel|L|600|3300|*|3123,1018|ad=35.0,crit=0.25,apen=0.30
3072|Soif-de-sang|L|625|3400|*|1038,1037|ad=80.0,ls=0.15
3026|Ange gardien|L|1100|3200|*|1038,1031|ad=55.0,armor=45.0
3071|Couperet noir|L|225|3000|*|3044,1037,3067|ad=40.0,hp=400.0,ah=20.0
6610|Ciel éventré|L|750|3100|*|3133,1028|ad=40.0,hp=400.0,ah=10.0
3156|Gueule de Malmortius|L|750|3100|*|3155,3133|ad=60.0,mr=40.0,ah=15.0
3053|Gage de Sterak|L|800|3200|*|1037,1028|ad=45.0,hp=400.0,tenacity=0.20
6673|Arc-bouclier immortel|L|700|3000|*|1037,1018|ad=55.0,crit=0.25
6692|Éclipse|L|800|2900|*|3133,1037|ad=60.0,ah=15.0
6697|Hubris|L|800|3000|*|3133|ad=60.0,leth=18.0,ah=15.0
3084|Cœuracier|L|700|3000|*|1028|hp=900.0
3083|Armure de Warmog|L|700|3100|*|1028|hp=1000.0
3068|Égide solaire|L|700|2700|*|1028,1031|hp=350.0,armor=50.0
3075|Cotte épineuse|L|700|2450|*|3076,1031|hp=150.0,armor=75.0
3065|Visage spirituel|L|700|2700|*|3067,1057|hp=400.0,mr=50.0,ah=10.0
3190|Médaillon de l'Iron Solari|L|600|2200|*|3067,1033|hp=200.0,armor=25.0,mr=25.0,ah=10.0
3504|Encensoir ardent|L|600|2200|*|1052|ap=45.0,hsp=0.10
6617|Régénérateur de pierre de lune|L|700|2200|*|3067|ap=25.0,hp=200.0,hsp=0.12";

const CHAMPS_TABLE: &str = "\
103|Ahri|Ahri|MA|0.15,0.82,0.03|0.55,0.72,0.68|0.97,1.00,1.00,0
134|Syndra|Syndra|M|0.10,0.88,0.02|0.55,0.78,0.76|1.00,1.00,1.00,15
61|Orianna|Orianna|M|0.12,0.86,0.02|0.52,0.76,0.84|0.95,1.05,0.90,0
105|Fizz|Fizz|AM|0.18,0.80,0.02|0.58,0.82,0.65|1.05,0.95,1.00,0
517|Sylas|Sylas|MA|0.14,0.84,0.02|0.56,0.82,0.74|1.00,0.95,1.05,0
112|Viktor|Viktor|M|0.08,0.90,0.02|0.42,0.76,0.92|0.95,1.05,1.00,0
157|Yasuo|Yasuo|FA|0.86,0.12,0.02|0.60,0.78,0.82|1.00,1.00,1.00,0
777|Yone|Yone|AF|0.72,0.25,0.03|0.50,0.80,0.88|1.05,0.95,1.00,0
238|Zed|Zed|A|0.92,0.06,0.02|0.72,0.85,0.55|1.05,0.95,1.00,0
99|Lux|Lux|MS|0.08,0.90,0.02|0.58,0.74,0.74|0.90,1.05,0.85,-10
222|Jinx|Jinx|K|0.90,0.08,0.02|0.30,0.70,0.96|0.95,1.05,1.00,0
145|Kaisa|Kai'Sa|K|0.68,0.30,0.02|0.42,0.76,0.90|1.00,1.00,1.00,0
58|Renekton|Renekton|FT|0.86,0.08,0.06|0.92,0.68,0.40|1.05,0.95,1.00,0
266|Aatrox|Aatrox|F|0.90,0.04,0.06|0.60,0.82,0.62|1.05,0.95,1.00,0
254|Vi|Vi|F|0.90,0.06,0.04|0.62,0.76,0.58|1.05,0.95,1.00,0
234|Viego|Viego|FA|0.88,0.08,0.04|0.55,0.78,0.82|1.05,0.95,1.00,0
412|Thresh|Thresh|ST|0.35,0.63,0.02|0.64,0.72,0.64|1.00,1.00,1.00,0
111|Nautilus|Nautilus|TS|0.30,0.68,0.02|0.65,0.68,0.55|0.95,1.08,1.00,0
516|Ornn|Ornn|T|0.42,0.56,0.02|0.55,0.78,0.90|0.90,1.05,1.00,0
16|Soraka|Soraka|SM|0.15,0.83,0.02|0.55,0.72,0.78|1.00,1.00,0.90,0
36|DrMundo|Dr. Mundo|TF|0.65,0.32,0.03|0.45,0.70,0.85|0.95,1.05,1.00,0
117|Lulu|Lulu|SM|0.20,0.78,0.02|0.52,0.76,0.82|1.00,1.00,1.05,0
223|TahmKench|Tahm Kench|TS|0.35,0.62,0.03|0.60,0.70,0.68|1.00,1.00,1.00,0
90|Malzahar|Malzahar|M|0.10,0.88,0.02|0.48,0.74,0.78|0.92,1.08,1.00,0";

const AUGMENTS_TABLE: &str = "\
1001|tap_dancer|Danseur de claquettes|P|Vos attaques octroient vitesse de déplacement et vitesse d'attaque cumulables.
1002|scoped_weapons|Armes à lunette|G|+75 portée d'attaque à distance et tempo carry.
1003|dual_wield|Ambidextrie|P|Double attaque à l'impact avec vitesse d'attaque accrue.
1004|celestial_body|Corps céleste|G|+1 000 PV max, mais -10 % dégâts infligés.
1005|symphony_of_war|Symphonie de la guerre|P|Tempo mortel et Conquérant actifs simultanément sur vos attaques.
1006|vulnerability|Vulnérabilité|G|Vos objets et dégâts sur la durée peuvent infliger des coups critiques.
1007|deft|Agile|S|+60 % vitesse d'attaque bonus.
1008|jeweled_gauntlet|Gantelet précieux|P|Vos compétences peuvent infliger des coups critiques avec la puissance.
1009|lightning_strikes|Frappes éclair|G|Vitesse d'attaque bonus convertie en dégâts magiques à l'impact.
1010|witchful_thinking|Pensée magique|S|+70 puissance.
1011|eureka|Eurêka|P|Convertit votre puissance en accélération de compétence.
1012|adapt|Adaptation|S|Convertit les dégâts d'attaque bonus en puissance.
1013|goliath|Goliath|P|+35 % PV max et taille augmentée, plus dégâts adaptatifs.
1014|typhoon|Typhon|S|Vos attaques lancent un projectile supplémentaire à l'impact.
1015|marksmage|Tireur mage|G|Vos attaques infligent des dégâts magiques bonus basés sur votre puissance.
1016|first_aid_kit|Trousse de secours|S|+25 % puissance des soins et boucliers sur un allié.
1017|infernal_conduit|Conduit infernal|P|Vos compétences appliquent une brûlure cumulable qui réduit vos délais.
1018|scopiest_weapons|Armes à lunette ultime|P|+150 portée d'attaque à distance pour dominer les teamfights.";

#[must_use]
pub fn builtin_fallback_db() -> PatchDatabase {
    let sem = ItemSemantics::embedded().unwrap_or_default();
    PatchDatabase {
        patch: String::from("offline"),
        locale: String::from("fr_FR"),
        complete: false,
        items: parse_compact_items(ITEMS_TABLE, &sem),
        champions: parse_compact_champs(CHAMPS_TABLE),
        augments: parse_compact_augments(AUGMENTS_TABLE),
    }
}

#[must_use]
pub fn parse_compact_items(table: &str, sem: &ItemSemantics) -> BTreeMap<u32, ItemEntry> {
    table
        .lines()
        .filter_map(|line| parse_item_row(line, sem).map(|entry| (entry.id, entry)))
        .collect()
}

#[must_use]
pub(crate) fn parse_compact_champs(table: &str) -> BTreeMap<u32, ChampionProfile> {
    table
        .lines()
        .filter_map(|line| parse_champ_row(line).map(|profile| (profile.id, profile)))
        .collect()
}

fn parse_item_row(line: &str, sem: &ItemSemantics) -> Option<ItemEntry> {
    let mut parts = line.split('|');
    let id: u32 = parts.next()?.parse().ok()?;
    let name = parts.next()?;
    let tier = match parts.next()? {
        "B" => ItemTier::Boots,
        "C" => ItemTier::Consumable,
        "S" => ItemTier::Starter,
        "b" => ItemTier::Basic,
        "E" => ItemTier::Epic,
        _ => ItemTier::Legendary,
    };
    let base: u32 = parts.next()?.parse().ok()?;
    let total: u32 = parts.next()?.parse().ok()?;
    let maps = match parts.next()? {
        "R" => (true, false),
        "A" => (false, true),
        _ => (true, true),
    };
    let from = parse_u32_csv(parts.next()?);
    let stats = parse_stats_csv(parts.next()?);
    let mut tags = sem.tags_for(id);
    if stats.armor_pen_pct >= 0.15 && !tags.contains(&FunctionalTag::AntiArmor) {
        tags.push(FunctionalTag::AntiArmor);
    }
    if stats.magic_pen_pct >= 0.15 && !tags.contains(&FunctionalTag::AntiMr) {
        tags.push(FunctionalTag::AntiMr);
    }
    let spike = sem.spike_score_for(id).unwrap_or(match tier {
        ItemTier::Legendary => 1.0,
        ItemTier::Boots => 0.70,
        ItemTier::Epic => 0.60,
        ItemTier::Starter => 0.50,
        ItemTier::Basic => 0.35,
        ItemTier::Consumable => 0.25,
    });
    Some(ItemEntry {
        id,
        name: String::from(name),
        tier,
        gold: ItemGold {
            base,
            total,
            sell: total.saturating_mul(70) / 100,
            purchasable: true,
        },
        maps: MapMask {
            summoners_rift: maps.0,
            howling_abyss: maps.1,
        },
        from,
        into: Vec::new(),
        stats,
        exclusivity: sem.exclusivity_for(id),
        tags,
        passive_summary: sem
            .passive_override_for(id)
            .map_or_else(String::new, str::to_owned),
        component_spike_score: spike,
        sheet: ItemSheet::default(),
    })
}

fn parse_champ_row(line: &str) -> Option<ChampionProfile> {
    let mut parts = line.split('|');
    let id: u32 = parts.next()?.parse().ok()?;
    let key = parts.next()?;
    let name = parts.next()?;
    let archetypes: Vec<ChampionArchetype> = parts
        .next()?
        .chars()
        .filter_map(|c| match c {
            'M' => Some(ChampionArchetype::Mage),
            'K' => Some(ChampionArchetype::Marksman),
            'F' => Some(ChampionArchetype::Fighter),
            'A' => Some(ChampionArchetype::Assassin),
            'T' => Some(ChampionArchetype::Tank),
            'S' => Some(ChampionArchetype::Support),
            _ => None,
        })
        .collect();
    let dmg = parse_f32_triple(parts.next()?)?;
    let scl = parse_f32_triple(parts.next()?)?;
    let mut aram = parts.next()?.split(',');
    let aram_modifiers = AramBalanceModifiers {
        dmg_dealt: aram.next()?.parse().ok()?,
        dmg_taken: aram.next()?.parse().ok()?,
        shielding: aram.next()?.parse().ok()?,
        ability_haste: aram.next()?.parse().ok()?,
        ..AramBalanceModifiers::default()
    };
    Some(ChampionProfile {
        id,
        key: String::from(key),
        name: String::from(name),
        archetypes,
        primary_role: known_champion_primary_role(key),
        damage_profile: DamageProfile {
            physical: dmg.0,
            magic: dmg.1,
            true_dmg: dmg.2,
        },
        scaling: ScalingCurve {
            early: scl.0,
            mid: scl.1,
            late: scl.2,
        },
        aram_modifiers,
        base_stats: ChampionBaseStats::default(),
    })
}

fn parse_compact_augments(table: &str) -> BTreeMap<u32, AugmentEntry> {
    table
        .lines()
        .filter_map(|line| {
            let mut parts = line.split('|');
            let id: u32 = parts.next()?.parse().ok()?;
            let api_name = parts.next()?;
            let name = parts.next()?;
            let rarity = match parts.next()? {
                "S" => AugmentRarity::Silver,
                "G" => AugmentRarity::Gold,
                _ => AugmentRarity::Prismatic,
            };
            let description = parts.next()?;
            Some((
                id,
                AugmentEntry {
                    id,
                    api_name: String::from(api_name),
                    name: String::from(name),
                    rarity,
                    description: String::from(description),
                    tags: Vec::new(),
                    is_aram_mayhem: true,
                    icon: format!(
                        "assets/ux/cherry/augments/icons/{}_small.png",
                        api_name.replace('_', "")
                    ),
                },
            ))
        })
        .collect()
}

fn parse_u32_csv(raw: &str) -> Vec<u32> {
    if raw.is_empty() {
        return Vec::new();
    }
    raw.split(',')
        .filter_map(|part| part.parse().ok())
        .collect()
}

fn parse_f32_triple(raw: &str) -> Option<(f32, f32, f32)> {
    let mut it = raw.split(',');
    Some((
        it.next()?.parse().ok()?,
        it.next()?.parse().ok()?,
        it.next()?.parse().ok()?,
    ))
}

fn parse_stats_csv(raw: &str) -> NormalizedStats {
    let mut s = NormalizedStats::default();
    for pair in raw.split(',').filter(|p| !p.is_empty()) {
        let Some((key, val_str)) = pair.split_once('=') else {
            continue;
        };
        let Ok(val) = val_str.parse::<f32>() else {
            continue;
        };
        match key {
            "ad" => s.ad = val,
            "ap" => s.ap = val,
            "hp" => s.hp = val,
            "armor" => s.armor = val,
            "mr" => s.mr = val,
            "as" => s.attack_speed = val,
            "crit" => s.crit_chance = val,
            "ah" => s.ability_haste = val,
            "leth" => s.lethality = val,
            "apen" => s.armor_pen_pct = val,
            "mpen_flat" => s.magic_pen_flat = val,
            "mpen_pct" => s.magic_pen_pct = val,
            "ms" => s.move_speed_flat = val,
            "mana" => s.mana = val,
            "ls" => s.lifesteal = val,
            "tenacity" => s.tenacity = val,
            "hsp" => s.heal_shield_power = val,
            _ => {}
        }
    }
    s
}
