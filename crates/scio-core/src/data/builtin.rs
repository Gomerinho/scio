use std::collections::BTreeMap;

use crate::data::semantics::ItemSemantics;
use crate::data::types::{
    AramBalanceModifiers, AugmentEntry, AugmentRarity, ChampionArchetype, ChampionBaseStats,
    ChampionProfile, DamageProfile, FunctionalTag, ItemEntry, ItemGold, ItemSheet, ItemTier,
    MapMask, NormalizedStats, PatchDatabase, ScalingCurve, known_champion_primary_role,
};

struct BuiltinItem {
    id: u32,
    name: &'static str,
    tier: ItemTier,
    gold: (u32, u32),
    maps: (bool, bool),
    from: &'static [u32],
    stats: &'static [(&'static str, f32)],
}

struct BuiltinChamp {
    id: u32,
    key: &'static str,
    name: &'static str,
    archetypes: &'static [ChampionArchetype],
    damage: (f32, f32, f32),
    scaling: (f32, f32, f32),
    aram: (f32, f32, f32, i16),
}

struct BuiltinAugment {
    id: u32,
    api_name: &'static str,
    name: &'static str,
    rarity: AugmentRarity,
    description: &'static str,
}

const fn it(
    meta: (u32, &'static str, ItemTier),
    gold: (u32, u32),
    maps: (bool, bool),
    from: &'static [u32],
    stats: &'static [(&'static str, f32)],
) -> BuiltinItem {
    BuiltinItem {
        id: meta.0,
        name: meta.1,
        tier: meta.2,
        gold,
        maps,
        from,
        stats,
    }
}

const fn ch(
    meta: (u32, &'static str, &'static str),
    archetypes: &'static [ChampionArchetype],
    damage: (f32, f32, f32),
    scaling: (f32, f32, f32),
    aram: (f32, f32, f32, i16),
) -> BuiltinChamp {
    BuiltinChamp {
        id: meta.0,
        key: meta.1,
        name: meta.2,
        archetypes,
        damage,
        scaling,
        aram,
    }
}

const fn aug(
    id: u32,
    api_name: &'static str,
    name: &'static str,
    rarity: AugmentRarity,
    description: &'static str,
) -> BuiltinAugment {
    BuiltinAugment {
        id,
        api_name,
        name,
        rarity,
        description,
    }
}

const BOTH: (bool, bool) = (true, true);
const SR: (bool, bool) = (true, false);
const HA: (bool, bool) = (false, true);

const ITEMS: &[BuiltinItem] = &[
    it(
        (1001, "Bottes", ItemTier::Boots),
        (300, 300),
        BOTH,
        &[],
        &[("ms", 25.0)],
    ),
    it(
        (2003, "Potion de soin", ItemTier::Consumable),
        (50, 50),
        BOTH,
        &[],
        &[],
    ),
    it(
        (2055, "Balise de contrôle", ItemTier::Consumable),
        (75, 75),
        SR,
        &[],
        &[],
    ),
    it(
        (1056, "Anneau de Doran", ItemTier::Starter),
        (400, 400),
        SR,
        &[],
        &[("ap", 18.0), ("hp", 90.0)],
    ),
    it(
        (1055, "Lame de Doran", ItemTier::Starter),
        (450, 450),
        SR,
        &[],
        &[("ad", 10.0), ("hp", 80.0), ("ls", 0.035)],
    ),
    it(
        (1054, "Bouclier de Doran", ItemTier::Starter),
        (450, 450),
        SR,
        &[],
        &[("hp", 110.0)],
    ),
    it(
        (2051, "Corne du gardien", ItemTier::Starter),
        (950, 950),
        HA,
        &[],
        &[("hp", 150.0)],
    ),
    it(
        (1026, "Baguette explosive", ItemTier::Basic),
        (850, 850),
        BOTH,
        &[],
        &[("ap", 45.0)],
    ),
    it(
        (1027, "Cristal de saphir", ItemTier::Basic),
        (300, 300),
        BOTH,
        &[],
        &[("mana", 300.0)],
    ),
    it(
        (1028, "Cristal de rubis", ItemTier::Basic),
        (400, 400),
        BOTH,
        &[],
        &[("hp", 150.0)],
    ),
    it(
        (1031, "Cotte de mailles", ItemTier::Basic),
        (800, 800),
        BOTH,
        &[],
        &[("armor", 40.0)],
    ),
    it(
        (1033, "Cape de néant", ItemTier::Basic),
        (400, 400),
        BOTH,
        &[],
        &[("mr", 20.0)],
    ),
    it(
        (1057, "Manteau de négatron", ItemTier::Basic),
        (850, 850),
        BOTH,
        &[1033],
        &[("mr", 45.0)],
    ),
    it(
        (1036, "Épée longue", ItemTier::Basic),
        (350, 350),
        BOTH,
        &[],
        &[("ad", 10.0)],
    ),
    it(
        (1037, "Pioche", ItemTier::Basic),
        (875, 875),
        BOTH,
        &[],
        &[("ad", 25.0)],
    ),
    it(
        (1038, "BF Glaive", ItemTier::Basic),
        (1300, 1300),
        BOTH,
        &[],
        &[("ad", 40.0)],
    ),
    it(
        (1018, "Cape d'agilité", ItemTier::Basic),
        (600, 600),
        BOTH,
        &[],
        &[("crit", 0.15)],
    ),
    it(
        (1052, "Tome d'amplification", ItemTier::Basic),
        (400, 400),
        BOTH,
        &[],
        &[("ap", 20.0)],
    ),
    it(
        (1058, "Baguette trop grosse", ItemTier::Basic),
        (1200, 1200),
        BOTH,
        &[],
        &[("ap", 65.0)],
    ),
    it(
        (2022, "Particule brillante", ItemTier::Basic),
        (250, 250),
        BOTH,
        &[],
        &[("ah", 5.0)],
    ),
    it(
        (3070, "Larme de la déesse", ItemTier::Basic),
        (400, 400),
        BOTH,
        &[],
        &[("mana", 240.0)],
    ),
    it(
        (3802, "Chapitre perdu", ItemTier::Epic),
        (250, 1200),
        BOTH,
        &[1052, 1027, 2022],
        &[("ap", 40.0), ("mana", 300.0), ("ah", 10.0)],
    ),
    it(
        (3145, "Alternateur Hextech", ItemTier::Epic),
        (300, 1100),
        BOTH,
        &[1052, 1052],
        &[("ap", 45.0)],
    ),
    it(
        (4632, "Barrière verdoyante", ItemTier::Epic),
        (400, 1600),
        BOTH,
        &[1052, 1052, 1033],
        &[("ap", 40.0), ("mr", 25.0)],
    ),
    it(
        (2420, "Protège-bras du savant", ItemTier::Epic),
        (500, 1600),
        BOTH,
        &[1052, 1052],
        &[("ap", 40.0), ("armor", 25.0)],
    ),
    it(
        (3155, "Hexterminateur", ItemTier::Epic),
        (200, 1300),
        BOTH,
        &[1036, 1033, 1036],
        &[("ad", 25.0), ("mr", 25.0)],
    ),
    it(
        (3133, "Marteau de Caulfield", ItemTier::Epic),
        (350, 1050),
        BOTH,
        &[1036, 1036],
        &[("ad", 20.0), ("ah", 10.0)],
    ),
    it(
        (3044, "Phage", ItemTier::Epic),
        (350, 1100),
        BOTH,
        &[1028, 1036],
        &[("ad", 15.0), ("hp", 200.0)],
    ),
    it(
        (3067, "Gemme exaltante", ItemTier::Epic),
        (150, 800),
        BOTH,
        &[1028, 2022],
        &[("hp", 200.0), ("ah", 10.0)],
    ),
    it(
        (3916, "Orbe de l'oubli", ItemTier::Epic),
        (400, 800),
        BOTH,
        &[1052],
        &[("ap", 25.0)],
    ),
    it(
        (3123, "Marque du bourreau", ItemTier::Epic),
        (450, 800),
        BOTH,
        &[1036],
        &[("ad", 15.0)],
    ),
    it(
        (3076, "Armure roncière", ItemTier::Epic),
        (200, 800),
        BOTH,
        &[],
        &[("armor", 30.0)],
    ),
    it(
        (3140, "Ceinture de mercure", ItemTier::Epic),
        (900, 1300),
        BOTH,
        &[1033],
        &[("mr", 30.0)],
    ),
    it(
        (3020, "Chaussures de sorcier", ItemTier::Boots),
        (800, 1100),
        BOTH,
        &[1001],
        &[("mpen_flat", 12.0), ("ms", 45.0)],
    ),
    it(
        (3111, "Sandales de Mercure", ItemTier::Boots),
        (950, 1250),
        BOTH,
        &[1001],
        &[("mr", 20.0), ("tenacity", 0.30), ("ms", 45.0)],
    ),
    it(
        (3047, "Coques en acier", ItemTier::Boots),
        (900, 1200),
        BOTH,
        &[1001],
        &[("armor", 25.0), ("ms", 45.0)],
    ),
    it(
        (3006, "Jambières du berzerker", ItemTier::Boots),
        (800, 1100),
        BOTH,
        &[1001],
        &[("as", 0.25), ("ms", 45.0)],
    ),
    it(
        (3158, "Bottes de lucidité", ItemTier::Boots),
        (600, 900),
        BOTH,
        &[1001],
        &[("ah", 10.0), ("ms", 45.0)],
    ),
    it(
        (3009, "Bottes de célérité", ItemTier::Boots),
        (700, 1000),
        BOTH,
        &[1001],
        &[("ms", 55.0)],
    ),
    it(
        (3118, "Malignité", ItemTier::Legendary),
        (650, 2700),
        BOTH,
        &[3802, 1026],
        &[("ap", 85.0), ("mana", 600.0), ("ah", 15.0)],
    ),
    it(
        (6655, "Compagnon de Luden", ItemTier::Legendary),
        (150, 2850),
        BOTH,
        &[3802, 3145, 1052],
        &[("ap", 100.0), ("mana", 600.0), ("ah", 10.0)],
    ),
    it(
        (4645, "Flamme-ombre", ItemTier::Legendary),
        (900, 3200),
        BOTH,
        &[1058, 3145],
        &[("ap", 110.0), ("mpen_flat", 15.0)],
    ),
    it(
        (4628, "Concentration lointaine", ItemTier::Legendary),
        (550, 2700),
        BOTH,
        &[3145, 1026],
        &[("ap", 90.0), ("ah", 25.0)],
    ),
    it(
        (3157, "Sablier de Zhonya", ItemTier::Legendary),
        (450, 3250),
        BOTH,
        &[2420, 1058],
        &[("ap", 105.0), ("armor", 50.0)],
    ),
    it(
        (3102, "Voile de la banshee", ItemTier::Legendary),
        (200, 3000),
        BOTH,
        &[4632, 1058],
        &[("ap", 105.0), ("mr", 40.0)],
    ),
    it(
        (6653, "Tourment de Liandry", ItemTier::Legendary),
        (950, 3000),
        BOTH,
        &[1026, 1028],
        &[("ap", 70.0), ("hp", 300.0)],
    ),
    it(
        (3135, "Bâton du vide", ItemTier::Legendary),
        (1300, 3000),
        BOTH,
        &[1026],
        &[("ap", 95.0), ("mpen_pct", 0.40)],
    ),
    it(
        (3165, "Morellonomicon", ItemTier::Legendary),
        (800, 2850),
        BOTH,
        &[3916, 1026, 1028],
        &[("ap", 75.0), ("hp", 350.0), ("ah", 15.0)],
    ),
    it(
        (3089, "Coiffe de Rabadon", ItemTier::Legendary),
        (1200, 3600),
        BOTH,
        &[1058, 1058],
        &[("ap", 130.0)],
    ),
    it(
        (3115, "Dent de Nashor", ItemTier::Legendary),
        (700, 2900),
        BOTH,
        &[1026],
        &[("ap", 80.0), ("as", 0.50), ("ah", 15.0)],
    ),
    it(
        (3087, "Poignard de Statikk", ItemTier::Legendary),
        (600, 2700),
        BOTH,
        &[1037],
        &[("ad", 50.0), ("as", 0.35)],
    ),
    it(
        (3031, "Lame d'infini", ItemTier::Legendary),
        (625, 3400),
        BOTH,
        &[1038, 1037, 1018],
        &[("ad", 70.0), ("crit", 0.25)],
    ),
    it(
        (3032, "Flèches sauvages de Yun Tal", ItemTier::Legendary),
        (800, 3000),
        BOTH,
        &[1038, 1036],
        &[("ad", 55.0), ("as", 0.35), ("crit", 0.25)],
    ),
    it(
        (3085, "Ouragan de Runaan", ItemTier::Legendary),
        (850, 2650),
        BOTH,
        &[1018],
        &[("as", 0.40), ("crit", 0.25)],
    ),
    it(
        (3046, "Danseur fantôme", ItemTier::Legendary),
        (850, 2650),
        BOTH,
        &[1018],
        &[("as", 0.60), ("crit", 0.25)],
    ),
    it(
        (6672, "Tueur de krakens", ItemTier::Legendary),
        (700, 3100),
        BOTH,
        &[1037],
        &[("ad", 45.0), ("as", 0.40)],
    ),
    it(
        (3036, "Salutations de Dominik", ItemTier::Legendary),
        (700, 3100),
        BOTH,
        &[1018, 1036],
        &[("ad", 35.0), ("crit", 0.25), ("apen", 0.35)],
    ),
    it(
        (3033, "Rappel mortel", ItemTier::Legendary),
        (600, 3300),
        BOTH,
        &[3123, 1018],
        &[("ad", 35.0), ("crit", 0.25), ("apen", 0.30)],
    ),
    it(
        (3072, "Soif-de-sang", ItemTier::Legendary),
        (625, 3400),
        BOTH,
        &[1038, 1037],
        &[("ad", 80.0), ("ls", 0.15)],
    ),
    it(
        (3026, "Ange gardien", ItemTier::Legendary),
        (1100, 3200),
        BOTH,
        &[1038, 1031],
        &[("ad", 55.0), ("armor", 45.0)],
    ),
    it(
        (3071, "Couperet noir", ItemTier::Legendary),
        (225, 3000),
        BOTH,
        &[3044, 1037, 3067],
        &[("ad", 40.0), ("hp", 400.0), ("ah", 20.0)],
    ),
    it(
        (6610, "Ciel éventré", ItemTier::Legendary),
        (750, 3100),
        BOTH,
        &[3133, 1028],
        &[("ad", 40.0), ("hp", 400.0), ("ah", 10.0)],
    ),
    it(
        (3156, "Gueule de Malmortius", ItemTier::Legendary),
        (750, 3100),
        BOTH,
        &[3155, 3133],
        &[("ad", 60.0), ("mr", 40.0), ("ah", 15.0)],
    ),
    it(
        (3053, "Gage de Sterak", ItemTier::Legendary),
        (800, 3200),
        BOTH,
        &[1037, 1028],
        &[("ad", 45.0), ("hp", 400.0), ("tenacity", 0.20)],
    ),
    it(
        (6673, "Arc-bouclier immortel", ItemTier::Legendary),
        (700, 3000),
        BOTH,
        &[1037, 1018],
        &[("ad", 55.0), ("crit", 0.25)],
    ),
    it(
        (6692, "Éclipse", ItemTier::Legendary),
        (800, 2900),
        BOTH,
        &[3133, 1037],
        &[("ad", 60.0), ("ah", 15.0)],
    ),
    it(
        (6697, "Hubris", ItemTier::Legendary),
        (800, 3000),
        BOTH,
        &[3133],
        &[("ad", 60.0), ("leth", 18.0), ("ah", 15.0)],
    ),
    it(
        (3084, "Cœuracier", ItemTier::Legendary),
        (700, 3000),
        BOTH,
        &[1028],
        &[("hp", 900.0)],
    ),
    it(
        (3083, "Armure de Warmog", ItemTier::Legendary),
        (700, 3100),
        BOTH,
        &[1028],
        &[("hp", 1000.0)],
    ),
    it(
        (3068, "Égide solaire", ItemTier::Legendary),
        (700, 2700),
        BOTH,
        &[1028, 1031],
        &[("hp", 350.0), ("armor", 50.0)],
    ),
    it(
        (3075, "Cotte épineuse", ItemTier::Legendary),
        (700, 2450),
        BOTH,
        &[3076, 1031],
        &[("hp", 150.0), ("armor", 75.0)],
    ),
    it(
        (3065, "Visage spirituel", ItemTier::Legendary),
        (700, 2700),
        BOTH,
        &[3067, 1057],
        &[("hp", 400.0), ("mr", 50.0), ("ah", 10.0)],
    ),
    it(
        (3190, "Médaillon de l'Iron Solari", ItemTier::Legendary),
        (600, 2200),
        BOTH,
        &[3067, 1033],
        &[("hp", 200.0), ("armor", 25.0), ("mr", 25.0), ("ah", 10.0)],
    ),
    it(
        (3504, "Encensoir ardent", ItemTier::Legendary),
        (600, 2200),
        BOTH,
        &[1052],
        &[("ap", 45.0), ("hsp", 0.10)],
    ),
    it(
        (6617, "Régénérateur de pierre de lune", ItemTier::Legendary),
        (700, 2200),
        BOTH,
        &[3067],
        &[("ap", 25.0), ("hp", 200.0), ("hsp", 0.12)],
    ),
];

const CHAMPS: &[BuiltinChamp] = &[
    ch(
        (103, "Ahri", "Ahri"),
        &[ChampionArchetype::Mage, ChampionArchetype::Assassin],
        (0.15, 0.82, 0.03),
        (0.55, 0.72, 0.68),
        (0.97, 1.00, 1.00, 0),
    ),
    ch(
        (134, "Syndra", "Syndra"),
        &[ChampionArchetype::Mage],
        (0.10, 0.88, 0.02),
        (0.55, 0.78, 0.76),
        (1.00, 1.00, 1.00, 15),
    ),
    ch(
        (61, "Orianna", "Orianna"),
        &[ChampionArchetype::Mage],
        (0.12, 0.86, 0.02),
        (0.52, 0.76, 0.84),
        (0.95, 1.05, 0.90, 0),
    ),
    ch(
        (105, "Fizz", "Fizz"),
        &[ChampionArchetype::Assassin, ChampionArchetype::Mage],
        (0.18, 0.80, 0.02),
        (0.58, 0.82, 0.65),
        (1.05, 0.95, 1.00, 0),
    ),
    ch(
        (517, "Sylas", "Sylas"),
        &[ChampionArchetype::Mage, ChampionArchetype::Assassin],
        (0.14, 0.84, 0.02),
        (0.56, 0.82, 0.74),
        (1.00, 0.95, 1.05, 0),
    ),
    ch(
        (112, "Viktor", "Viktor"),
        &[ChampionArchetype::Mage],
        (0.08, 0.90, 0.02),
        (0.42, 0.76, 0.92),
        (0.95, 1.05, 1.00, 0),
    ),
    ch(
        (157, "Yasuo", "Yasuo"),
        &[ChampionArchetype::Fighter, ChampionArchetype::Assassin],
        (0.86, 0.12, 0.02),
        (0.60, 0.78, 0.82),
        (1.00, 1.00, 1.00, 0),
    ),
    ch(
        (777, "Yone", "Yone"),
        &[ChampionArchetype::Assassin, ChampionArchetype::Fighter],
        (0.72, 0.25, 0.03),
        (0.50, 0.80, 0.88),
        (1.05, 0.95, 1.00, 0),
    ),
    ch(
        (238, "Zed", "Zed"),
        &[ChampionArchetype::Assassin],
        (0.92, 0.06, 0.02),
        (0.72, 0.85, 0.55),
        (1.05, 0.95, 1.00, 0),
    ),
    ch(
        (99, "Lux", "Lux"),
        &[ChampionArchetype::Mage, ChampionArchetype::Support],
        (0.08, 0.90, 0.02),
        (0.58, 0.74, 0.74),
        (0.90, 1.05, 0.85, -10),
    ),
    ch(
        (222, "Jinx", "Jinx"),
        &[ChampionArchetype::Marksman],
        (0.90, 0.08, 0.02),
        (0.30, 0.70, 0.96),
        (0.95, 1.05, 1.00, 0),
    ),
    ch(
        (145, "Kaisa", "Kai'Sa"),
        &[ChampionArchetype::Marksman],
        (0.68, 0.30, 0.02),
        (0.42, 0.76, 0.90),
        (1.00, 1.00, 1.00, 0),
    ),
    ch(
        (58, "Renekton", "Renekton"),
        &[ChampionArchetype::Fighter, ChampionArchetype::Tank],
        (0.86, 0.08, 0.06),
        (0.92, 0.68, 0.40),
        (1.05, 0.95, 1.00, 0),
    ),
    ch(
        (266, "Aatrox", "Aatrox"),
        &[ChampionArchetype::Fighter],
        (0.90, 0.04, 0.06),
        (0.60, 0.82, 0.62),
        (1.05, 0.95, 1.00, 0),
    ),
    ch(
        (254, "Vi", "Vi"),
        &[ChampionArchetype::Fighter],
        (0.90, 0.06, 0.04),
        (0.62, 0.76, 0.58),
        (1.05, 0.95, 1.00, 0),
    ),
    ch(
        (234, "Viego", "Viego"),
        &[ChampionArchetype::Fighter, ChampionArchetype::Assassin],
        (0.88, 0.08, 0.04),
        (0.55, 0.78, 0.82),
        (1.05, 0.95, 1.00, 0),
    ),
    ch(
        (412, "Thresh", "Thresh"),
        &[ChampionArchetype::Support, ChampionArchetype::Tank],
        (0.35, 0.63, 0.02),
        (0.64, 0.72, 0.64),
        (1.00, 1.00, 1.00, 0),
    ),
    ch(
        (111, "Nautilus", "Nautilus"),
        &[ChampionArchetype::Tank, ChampionArchetype::Support],
        (0.30, 0.68, 0.02),
        (0.65, 0.68, 0.55),
        (0.95, 1.08, 1.00, 0),
    ),
    ch(
        (516, "Ornn", "Ornn"),
        &[ChampionArchetype::Tank],
        (0.42, 0.56, 0.02),
        (0.55, 0.78, 0.90),
        (0.90, 1.05, 1.00, 0),
    ),
    ch(
        (16, "Soraka", "Soraka"),
        &[ChampionArchetype::Support, ChampionArchetype::Mage],
        (0.15, 0.83, 0.02),
        (0.55, 0.72, 0.78),
        (1.00, 1.00, 0.90, 0),
    ),
    ch(
        (36, "DrMundo", "Dr. Mundo"),
        &[ChampionArchetype::Tank, ChampionArchetype::Fighter],
        (0.65, 0.32, 0.03),
        (0.45, 0.70, 0.85),
        (0.95, 1.05, 1.00, 0),
    ),
    ch(
        (117, "Lulu", "Lulu"),
        &[ChampionArchetype::Support, ChampionArchetype::Mage],
        (0.20, 0.78, 0.02),
        (0.52, 0.76, 0.82),
        (1.00, 1.00, 1.05, 0),
    ),
    ch(
        (223, "TahmKench", "Tahm Kench"),
        &[ChampionArchetype::Tank, ChampionArchetype::Support],
        (0.35, 0.62, 0.03),
        (0.60, 0.70, 0.68),
        (1.00, 1.00, 1.00, 0),
    ),
    ch(
        (90, "Malzahar", "Malzahar"),
        &[ChampionArchetype::Mage],
        (0.10, 0.88, 0.02),
        (0.48, 0.74, 0.78),
        (0.92, 1.08, 1.00, 0),
    ),
];

const AUGMENTS: &[BuiltinAugment] = &[
    aug(
        1001,
        "tap_dancer",
        "Danseur de claquettes",
        AugmentRarity::Prismatic,
        "Vos attaques octroient vitesse de déplacement et vitesse d'attaque cumulables.",
    ),
    aug(
        1002,
        "scoped_weapons",
        "Armes à lunette",
        AugmentRarity::Gold,
        "+75 portée d'attaque à distance et tempo carry.",
    ),
    aug(
        1003,
        "dual_wield",
        "Ambidextrie",
        AugmentRarity::Prismatic,
        "Double attaque à l'impact avec vitesse d'attaque accrue.",
    ),
    aug(
        1004,
        "celestial_body",
        "Corps céleste",
        AugmentRarity::Gold,
        "+1 000 PV max, mais -10 % dégâts infligés.",
    ),
    aug(
        1005,
        "symphony_of_war",
        "Symphonie de la guerre",
        AugmentRarity::Prismatic,
        "Tempo mortel et Conquérant actifs simultanément sur vos attaques.",
    ),
    aug(
        1006,
        "vulnerability",
        "Vulnérabilité",
        AugmentRarity::Gold,
        "Vos objets et dégâts sur la durée peuvent infliger des coups critiques.",
    ),
    aug(
        1007,
        "deft",
        "Agile",
        AugmentRarity::Silver,
        "+60 % vitesse d'attaque bonus.",
    ),
    aug(
        1008,
        "jeweled_gauntlet",
        "Gantelet précieux",
        AugmentRarity::Prismatic,
        "Vos compétences peuvent infliger des coups critiques avec la puissance.",
    ),
    aug(
        1009,
        "lightning_strikes",
        "Frappes éclair",
        AugmentRarity::Gold,
        "Vitesse d'attaque bonus convertie en dégâts magiques à l'impact.",
    ),
    aug(
        1010,
        "witchful_thinking",
        "Pensée magique",
        AugmentRarity::Silver,
        "+70 puissance.",
    ),
    aug(
        1011,
        "eureka",
        "Eurêka",
        AugmentRarity::Prismatic,
        "Convertit votre puissance en accélération de compétence.",
    ),
    aug(
        1012,
        "adapt",
        "Adaptation",
        AugmentRarity::Silver,
        "Convertit les dégâts d'attaque bonus en puissance.",
    ),
    aug(
        1013,
        "goliath",
        "Goliath",
        AugmentRarity::Prismatic,
        "+35 % PV max et taille augmentée, plus dégâts adaptatifs.",
    ),
    aug(
        1014,
        "typhoon",
        "Typhon",
        AugmentRarity::Silver,
        "Vos attaques lancent un projectile supplémentaire à l'impact.",
    ),
    aug(
        1015,
        "marksmage",
        "Tireur mage",
        AugmentRarity::Gold,
        "Vos attaques infligent des dégâts magiques bonus basés sur votre puissance.",
    ),
    aug(
        1016,
        "first_aid_kit",
        "Trousse de secours",
        AugmentRarity::Silver,
        "+25 % puissance des soins et boucliers sur un allié.",
    ),
    aug(
        1017,
        "infernal_conduit",
        "Conduit infernal",
        AugmentRarity::Prismatic,
        "Vos compétences appliquent une brûlure cumulable qui réduit vos délais.",
    ),
    aug(
        1018,
        "scopiest_weapons",
        "Armes à lunette ultime",
        AugmentRarity::Prismatic,
        "+150 portée d'attaque à distance pour dominer les teamfights.",
    ),
];

#[must_use]
pub fn builtin_fallback_db() -> PatchDatabase {
    let sem = ItemSemantics::embedded().unwrap_or_default();
    let items: BTreeMap<u32, ItemEntry> = ITEMS
        .iter()
        .map(|spec| (spec.id, build_item(spec, &sem)))
        .collect();
    let champions: BTreeMap<u32, ChampionProfile> = CHAMPS
        .iter()
        .map(|spec| (spec.id, build_champion(spec)))
        .collect();
    let augments: BTreeMap<u32, AugmentEntry> = AUGMENTS
        .iter()
        .map(|spec| {
            (
                spec.id,
                AugmentEntry {
                    id: spec.id,
                    api_name: String::from(spec.api_name),
                    name: String::from(spec.name),
                    rarity: spec.rarity,
                    description: String::from(spec.description),
                    tags: Vec::new(),
                    is_aram_mayhem: true,
                    icon: format!(
                        "assets/ux/cherry/augments/icons/{}_small.png",
                        spec.api_name.replace('_', "")
                    ),
                },
            )
        })
        .collect();

    PatchDatabase {
        patch: String::from("offline"),
        locale: String::from("fr_FR"),
        complete: false,
        items,
        champions,
        augments,
    }
}

fn build_item(spec: &BuiltinItem, sem: &ItemSemantics) -> ItemEntry {
    let stats = parse_stats(spec.stats);
    let mut tags = sem.tags_for(spec.id);
    if stats.armor_pen_pct >= 0.15 && !tags.contains(&FunctionalTag::AntiArmor) {
        tags.push(FunctionalTag::AntiArmor);
    }
    if stats.magic_pen_pct >= 0.15 && !tags.contains(&FunctionalTag::AntiMr) {
        tags.push(FunctionalTag::AntiMr);
    }
    let spike = sem.spike_score_for(spec.id).unwrap_or(match spec.tier {
        ItemTier::Legendary => 1.0,
        ItemTier::Boots => 0.70,
        ItemTier::Epic => 0.60,
        ItemTier::Starter => 0.50,
        ItemTier::Basic => 0.35,
        ItemTier::Consumable => 0.25,
    });
    ItemEntry {
        id: spec.id,
        name: String::from(spec.name),
        tier: spec.tier,
        gold: ItemGold {
            base: spec.gold.0,
            total: spec.gold.1,
            sell: spec.gold.1.saturating_mul(70) / 100,
            purchasable: true,
        },
        maps: MapMask {
            summoners_rift: spec.maps.0,
            howling_abyss: spec.maps.1,
        },
        from: spec.from.to_vec(),
        into: Vec::new(),
        stats,
        exclusivity: sem.exclusivity_for(spec.id),
        tags,
        passive_summary: sem
            .passive_override_for(spec.id)
            .map_or_else(String::new, str::to_owned),
        component_spike_score: spike,
        sheet: ItemSheet::default(),
    }
}

fn build_champion(spec: &BuiltinChamp) -> ChampionProfile {
    ChampionProfile {
        id: spec.id,
        key: String::from(spec.key),
        name: String::from(spec.name),
        archetypes: spec.archetypes.to_vec(),
        primary_role: known_champion_primary_role(spec.key),
        damage_profile: DamageProfile {
            physical: spec.damage.0,
            magic: spec.damage.1,
            true_dmg: spec.damage.2,
        },
        scaling: ScalingCurve {
            early: spec.scaling.0,
            mid: spec.scaling.1,
            late: spec.scaling.2,
        },
        aram_modifiers: AramBalanceModifiers {
            dmg_dealt: spec.aram.0,
            dmg_taken: spec.aram.1,
            shielding: spec.aram.2,
            ability_haste: spec.aram.3,
            ..AramBalanceModifiers::default()
        },
        base_stats: ChampionBaseStats::default(),
    }
}

fn parse_stats(entries: &[(&str, f32)]) -> NormalizedStats {
    let mut s = NormalizedStats::default();
    for &(key, val) in entries {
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
