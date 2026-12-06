use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

use crate::config::EloBracket;
use crate::data::semantics::ItemSemantics;
use crate::data::types::{
    AramBalanceModifiers, ChampionArchetype, ChampionBaseStats, ChampionProfile, DamageProfile,
    ExclusivityGroup, FunctionalTag, GameMap, ItemEntry, ItemGold, ItemSheet, ItemTier, MapMask,
    NormalizedStats, PatchDatabase, ScalingCurve,
};
use crate::engine::allies::{AllyCarry, AllyProfile};
use crate::engine::build_pages::{
    ActivePage, BuildPage, PageAlternative, active_page, build_pages, find_page,
};
use crate::engine::champ_select::ResolvedItemRef;
use crate::engine::components::{
    BackBasket, BackBasketContext, BasketItem, ComponentContext, ComponentOrderPlan, PurchaseKind,
    prioritize_components, solve_back_basket,
};
use crate::engine::evidence::weigh_candidates;
use crate::engine::gold::compute_team_gold;
use crate::engine::items::{
    ItemizationContext, ScoredItemRecommendation, SittingComponentKind,
    SittingComponentRecommendation, recommend_items,
};
use crate::engine::skills::{next_skill, upcoming_skills};
use crate::engine::swap::SellAdvice;
use crate::engine::tempo::compute_back_window;
use crate::engine::threat::{EnemyThreatProfile, compute_enemy_threat};
use crate::engine::{
    BuildSelection, MatchDecision, evaluate_match, evaluate_match_for_target, meta_query_for_match,
};
use crate::error::CoreError;
use crate::lcu::item_sets::{ItemSetBuildInput, build_scio_item_sets};
use crate::meta::types::{
    CorePath, ItemSlot, LaneRole, MetaBuildData, MetaSource, SkillKey, SlotItemStat,
};
use crate::state::{
    ChampSelectState, ChampionStatsSnapshot, GameMode, InGameState, ItemSnapshot,
    MayhemAugmentSnapshot, MayhemStateSnapshot, ObjectiveTimerSnapshot, PlayerSnapshot, SkillRanks,
};

struct ItemSpec {
    id: u32,
    name: &'static str,
    tier: ItemTier,
    gold: (u32, u32),
    maps: (bool, bool),
    from: &'static [u32],
    stats: &'static [(&'static str, f32)],
}

struct ChampSpec {
    id: u32,
    key: &'static str,
    archetypes: &'static [ChampionArchetype],
    damage: (f32, f32, f32),
    scaling: (f32, f32, f32),
}

const ITEM_FIXTURES: &[ItemSpec] = &[
    ItemSpec {
        id: 3078,
        name: "Force de la trinité",
        tier: ItemTier::Legendary,
        gold: (133, 3333),
        maps: (true, true),
        from: &[3057, 3044, 3051],
        stats: &[("ad", 36.0), ("ah", 15.0), ("hp", 333.0)],
    },
    ItemSpec {
        id: 3004,
        name: "Manamune",
        tier: ItemTier::Legendary,
        gold: (400, 2900),
        maps: (true, true),
        from: &[3070],
        stats: &[("ad", 35.0), ("ah", 25.0), ("mana", 500.0)],
    },
    ItemSpec {
        id: 3042,
        name: "Muramana",
        tier: ItemTier::Legendary,
        gold: (0, 2900),
        maps: (true, true),
        from: &[3004],
        stats: &[("ad", 35.0), ("ah", 25.0), ("mana", 860.0)],
    },
    ItemSpec {
        id: 1001,
        name: "Bottes",
        tier: ItemTier::Boots,
        gold: (300, 300),
        maps: (true, true),
        from: &[],
        stats: &[("ms", 25.0)],
    },
    ItemSpec {
        id: 3173,
        name: "Broyeurs enchaînés",
        tier: ItemTier::Boots,
        gold: (750, 2000),
        maps: (true, true),
        from: &[3111],
        stats: &[("mr", 30.0), ("tenacity", 0.30), ("ms", 50.0)],
    },
    ItemSpec {
        id: 2055,
        name: "Balise de contrôle",
        tier: ItemTier::Consumable,
        gold: (75, 75),
        maps: (true, false),
        from: &[],
        stats: &[],
    },
    ItemSpec {
        id: 3340,
        name: "Balise camouflée",
        tier: ItemTier::Consumable,
        gold: (0, 0),
        maps: (true, false),
        from: &[],
        stats: &[],
    },
    ItemSpec {
        id: 1026,
        name: "Baguette explosive",
        tier: ItemTier::Basic,
        gold: (850, 850),
        maps: (true, true),
        from: &[],
        stats: &[("ap", 45.0)],
    },
    ItemSpec {
        id: 1027,
        name: "Cristal de saphir",
        tier: ItemTier::Basic,
        gold: (300, 300),
        maps: (true, true),
        from: &[],
        stats: &[("mana", 300.0)],
    },
    ItemSpec {
        id: 1028,
        name: "Cristal de rubis",
        tier: ItemTier::Basic,
        gold: (400, 400),
        maps: (true, true),
        from: &[],
        stats: &[("hp", 150.0)],
    },
    ItemSpec {
        id: 1033,
        name: "Cape de néant",
        tier: ItemTier::Basic,
        gold: (400, 400),
        maps: (true, true),
        from: &[],
        stats: &[("mr", 20.0)],
    },
    ItemSpec {
        id: 1036,
        name: "Épée longue",
        tier: ItemTier::Basic,
        gold: (350, 350),
        maps: (true, true),
        from: &[],
        stats: &[("ad", 10.0)],
    },
    ItemSpec {
        id: 1037,
        name: "Pioche",
        tier: ItemTier::Basic,
        gold: (875, 875),
        maps: (true, true),
        from: &[],
        stats: &[("ad", 25.0)],
    },
    ItemSpec {
        id: 1038,
        name: "BF Glaive",
        tier: ItemTier::Basic,
        gold: (1300, 1300),
        maps: (true, true),
        from: &[],
        stats: &[("ad", 40.0)],
    },
    ItemSpec {
        id: 1018,
        name: "Cape d'agilité",
        tier: ItemTier::Basic,
        gold: (600, 600),
        maps: (true, true),
        from: &[],
        stats: &[("crit", 0.15)],
    },
    ItemSpec {
        id: 1052,
        name: "Tome d'amplification",
        tier: ItemTier::Basic,
        gold: (400, 400),
        maps: (true, true),
        from: &[],
        stats: &[("ap", 20.0)],
    },
    ItemSpec {
        id: 1056,
        name: "Anneau de Doran",
        tier: ItemTier::Starter,
        gold: (400, 400),
        maps: (true, true),
        from: &[],
        stats: &[("ap", 18.0), ("hp", 90.0)],
    },
    ItemSpec {
        id: 1058,
        name: "Baguette trop grosse",
        tier: ItemTier::Basic,
        gold: (1200, 1200),
        maps: (true, true),
        from: &[],
        stats: &[("ap", 65.0)],
    },
    ItemSpec {
        id: 2022,
        name: "Particule brillante",
        tier: ItemTier::Basic,
        gold: (250, 250),
        maps: (true, true),
        from: &[],
        stats: &[("ah", 5.0)],
    },
    ItemSpec {
        id: 2051,
        name: "Corne du gardien",
        tier: ItemTier::Starter,
        gold: (950, 950),
        maps: (false, true),
        from: &[],
        stats: &[("hp", 150.0)],
    },
    ItemSpec {
        id: 3070,
        name: "Larme de la déesse",
        tier: ItemTier::Basic,
        gold: (400, 400),
        maps: (true, true),
        from: &[],
        stats: &[("mana", 240.0)],
    },
    ItemSpec {
        id: 3802,
        name: "Chapitre perdu",
        tier: ItemTier::Epic,
        gold: (250, 1200),
        maps: (true, true),
        from: &[1052, 1027, 2022],
        stats: &[("ap", 40.0), ("mana", 300.0), ("ah", 10.0)],
    },
    ItemSpec {
        id: 3145,
        name: "Alternateur Hextech",
        tier: ItemTier::Epic,
        gold: (300, 1100),
        maps: (true, true),
        from: &[1052, 1052],
        stats: &[("ap", 45.0)],
    },
    ItemSpec {
        id: 2420,
        name: "Protège-bras du savant",
        tier: ItemTier::Epic,
        gold: (500, 1600),
        maps: (true, true),
        from: &[1052, 1052],
        stats: &[("ap", 40.0), ("armor", 25.0)],
    },
    ItemSpec {
        id: 3155,
        name: "Hexterminateur",
        tier: ItemTier::Epic,
        gold: (200, 1300),
        maps: (true, true),
        from: &[1036, 1033, 1036],
        stats: &[("ad", 25.0), ("mr", 25.0)],
    },
    ItemSpec {
        id: 3133,
        name: "Marteau de Caulfield",
        tier: ItemTier::Epic,
        gold: (350, 1050),
        maps: (true, true),
        from: &[1036, 1036],
        stats: &[("ad", 20.0), ("ah", 10.0)],
    },
    ItemSpec {
        id: 1042,
        name: "Dague",
        tier: ItemTier::Basic,
        gold: (250, 250),
        maps: (true, true),
        from: &[],
        stats: &[("as", 0.10)],
    },
    ItemSpec {
        id: 3057,
        name: "Brillance",
        tier: ItemTier::Epic,
        gold: (650, 900),
        maps: (true, true),
        from: &[2022],
        stats: &[("ah", 10.0)],
    },
    ItemSpec {
        id: 3051,
        name: "Hache d'Âtrinsèque",
        tier: ItemTier::Epic,
        gold: (250, 1200),
        maps: (true, true),
        from: &[1036, 1042, 1036],
        stats: &[("ad", 20.0), ("as", 0.20)],
    },
    ItemSpec {
        id: 3044,
        name: "Phage",
        tier: ItemTier::Epic,
        gold: (350, 1100),
        maps: (true, true),
        from: &[1028, 1036],
        stats: &[("ad", 15.0), ("hp", 200.0)],
    },
    ItemSpec {
        id: 3067,
        name: "Gemme exaltante",
        tier: ItemTier::Epic,
        gold: (150, 800),
        maps: (true, true),
        from: &[1028, 2022],
        stats: &[("hp", 200.0), ("ah", 10.0)],
    },
    ItemSpec {
        id: 3916,
        name: "Orbe de l'oubli",
        tier: ItemTier::Epic,
        gold: (400, 800),
        maps: (true, true),
        from: &[1052],
        stats: &[("ap", 25.0)],
    },
    ItemSpec {
        id: 3123,
        name: "Marque du bourreau",
        tier: ItemTier::Epic,
        gold: (450, 800),
        maps: (true, true),
        from: &[1036],
        stats: &[("ad", 15.0)],
    },
    ItemSpec {
        id: 3076,
        name: "Armure roncière",
        tier: ItemTier::Epic,
        gold: (200, 800),
        maps: (true, true),
        from: &[],
        stats: &[("armor", 30.0)],
    },
    ItemSpec {
        id: 3140,
        name: "Ceinture de mercure",
        tier: ItemTier::Epic,
        gold: (900, 1300),
        maps: (true, true),
        from: &[1033],
        stats: &[("mr", 30.0)],
    },
    ItemSpec {
        id: 3020,
        name: "Chaussures de sorcier",
        tier: ItemTier::Boots,
        gold: (800, 1100),
        maps: (true, true),
        from: &[1001],
        stats: &[("mpen_flat", 12.0), ("ms", 45.0)],
    },
    ItemSpec {
        id: 3111,
        name: "Sandales de Mercure",
        tier: ItemTier::Boots,
        gold: (950, 1250),
        maps: (true, true),
        from: &[1001],
        stats: &[("mr", 20.0), ("tenacity", 0.30), ("ms", 45.0)],
    },
    ItemSpec {
        id: 3047,
        name: "Coques en acier",
        tier: ItemTier::Boots,
        gold: (900, 1200),
        maps: (true, true),
        from: &[1001],
        stats: &[("armor", 25.0), ("ms", 45.0)],
    },
    ItemSpec {
        id: 3006,
        name: "Jambières du berzerker",
        tier: ItemTier::Boots,
        gold: (800, 1100),
        maps: (true, true),
        from: &[1001],
        stats: &[("as", 0.25), ("ms", 45.0)],
    },
    ItemSpec {
        id: 3158,
        name: "Bottes de lucidité",
        tier: ItemTier::Boots,
        gold: (600, 900),
        maps: (true, true),
        from: &[1001],
        stats: &[("ah", 10.0), ("ms", 45.0)],
    },
    ItemSpec {
        id: 3118,
        name: "Malignité",
        tier: ItemTier::Legendary,
        gold: (650, 2700),
        maps: (true, true),
        from: &[3802],
        stats: &[("ap", 85.0), ("mana", 600.0), ("ah", 15.0)],
    },
    ItemSpec {
        id: 6655,
        name: "Compagnon de Luden",
        tier: ItemTier::Legendary,
        gold: (150, 2850),
        maps: (true, true),
        from: &[3802, 3145, 1052],
        stats: &[("ap", 100.0), ("mana", 600.0), ("ah", 10.0)],
    },
    ItemSpec {
        id: 4645,
        name: "Flamme-ombre",
        tier: ItemTier::Legendary,
        gold: (900, 3200),
        maps: (true, true),
        from: &[1058],
        stats: &[("ap", 110.0), ("mpen_flat", 15.0)],
    },
    ItemSpec {
        id: 3157,
        name: "Sablier de Zhonya",
        tier: ItemTier::Legendary,
        gold: (450, 3250),
        maps: (true, true),
        from: &[2420, 1058],
        stats: &[("ap", 105.0), ("armor", 50.0)],
    },
    ItemSpec {
        id: 3102,
        name: "Voile de la banshee",
        tier: ItemTier::Legendary,
        gold: (500, 3000),
        maps: (true, true),
        from: &[1058],
        stats: &[("ap", 105.0), ("mr", 40.0)],
    },
    ItemSpec {
        id: 6653,
        name: "Tourment de Liandry",
        tier: ItemTier::Legendary,
        gold: (800, 3000),
        maps: (true, true),
        from: &[1026, 1028],
        stats: &[("ap", 70.0), ("hp", 300.0)],
    },
    ItemSpec {
        id: 3135,
        name: "Bâton du vide",
        tier: ItemTier::Legendary,
        gold: (700, 3000),
        maps: (true, true),
        from: &[1026],
        stats: &[("ap", 95.0), ("mpen_pct", 0.40)],
    },
    ItemSpec {
        id: 3165,
        name: "Morellonomicon",
        tier: ItemTier::Legendary,
        gold: (650, 2850),
        maps: (true, true),
        from: &[3916, 1026],
        stats: &[("ap", 75.0), ("hp", 350.0), ("ah", 15.0)],
    },
    ItemSpec {
        id: 3089,
        name: "Coiffe de Rabadon",
        tier: ItemTier::Legendary,
        gold: (1200, 3600),
        maps: (true, true),
        from: &[1058, 1058],
        stats: &[("ap", 130.0)],
    },
    ItemSpec {
        id: 3115,
        name: "Dent de Nashor",
        tier: ItemTier::Legendary,
        gold: (700, 2900),
        maps: (true, true),
        from: &[1026],
        stats: &[("ap", 80.0), ("as", 0.50), ("ah", 15.0)],
    },
    ItemSpec {
        id: 3087,
        name: "Poignard de Statikk",
        tier: ItemTier::Legendary,
        gold: (600, 2700),
        maps: (true, true),
        from: &[1037],
        stats: &[("ad", 50.0), ("as", 0.35)],
    },
    ItemSpec {
        id: 3031,
        name: "Lame d'infini",
        tier: ItemTier::Legendary,
        gold: (625, 3400),
        maps: (true, true),
        from: &[1038, 1037, 1018],
        stats: &[("ad", 70.0), ("crit", 0.25)],
    },
    ItemSpec {
        id: 3032,
        name: "Flèches sauvages de Yun Tal",
        tier: ItemTier::Legendary,
        gold: (800, 3000),
        maps: (true, true),
        from: &[1038],
        stats: &[("ad", 55.0), ("as", 0.35), ("crit", 0.25)],
    },
    ItemSpec {
        id: 6672,
        name: "Tueur de krakens",
        tier: ItemTier::Legendary,
        gold: (700, 3100),
        maps: (true, true),
        from: &[1037],
        stats: &[("ad", 45.0), ("as", 0.40)],
    },
    ItemSpec {
        id: 6676,
        name: "Percepteur",
        tier: ItemTier::Legendary,
        gold: (625, 3000),
        maps: (true, true),
        from: &[1037, 1018],
        stats: &[("ad", 50.0), ("crit", 0.25), ("leth", 10.0)],
    },
    ItemSpec {
        id: 3036,
        name: "Salutations de Dominik",
        tier: ItemTier::Legendary,
        gold: (700, 3100),
        maps: (true, true),
        from: &[1018],
        stats: &[("ad", 35.0), ("crit", 0.25), ("apen", 0.35)],
    },
    ItemSpec {
        id: 3033,
        name: "Rappel mortel",
        tier: ItemTier::Legendary,
        gold: (600, 3300),
        maps: (true, true),
        from: &[3123, 1018],
        stats: &[("ad", 35.0), ("crit", 0.25), ("apen", 0.30)],
    },
    ItemSpec {
        id: 3071,
        name: "Couperet noir",
        tier: ItemTier::Legendary,
        gold: (225, 3000),
        maps: (true, true),
        from: &[3044, 1037, 3067],
        stats: &[("ad", 40.0), ("hp", 400.0), ("ah", 20.0)],
    },
    ItemSpec {
        id: 3156,
        name: "Gueule de Malmortius",
        tier: ItemTier::Legendary,
        gold: (750, 3100),
        maps: (true, true),
        from: &[3155, 3133],
        stats: &[("ad", 60.0), ("mr", 40.0), ("ah", 15.0)],
    },
    ItemSpec {
        id: 3053,
        name: "Gage de Sterak",
        tier: ItemTier::Legendary,
        gold: (800, 3200),
        maps: (true, true),
        from: &[1037, 1028],
        stats: &[("ad", 45.0), ("hp", 400.0), ("tenacity", 0.20)],
    },
    ItemSpec {
        id: 6673,
        name: "Arc-bouclier immortel",
        tier: ItemTier::Legendary,
        gold: (700, 3000),
        maps: (true, true),
        from: &[1037, 1018],
        stats: &[("ad", 55.0), ("crit", 0.25)],
    },
    ItemSpec {
        id: 6692,
        name: "Éclipse",
        tier: ItemTier::Legendary,
        gold: (800, 2900),
        maps: (true, true),
        from: &[3133, 1037],
        stats: &[("ad", 60.0), ("ah", 15.0)],
    },
    ItemSpec {
        id: 6697,
        name: "Hubris",
        tier: ItemTier::Legendary,
        gold: (800, 3000),
        maps: (true, true),
        from: &[3133],
        stats: &[("ad", 60.0), ("leth", 18.0), ("ah", 15.0)],
    },
    ItemSpec {
        id: 3084,
        name: "Cœuracier",
        tier: ItemTier::Legendary,
        gold: (700, 3000),
        maps: (true, true),
        from: &[1028],
        stats: &[("hp", 900.0)],
    },
    ItemSpec {
        id: 3083,
        name: "Armure de Warmog",
        tier: ItemTier::Legendary,
        gold: (700, 3100),
        maps: (true, true),
        from: &[1028],
        stats: &[("hp", 1000.0)],
    },
    ItemSpec {
        id: 3068,
        name: "Égide solaire",
        tier: ItemTier::Legendary,
        gold: (700, 2700),
        maps: (true, true),
        from: &[1028],
        stats: &[("hp", 350.0), ("armor", 50.0)],
    },
    ItemSpec {
        id: 3075,
        name: "Cotte épineuse",
        tier: ItemTier::Legendary,
        gold: (700, 2450),
        maps: (true, true),
        from: &[3076],
        stats: &[("hp", 150.0), ("armor", 75.0)],
    },
    ItemSpec {
        id: 3065,
        name: "Visage spirituel",
        tier: ItemTier::Legendary,
        gold: (700, 2700),
        maps: (true, true),
        from: &[3067],
        stats: &[("hp", 400.0), ("mr", 50.0), ("ah", 10.0)],
    },
    ItemSpec {
        id: 6617,
        name: "Régénérateur de pierre de lune",
        tier: ItemTier::Legendary,
        gold: (700, 2200),
        maps: (true, true),
        from: &[3067],
        stats: &[("ap", 25.0), ("hp", 200.0), ("hsp", 0.12)],
    },
    ItemSpec {
        id: 3153,
        name: "Lame du roi déchu",
        tier: ItemTier::Legendary,
        gold: (700, 3200),
        maps: (true, true),
        from: &[1037],
        stats: &[("ad", 40.0), ("as", 0.25), ("ls", 0.10)],
    },
    ItemSpec {
        id: 3124,
        name: "Lame enragée de Guinsoo",
        tier: ItemTier::Legendary,
        gold: (700, 3000),
        maps: (true, true),
        from: &[1037],
        stats: &[("ad", 30.0), ("ap", 30.0), ("as", 0.25)],
    },
    ItemSpec {
        id: 3091,
        name: "Au bout du rouleau",
        tier: ItemTier::Legendary,
        gold: (700, 2800),
        maps: (true, true),
        from: &[1043, 1057],
        stats: &[("as", 0.50), ("mr", 45.0), ("tenacity", 0.20)],
    },
    ItemSpec {
        id: 3139,
        name: "Cimeterre mercuriel",
        tier: ItemTier::Legendary,
        gold: (700, 3200),
        maps: (true, true),
        from: &[3140, 1037],
        stats: &[("ad", 40.0), ("mr", 40.0), ("ls", 0.10)],
    },
    ItemSpec {
        id: 1043,
        name: "Arc courbe",
        tier: ItemTier::Epic,
        gold: (700, 700),
        maps: (true, true),
        from: &[],
        stats: &[("as", 0.15)],
    },
    ItemSpec {
        id: 3302,
        name: "Terminus",
        tier: ItemTier::Legendary,
        gold: (700, 3000),
        maps: (true, true),
        from: &[1037],
        stats: &[("ad", 30.0), ("as", 0.35)],
    },
    ItemSpec {
        id: 2510,
        name: "Crépuscule et Aube",
        tier: ItemTier::Legendary,
        gold: (300, 3100),
        maps: (true, true),
        from: &[1026, 3067],
        stats: &[("ap", 60.0), ("hp", 300.0), ("as", 0.20), ("ah", 10.0)],
    },
    ItemSpec {
        id: 3143,
        name: "Présage de Randuin",
        tier: ItemTier::Legendary,
        gold: (800, 2700),
        maps: (true, true),
        from: &[1011],
        stats: &[("hp", 350.0), ("armor", 75.0)],
    },
    ItemSpec {
        id: 6665,
        name: "Jak'Sho, le Protéiforme",
        tier: ItemTier::Legendary,
        gold: (650, 3200),
        maps: (true, true),
        from: &[1011, 1031, 1057],
        stats: &[("hp", 350.0), ("armor", 45.0), ("mr", 45.0)],
    },
    ItemSpec {
        id: 2504,
        name: "Rookern kaénique",
        tier: ItemTier::Legendary,
        gold: (700, 2900),
        maps: (true, true),
        from: &[1028],
        stats: &[("hp", 400.0), ("mr", 80.0)],
    },
    ItemSpec {
        id: 3046,
        name: "Danseur fantôme",
        tier: ItemTier::Legendary,
        gold: (700, 2650),
        maps: (true, true),
        from: &[1018],
        stats: &[("as", 0.60), ("crit", 0.25)],
    },
    ItemSpec {
        id: 6333,
        name: "Danse de la mort",
        tier: ItemTier::Legendary,
        gold: (700, 3300),
        maps: (true, true),
        from: &[3133, 1037],
        stats: &[("ad", 60.0), ("armor", 50.0), ("ah", 15.0)],
    },
    ItemSpec {
        id: 3026,
        name: "Ange gardien",
        tier: ItemTier::Legendary,
        gold: (700, 3200),
        maps: (true, true),
        from: &[1038],
        stats: &[("ad", 55.0), ("armor", 45.0)],
    },
    ItemSpec {
        id: 6694,
        name: "Rancune de Serylda",
        tier: ItemTier::Legendary,
        gold: (700, 3000),
        maps: (true, true),
        from: &[3133],
        stats: &[("ad", 45.0), ("ah", 15.0), ("apen", 0.35)],
    },
    ItemSpec {
        id: 3814,
        name: "Manteau de la nuit",
        tier: ItemTier::Legendary,
        gold: (700, 3000),
        maps: (true, true),
        from: &[1037, 1028],
        stats: &[("ad", 50.0), ("leth", 15.0), ("hp", 250.0)],
    },
    ItemSpec {
        id: 3072,
        name: "Soif-de-sang",
        tier: ItemTier::Legendary,
        gold: (700, 3400),
        maps: (true, true),
        from: &[1038, 1037],
        stats: &[("ad", 80.0), ("ls", 0.15)],
    },
    ItemSpec {
        id: 6609,
        name: "Épée dentelée chimico-punk",
        tier: ItemTier::Legendary,
        gold: (700, 3100),
        maps: (true, true),
        from: &[3123, 3067],
        stats: &[("ad", 45.0), ("hp", 450.0), ("ah", 15.0)],
    },
    ItemSpec {
        id: 1011,
        name: "Ceinture du géant",
        tier: ItemTier::Epic,
        gold: (500, 900),
        maps: (true, true),
        from: &[1028],
        stats: &[("hp", 350.0)],
    },
    ItemSpec {
        id: 1031,
        name: "Cotte de mailles",
        tier: ItemTier::Epic,
        gold: (500, 800),
        maps: (true, true),
        from: &[],
        stats: &[("armor", 40.0)],
    },
    ItemSpec {
        id: 1057,
        name: "Manteau de négatron",
        tier: ItemTier::Epic,
        gold: (450, 850),
        maps: (true, true),
        from: &[1033],
        stats: &[("mr", 45.0)],
    },
];

const CHAMP_FIXTURES: &[ChampSpec] = &[
    ChampSpec {
        id: 103,
        key: "Ahri",
        archetypes: &[ChampionArchetype::Mage, ChampionArchetype::Assassin],
        damage: (0.15, 0.82, 0.03),
        scaling: (0.55, 0.72, 0.68),
    },
    ChampSpec {
        id: 134,
        key: "Syndra",
        archetypes: &[ChampionArchetype::Mage],
        damage: (0.10, 0.88, 0.02),
        scaling: (0.55, 0.78, 0.76),
    },
    ChampSpec {
        id: 145,
        key: "Kai'Sa",
        archetypes: &[ChampionArchetype::Marksman],
        damage: (0.68, 0.30, 0.02),
        scaling: (0.40, 0.75, 0.90),
    },
    ChampSpec {
        id: 58,
        key: "Renekton",
        archetypes: &[ChampionArchetype::Fighter, ChampionArchetype::Tank],
        damage: (0.86, 0.08, 0.06),
        scaling: (0.92, 0.68, 0.40),
    },
    ChampSpec {
        id: 10,
        key: "Kayle",
        archetypes: &[ChampionArchetype::Fighter, ChampionArchetype::Support],
        damage: (0.45, 0.50, 0.05),
        scaling: (0.25, 0.65, 0.98),
    },
    ChampSpec {
        id: 222,
        key: "Jinx",
        archetypes: &[ChampionArchetype::Marksman],
        damage: (0.90, 0.08, 0.02),
        scaling: (0.25, 0.65, 0.98),
    },
    ChampSpec {
        id: 238,
        key: "Zed",
        archetypes: &[ChampionArchetype::Assassin],
        damage: (0.92, 0.06, 0.02),
        scaling: (0.72, 0.85, 0.55),
    },
    ChampSpec {
        id: 36,
        key: "Dr. Mundo",
        archetypes: &[ChampionArchetype::Tank, ChampionArchetype::Fighter],
        damage: (0.65, 0.32, 0.03),
        scaling: (0.45, 0.70, 0.85),
    },
    ChampSpec {
        id: 223,
        key: "Tahm Kench",
        archetypes: &[ChampionArchetype::Tank, ChampionArchetype::Support],
        damage: (0.35, 0.62, 0.03),
        scaling: (0.60, 0.70, 0.68),
    },
    ChampSpec {
        id: 16,
        key: "Soraka",
        archetypes: &[ChampionArchetype::Support, ChampionArchetype::Mage],
        damage: (0.15, 0.83, 0.02),
        scaling: (0.55, 0.72, 0.78),
    },
    ChampSpec {
        id: 266,
        key: "Aatrox",
        archetypes: &[ChampionArchetype::Fighter],
        damage: (0.90, 0.04, 0.06),
        scaling: (0.60, 0.82, 0.62),
    },
    ChampSpec {
        id: 90,
        key: "Malzahar",
        archetypes: &[ChampionArchetype::Mage],
        damage: (0.10, 0.88, 0.02),
        scaling: (0.48, 0.74, 0.78),
    },
    ChampSpec {
        id: 111,
        key: "Nautilus",
        archetypes: &[ChampionArchetype::Tank, ChampionArchetype::Support],
        damage: (0.30, 0.68, 0.02),
        scaling: (0.65, 0.68, 0.55),
    },
    ChampSpec {
        id: 8,
        key: "Vladimir",
        archetypes: &[ChampionArchetype::Mage],
        damage: (0.08, 0.90, 0.02),
        scaling: (0.25, 0.65, 0.98),
    },
    ChampSpec {
        id: 86,
        key: "Garen",
        archetypes: &[ChampionArchetype::Fighter, ChampionArchetype::Tank],
        damage: (0.75, 0.0, 0.25),
        scaling: (0.55, 0.72, 0.65),
    },
    ChampSpec {
        id: 23,
        key: "Tryndamere",
        archetypes: &[ChampionArchetype::Fighter, ChampionArchetype::Assassin],
        damage: (0.95, 0.03, 0.02),
        scaling: (0.55, 0.75, 0.85),
    },
    ChampSpec {
        id: 895,
        key: "Nilah",
        archetypes: &[ChampionArchetype::Fighter, ChampionArchetype::Assassin],
        damage: (0.95, 0.03, 0.02),
        scaling: (0.40, 0.75, 0.90),
    },
    ChampSpec {
        id: 59,
        key: "Jarvan IV",
        archetypes: &[ChampionArchetype::Fighter, ChampionArchetype::Tank],
        damage: (0.85, 0.13, 0.02),
        scaling: (0.75, 0.70, 0.50),
    },
    ChampSpec {
        id: 142,
        key: "Zoé",
        archetypes: &[ChampionArchetype::Mage],
        damage: (0.08, 0.88, 0.04),
        scaling: (0.65, 0.82, 0.62),
    },
    ChampSpec {
        id: 157,
        key: "Yasuo",
        archetypes: &[ChampionArchetype::Fighter, ChampionArchetype::Assassin],
        damage: (0.86, 0.12, 0.02),
        scaling: (0.45, 0.80, 0.85),
    },
    ChampSpec {
        id: 69,
        key: "Cassiopeia",
        archetypes: &[ChampionArchetype::Mage],
        damage: (0.05, 0.93, 0.02),
        scaling: (0.50, 0.82, 0.95),
    },
    ChampSpec {
        id: 412,
        key: "Thresh",
        archetypes: &[ChampionArchetype::Support, ChampionArchetype::Tank],
        damage: (0.35, 0.63, 0.02),
        scaling: (0.64, 0.72, 0.64),
    },
    ChampSpec {
        id: 42,
        key: "Corki",
        archetypes: &[ChampionArchetype::Marksman, ChampionArchetype::Mage],
        damage: (0.76, 0.22, 0.02),
        scaling: (0.55, 0.78, 0.85),
    },
    ChampSpec {
        id: 777,
        key: "Yone",
        archetypes: &[ChampionArchetype::Assassin, ChampionArchetype::Fighter],
        damage: (0.72, 0.25, 0.03),
        scaling: (0.50, 0.80, 0.88),
    },
];

fn build_stats(entries: &[(&str, f32)]) -> NormalizedStats {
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
            "tenacity" => s.tenacity = val,
            "hsp" => s.heal_shield_power = val,
            "ls" => s.lifesteal = val,
            _ => {}
        }
    }
    s
}

fn build_item_entry(spec: &ItemSpec, sem: &ItemSemantics) -> ItemEntry {
    let stats = build_stats(spec.stats);
    let exclusivity = sem.exclusivity_for(spec.id);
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
            sell: spec.gold.1 * 70 / 100,
            purchasable: true,
        },
        maps: MapMask {
            summoners_rift: spec.maps.0,
            howling_abyss: spec.maps.1,
        },
        from: spec.from.to_vec(),
        into: Vec::new(),
        stats,
        exclusivity,
        tags,
        passive_summary: sem
            .passive_override_for(spec.id)
            .map_or_else(String::new, str::to_owned),
        component_spike_score: spike,
        sheet: ItemSheet::default(),
    }
}

pub(super) fn fixture_db() -> Result<PatchDatabase, CoreError> {
    let sem = ItemSemantics::embedded()?;
    let items = ITEM_FIXTURES
        .iter()
        .map(|spec| (spec.id, build_item_entry(spec, &sem)))
        .collect();
    let champions = CHAMP_FIXTURES
        .iter()
        .map(|spec| {
            let profile = ChampionProfile {
                id: spec.id,
                key: String::from(spec.key),
                name: String::from(spec.key),
                archetypes: spec.archetypes.to_vec(),
                primary_role: None,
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
                aram_modifiers: AramBalanceModifiers::default(),
                base_stats: ChampionBaseStats::default(),
            };
            (spec.id, profile)
        })
        .collect();

    Ok(PatchDatabase {
        patch: String::from("16.23.1"),
        locale: String::from("fr_FR"),
        complete: true,
        items,
        champions,
        augments: BTreeMap::new(),
    })
}

pub(super) fn player(
    identity: (&str, &str, &str),
    level: u8,
    kda_cs: (u16, u16, u16, u16),
    item_ids: &[u32],
    local: bool,
) -> PlayerSnapshot {
    PlayerSnapshot {
        champion: String::from(identity.0),
        team: String::from(identity.1),
        role: String::from(identity.2),
        level,
        kills: kda_cs.0,
        deaths: kda_cs.1,
        assists: kda_cs.2,
        creep_score: kda_cs.3,
        summoners: [String::from("Saut éclair"), String::from("Téléportation")],
        items: item_ids
            .iter()
            .map(|&id| ItemSnapshot {
                id,
                name: String::new(),
                total_gold: 0,
            })
            .collect(),
        equipped_gold: 0,
        is_local_player: local,
        keystone_rune: None,
        secondary_rune_tree: None,
        is_dead: false,
        respawn_timer_sec: 0,
    }
}

pub(super) fn stat(item_id: u32, wr: f32, pr: f32) -> SlotItemStat {
    SlotItemStat {
        item_id,
        raw_win_rate: wr,
        smoothed_win_rate: wr,
        pick_rate: pr,
        games: 5000,
        score: wr,
    }
}

pub(super) fn build_meta(
    champion_id: u32,
    role: LaneRole,
    core_items: Vec<u32>,
    priors: &[(ItemSlot, Vec<SlotItemStat>)],
) -> MetaBuildData {
    let slot_priors = priors.iter().cloned().collect();
    MetaBuildData {
        schema_version: 2,
        source: MetaSource::Composite,
        patch: String::from("16.23.1"),
        champion_id,
        role,
        elo: EloBracket::EmeraldPlus,
        opponent_id: None,
        baseline_win_rate: 0.515,
        starter_items: Vec::new(),
        starter_options: Vec::new(),
        core_items,
        slot_priors,
        rune_page: None,
        rune_pages: Vec::new(),
        build_variants: Vec::new(),
        core_paths: Vec::new(),
        skill_priority: Vec::new(),
        skill_order: Vec::new(),
        summoner_spells: None,
        counters: Vec::new(),
        augment_synergies: Vec::new(),
        ranking: None,
    }
}

pub(super) fn ahri_meta() -> MetaBuildData {
    build_meta(
        103,
        LaneRole::Mid,
        vec![3118, 4645, 3089],
        &[
            (
                ItemSlot::Boots,
                vec![
                    stat(3020, 0.535, 0.62),
                    stat(3111, 0.515, 0.14),
                    stat(3047, 0.510, 0.10),
                ],
            ),
            (
                ItemSlot::Slot1,
                vec![stat(3118, 0.535, 0.60), stat(6655, 0.525, 0.30)],
            ),
            (
                ItemSlot::Slot2,
                vec![stat(4645, 0.540, 0.45), stat(6653, 0.530, 0.25)],
            ),
            (
                ItemSlot::Slot3,
                vec![
                    stat(3089, 0.560, 0.30),
                    stat(3157, 0.545, 0.25),
                    stat(6653, 0.540, 0.18),
                    stat(3102, 0.538, 0.12),
                    stat(3135, 0.535, 0.12),
                    stat(3165, 0.525, 0.10),
                ],
            ),
        ],
    )
}

pub(super) fn bruiser_meta() -> MetaBuildData {
    build_meta(
        58,
        LaneRole::Top,
        vec![6692, 3071, 3053],
        &[
            (
                ItemSlot::Boots,
                vec![stat(3047, 0.520, 0.48), stat(3111, 0.518, 0.40)],
            ),
            (ItemSlot::Slot1, vec![stat(6692, 0.525, 0.50)]),
            (ItemSlot::Slot2, vec![stat(3071, 0.535, 0.55)]),
            (
                ItemSlot::Slot3,
                vec![stat(3053, 0.540, 0.40), stat(3156, 0.538, 0.20)],
            ),
        ],
    )
}

pub(super) fn jinx_meta() -> MetaBuildData {
    build_meta(
        222,
        LaneRole::Bottom,
        vec![3032, 3031, 3036],
        &[
            (
                ItemSlot::Boots,
                vec![stat(3006, 0.530, 0.80), stat(3047, 0.515, 0.10)],
            ),
            (ItemSlot::Slot1, vec![stat(3032, 0.535, 0.65)]),
            (ItemSlot::Slot2, vec![stat(3031, 0.545, 0.60)]),
            (
                ItemSlot::Slot3,
                vec![
                    stat(3036, 0.545, 0.35),
                    stat(3033, 0.542, 0.25),
                    stat(6673, 0.530, 0.15),
                ],
            ),
        ],
    )
}

pub(super) fn make_in_game(
    active: &str,
    time: u32,
    gold: u32,
    free_slots: u8,
    players: Vec<PlayerSnapshot>,
) -> InGameState {
    InGameState {
        rune_perk_ids: Vec::new(),
        game_time_sec: time,
        active_champion: String::from(active),
        current_gold: gold,
        free_item_slots: free_slots,
        at_fountain: true,
        in_combat: false,
        is_dead: false,
        team_gold_diff: 0,
        players,
        objectives: Vec::new(),
        events_summary: crate::state::MatchEventsSummary::default(),
        aram_modifiers: None,
        mayhem: None,
        skill_ranks: None,
        active_timers: Vec::new(),
        spike_alerts: Vec::new(),
        timeline: Vec::new(),
        champion_stats: None,
    }
}

fn basket_for(
    db: &PatchDatabase,
    target_item_id: u32,
    gold_slots: (u32, u8),
    owned_ids: &[u32],
    champ_threat: (&str, &EnemyThreatProfile),
) -> BackBasket {
    solve_back_basket(
        &BackBasketContext {
            target_item_id,
            sitting_components: &[],
            current_gold: gold_slots.0,
            free_item_slots: gold_slots.1,
            map: GameMap::SummonersRift,
            component_ctx: ComponentContext {
                owned_ids,
                champion: db.champion_by_name(champ_threat.0),
                threat: champ_threat.1,
                lane_diff: 0,
                game_time_sec: 1100,
            },
        },
        db,
    )
}

fn step_ids(plan: &ComponentOrderPlan) -> Vec<u32> {
    plan.steps.iter().map(|s| s.item_id).collect()
}

fn basket_ids(basket: &BackBasket) -> Vec<u32> {
    basket.items.iter().map(|i| i.item_id).collect()
}

#[test]
fn team_gold_diff_lane_diff_and_unspent_alert_are_exact() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let players = vec![
        player(
            ("Ahri", "CHAOS", "MID"),
            11,
            (3, 2, 3, 130),
            &[3118, 3020, 3340],
            true,
        ),
        player(
            ("Syndra", "ORDER", "MID"),
            12,
            (6, 1, 2, 145),
            &[6655, 3020],
            false,
        ),
        player(
            ("Jinx", "ORDER", "BOTTOM"),
            11,
            (5, 0, 3, 160),
            &[3032],
            false,
        ),
    ];
    let game = make_in_game("Ahri", 960, 1420, 3, players);
    let summary = compute_team_gold(&game, &db, GameMap::SummonersRift);
    assert_eq!(summary.allies_equipped_gold, 3800);
    assert_eq!(summary.enemies_equipped_gold, 6950);
    assert_eq!(summary.team_gold_diff, -3150);

    let lane = summary
        .lane_diff
        .ok_or(CoreError::OfflineCacheUnavailable)?;
    assert_eq!(
        (lane.opponent_champion.as_str(), lane.diff),
        ("Syndra", -150)
    );

    let jinx = summary
        .players
        .iter()
        .find(|p| p.champion == "Jinx")
        .ok_or(CoreError::OfflineCacheUnavailable)?;
    assert!(jinx.unspent_alert);
    assert!(jinx.estimated_unspent_gold >= 1300);

    let aram = compute_team_gold(&game, &db, GameMap::HowlingAbyss);
    assert!(aram.lane_diff.is_none());
    Ok(())
}

#[test]
fn hybrid_champion_damage_profile_adapts_to_real_items() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let magic_players = vec![
        player(
            ("Ahri", "ORDER", "MID"),
            12,
            (3, 2, 3, 140),
            &[3118, 3020],
            true,
        ),
        player(
            ("Kai'Sa", "CHAOS", "BOTTOM"),
            13,
            (6, 1, 4, 160),
            &[3087, 3115, 3157],
            false,
        ),
        player(
            ("Syndra", "CHAOS", "MID"),
            13,
            (7, 1, 3, 155),
            &[6655, 4645, 3020],
            false,
        ),
    ];
    let magic_game = make_in_game("Ahri", 1100, 1400, 3, magic_players);
    let magic_threat = compute_enemy_threat(&magic_game, &db, GameMap::SummonersRift);
    let kaisa_magic = magic_threat
        .enemies
        .iter()
        .find(|e| e.champion == "Kai'Sa")
        .ok_or(CoreError::OfflineCacheUnavailable)?;
    assert!(kaisa_magic.damage_profile.magic > 0.55);
    assert!(magic_threat.magic_share > 0.65);

    let phys_players = vec![
        player(
            ("Ahri", "ORDER", "MID"),
            12,
            (3, 2, 3, 140),
            &[3118, 3020],
            true,
        ),
        player(
            ("Kai'Sa", "CHAOS", "BOTTOM"),
            13,
            (6, 1, 4, 160),
            &[6672, 6676, 3031],
            false,
        ),
    ];
    let phys_game = make_in_game("Ahri", 1100, 1400, 3, phys_players);
    let phys_threat = compute_enemy_threat(&phys_game, &db, GameMap::SummonersRift);
    let kaisa_phys = phys_threat
        .enemies
        .first()
        .ok_or(CoreError::OfflineCacheUnavailable)?;
    assert!(kaisa_phys.damage_profile.physical > 0.85);
    Ok(())
}

#[test]
fn threat_scaling_shifts_from_early_bully_to_late_hypercarry() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let early_players = vec![
        player(("Ahri", "ORDER", "MID"), 6, (1, 1, 0, 55), &[3802], true),
        player(
            ("Renekton", "CHAOS", "TOP"),
            6,
            (1, 1, 0, 55),
            &[3044],
            false,
        ),
        player(
            ("Kayle", "CHAOS", "BOTTOM"),
            6,
            (1, 1, 0, 55),
            &[3044],
            false,
        ),
    ];
    let late_players = vec![
        player(
            ("Ahri", "ORDER", "MID"),
            16,
            (4, 4, 4, 220),
            &[3118, 4645, 3089],
            true,
        ),
        player(
            ("Renekton", "CHAOS", "TOP"),
            16,
            (4, 4, 4, 220),
            &[3071, 3053],
            false,
        ),
        player(
            ("Kayle", "CHAOS", "BOTTOM"),
            16,
            (4, 4, 4, 220),
            &[3071, 3053],
            false,
        ),
    ];
    let early = compute_enemy_threat(
        &make_in_game("Ahri", 420, 900, 4, early_players),
        &db,
        GameMap::SummonersRift,
    );
    let late = compute_enemy_threat(
        &make_in_game("Ahri", 1920, 900, 2, late_players),
        &db,
        GameMap::SummonersRift,
    );
    assert_eq!(
        early.primary_threat.as_ref().map(|e| e.champion.as_str()),
        Some("Renekton")
    );
    assert_eq!(
        late.primary_threat.as_ref().map(|e| e.champion.as_str()),
        Some("Kayle")
    );
    Ok(())
}

#[test]
fn slot1_preserves_core_while_boots_adapt_to_enemy_threat() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let players = vec![
        player(("Ahri", "ORDER", "MID"), 8, (1, 1, 1, 75), &[1001], true),
        player(
            ("Syndra", "CHAOS", "MID"),
            9,
            (5, 0, 2, 85),
            &[6655, 3020],
            false,
        ),
        player(
            ("Nautilus", "CHAOS", "UTILITY"),
            7,
            (0, 1, 6, 15),
            &[3111],
            false,
        ),
    ];
    let dec = evaluate_match(
        &make_in_game("Ahri", 600, 1300, 4, players),
        GameMode::RankedSolo,
        &db,
        &ahri_meta(),
    );
    assert_eq!(dec.itemization.target_slot, ItemSlot::Slot1);
    assert_eq!(
        dec.itemization.recommended_items.first().map(|r| r.item_id),
        Some(3118)
    );
    assert_eq!(
        dec.itemization
            .boots_recommendation
            .as_ref()
            .map(|b| b.item_id),
        Some(3111)
    );
    Ok(())
}

#[test]
fn started_item_stays_target_and_boots_come_right_after_first_item() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let evaluate = |ahri_items: &[u32]| {
        let players = vec![
            player(("Ahri", "ORDER", "MID"), 9, (2, 1, 1, 90), ahri_items, true),
            player(("Syndra", "CHAOS", "MID"), 9, (1, 2, 1, 85), &[6655], false),
        ];
        evaluate_match(
            &make_in_game("Ahri", 700, 400, 4, players),
            GameMode::RankedSolo,
            &db,
            &ahri_meta(),
        )
    };

    let started = evaluate(&[3145, 1001]);
    let first = started.itemization.recommended_items.first();
    assert_eq!(first.map(|r| r.item_id), Some(6655));
    assert_eq!(
        first.map(|r| r.short_reason.as_str()),
        Some("Item en cours")
    );
    assert!(!started.itemization.boots_due);

    let after_first_item = evaluate(&[3118, 1001]);
    assert!(after_first_item.itemization.boots_due);
    let boots_id = after_first_item
        .itemization
        .boots_recommendation
        .as_ref()
        .map(|b| b.item_id);
    assert_eq!(
        after_first_item
            .component_order
            .as_ref()
            .map(|o| o.target_item_id),
        boots_id
    );
    Ok(())
}

#[test]
fn slot3_pivots_to_liandry_for_double_hp_tanks() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let tank_players = vec![
        player(
            ("Ahri", "ORDER", "MID"),
            14,
            (5, 2, 5, 190),
            &[3118, 4645, 3020],
            true,
        ),
        player(
            ("Dr. Mundo", "CHAOS", "TOP"),
            14,
            (6, 2, 5, 180),
            &[3084, 3083, 3065],
            false,
        ),
        player(
            ("Tahm Kench", "CHAOS", "UTILITY"),
            13,
            (2, 2, 12, 60),
            &[3084, 3068],
            false,
        ),
    ];
    let tanks = evaluate_match(
        &make_in_game("Ahri", 1500, 1600, 3, tank_players),
        GameMode::RankedSolo,
        &db,
        &ahri_meta(),
    );
    assert_eq!(tanks.itemization.target_slot, ItemSlot::Slot3);
    assert_eq!(
        tanks
            .itemization
            .recommended_items
            .first()
            .map(|r| r.item_id),
        Some(6653)
    );
    assert!(tanks.threat.alerts.iter().any(|a| a == "Double Tank HP"));
    Ok(())
}

#[test]
fn slot3_pivots_to_zhonya_and_seekers_for_fed_ad_assassin() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let zed_players = vec![
        player(
            ("Ahri", "ORDER", "MID"),
            13,
            (3, 4, 4, 170),
            &[3118, 4645, 3020],
            true,
        ),
        player(
            ("Zed", "CHAOS", "MID"),
            15,
            (11, 1, 3, 185),
            &[6697, 6692, 3158],
            false,
        ),
    ];
    let zed = evaluate_match(
        &make_in_game("Ahri", 1400, 1650, 3, zed_players),
        GameMode::RankedSolo,
        &db,
        &ahri_meta(),
    );
    assert_eq!(
        zed.itemization.recommended_items.first().map(|r| r.item_id),
        Some(3157)
    );
    assert!(
        zed.itemization
            .sitting_components
            .iter()
            .any(|s| s.kind == SittingComponentKind::SeekersArmguard && s.item_id == 2420)
    );
    Ok(())
}

#[test]
fn bruiser_pivots_to_maw_and_hexdrinker_against_heavy_ap() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let vs_ap = vec![
        player(
            ("Renekton", "ORDER", "TOP"),
            13,
            (3, 3, 3, 175),
            &[6692, 3071, 3111],
            true,
        ),
        player(
            ("Syndra", "CHAOS", "MID"),
            15,
            (8, 1, 4, 195),
            &[6655, 4645, 3020],
            false,
        ),
        player(
            ("Kai'Sa", "CHAOS", "BOTTOM"),
            13,
            (5, 2, 5, 170),
            &[3087, 3115, 3157],
            false,
        ),
    ];
    let maw = evaluate_match(
        &make_in_game("Renekton", 1450, 1420, 3, vs_ap),
        GameMode::RankedSolo,
        &db,
        &bruiser_meta(),
    );
    assert_eq!(
        maw.itemization.recommended_items.first().map(|r| r.item_id),
        Some(3156)
    );
    assert!(
        maw.itemization
            .sitting_components
            .iter()
            .any(|s| s.kind == SittingComponentKind::Hexdrinker && s.item_id == 3155)
    );
    Ok(())
}

#[test]
fn itemization_enforces_lifeline_and_map_exclusivity() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let with_sterak = vec![
        player(
            ("Renekton", "ORDER", "TOP"),
            15,
            (4, 3, 4, 210),
            &[6692, 3071, 3053, 3111],
            true,
        ),
        player(
            ("Syndra", "CHAOS", "MID"),
            15,
            (8, 1, 4, 195),
            &[6655, 4645, 3020],
            false,
        ),
    ];
    let sterak = evaluate_match(
        &make_in_game("Renekton", 1750, 1420, 2, with_sterak),
        GameMode::RankedSolo,
        &db,
        &bruiser_meta(),
    );
    assert!(
        sterak
            .itemization
            .recommended_items
            .iter()
            .all(|r| r.item_id != 3156 && r.item_id != 2051)
    );
    assert!(
        sterak
            .itemization
            .sitting_components
            .iter()
            .all(|s| s.item_id != 3155)
    );
    Ok(())
}

fn jinx_vs_healers_and_suppression() -> InGameState {
    let players = vec![
        player(
            ("Jinx", "ORDER", "BOTTOM"),
            13,
            (5, 2, 4, 190),
            &[3032, 3031, 3006],
            true,
        ),
        player(
            ("Aatrox", "CHAOS", "TOP"),
            14,
            (6, 2, 4, 180),
            &[3068, 3075, 3047],
            false,
        ),
        player(
            ("Soraka", "CHAOS", "UTILITY"),
            12,
            (1, 1, 14, 20),
            &[6617, 3083],
            false,
        ),
        player(
            ("Malzahar", "CHAOS", "MID"),
            13,
            (4, 2, 6, 170),
            &[6653, 3020],
            false,
        ),
    ];
    make_in_game("Jinx", 1500, 1400, 3, players)
}

#[test]
fn qss_is_skipped_when_champion_pool_never_builds_it() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let game = jinx_vs_healers_and_suppression();
    let without_mercurial = evaluate_match(&game, GameMode::RankedSolo, &db, &jinx_meta());
    assert!(
        without_mercurial
            .itemization
            .sitting_components
            .iter()
            .all(|s| s.kind != SittingComponentKind::QuicksilverSash)
    );
    Ok(())
}

#[test]
fn itemization_detects_anti_heal_dual_synergy_and_qss() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let game = jinx_vs_healers_and_suppression();
    let mut meta = jinx_meta();
    let _ = meta
        .slot_priors
        .insert(ItemSlot::Slot4, vec![stat(3139, 0.530, 0.20)]);
    let dec = evaluate_match(&game, GameMode::RankedSolo, &db, &meta);
    assert_eq!(
        dec.itemization.recommended_items.first().map(|r| r.item_id),
        Some(3033)
    );
    assert!(dec.threat.alerts.iter().any(|a| a == "Anti-heal requis"));
    assert!(
        dec.itemization
            .sitting_components
            .iter()
            .any(|s| s.kind == SittingComponentKind::QuicksilverSash && s.item_id == 3140)
    );
    assert!(
        dec.itemization
            .sitting_components
            .iter()
            .any(|s| s.kind == SittingComponentKind::AntiHeal && s.item_id == 3123)
    );
    Ok(())
}

#[test]
fn enemy_counters_follow_each_enemy_threat() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let mut meta = jinx_meta();
    let _ = meta
        .slot_priors
        .insert(ItemSlot::Slot4, vec![stat(3139, 0.530, 0.20)]);
    let dec = evaluate_match(
        &jinx_vs_healers_and_suppression(),
        GameMode::RankedSolo,
        &db,
        &meta,
    );
    let counters = |champion: &str| -> Vec<u32> {
        dec.itemization
            .enemy_counters
            .iter()
            .find(|c| c.champion == champion)
            .map_or_default(|c| c.items.iter().map(|i| i.item_id).collect())
    };
    let healers: Vec<&str> = dec
        .threat
        .enemies
        .iter()
        .filter(|e| e.tags.iter().any(|t| t == "Soin élevé"))
        .map(|e| e.champion.as_str())
        .collect();
    assert_ne!(healers, Vec::<&str>::new());
    assert!(healers.iter().all(|h| counters(h).contains(&3033)));
    assert_eq!(
        dec.itemization.enemy_counters.len(),
        dec.threat.enemies.len()
    );
    assert!(
        dec.itemization
            .enemy_counters
            .iter()
            .all(|c| c.items.len() <= 2)
    );
    Ok(())
}

#[test]
fn component_order_prioritizes_spikes_and_lane_state() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let neutral = EnemyThreatProfile::default();
    let plan = |champ: &str, target: u32, lane_diff: i32| -> Option<ComponentOrderPlan> {
        let ctx = ComponentContext {
            owned_ids: &[],
            champion: db.champion_by_name(champ),
            threat: &neutral,
            lane_diff,
            game_time_sec: 720,
        };
        prioritize_components(&ctx, &db, target)
    };

    let luden = plan("Ahri", 6655, 0).ok_or(CoreError::OfflineCacheUnavailable)?;
    assert_eq!(step_ids(&luden), vec![3802, 3145, 1052]);

    let ahead_bc = plan("Renekton", 3071, 250).ok_or(CoreError::OfflineCacheUnavailable)?;
    assert_eq!(step_ids(&ahead_bc), vec![3044, 1037, 3067]);

    let behind_bc = plan("Renekton", 3071, -600).ok_or(CoreError::OfflineCacheUnavailable)?;
    assert_eq!(step_ids(&behind_bc), vec![3044, 3067, 1037]);

    let ie = plan("Jinx", 3031, 0).ok_or(CoreError::OfflineCacheUnavailable)?;
    assert_eq!(step_ids(&ie), vec![1038, 1037, 1018]);
    Ok(())
}

#[test]
fn component_order_prioritizes_defensive_spikes_and_subtracts_owned() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let phys_burst = EnemyThreatProfile {
        burst_ad: 0.85,
        physical_share: 0.75,
        ..EnemyThreatProfile::default()
    };
    let zhonya_ctx = ComponentContext {
        owned_ids: &[],
        champion: db.champion_by_name("Ahri"),
        threat: &phys_burst,
        lane_diff: -200,
        game_time_sec: 1200,
    };
    let zhonya =
        prioritize_components(&zhonya_ctx, &db, 3157).ok_or(CoreError::OfflineCacheUnavailable)?;
    assert_eq!(step_ids(&zhonya), vec![2420, 1058]);

    let magic_burst = EnemyThreatProfile {
        burst_ap: 0.85,
        magic_share: 0.72,
        ..EnemyThreatProfile::default()
    };
    let maw_ctx = ComponentContext {
        owned_ids: &[3155],
        champion: db.champion_by_name("Renekton"),
        threat: &magic_burst,
        lane_diff: 0,
        game_time_sec: 1200,
    };
    let maw =
        prioritize_components(&maw_ctx, &db, 3156).ok_or(CoreError::OfflineCacheUnavailable)?;
    assert_eq!(maw.total_remaining_cost, 1800);
    assert_eq!(step_ids(&maw), vec![3133]);
    Ok(())
}

#[test]
fn back_basket_solves_varied_gold_budgets() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let magic_threat = EnemyThreatProfile {
        burst_ap: 0.80,
        magic_share: 0.68,
        ..EnemyThreatProfile::default()
    };
    let neutral = EnemyThreatProfile::default();

    let b450 = basket_for(&db, 3156, (450, 3), &[3111], ("Renekton", &magic_threat));
    assert_eq!(basket_ids(&b450), vec![1033]);
    assert_eq!((b450.spent_gold, b450.remaining_gold), (400, 50));

    let b875 = basket_for(&db, 3031, (875, 3), &[3006], ("Jinx", &neutral));
    assert_eq!((basket_ids(&b875), b875.spent_gold), (vec![1037], 875));

    let b1350 = basket_for(&db, 6655, (1350, 3), &[3020], ("Ahri", &neutral));
    assert_eq!(
        (basket_ids(&b1350), b1350.spent_gold),
        (vec![3802, 2055], 1275)
    );

    let b1420 = basket_for(&db, 3156, (1420, 3), &[3111], ("Renekton", &magic_threat));
    assert_eq!(basket_ids(&b1420), vec![3155, 2055]);
    assert_eq!((b1420.spent_gold, b1420.remaining_gold), (1375, 45));
    Ok(())
}

#[test]
fn back_basket_enforces_tight_and_full_inventory_slots() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let magic_threat = EnemyThreatProfile {
        burst_ap: 0.80,
        magic_share: 0.68,
        ..EnemyThreatProfile::default()
    };

    let b2100 = basket_for(
        &db,
        3156,
        (2100, 1),
        &[3111, 1036],
        ("Renekton", &magic_threat),
    );
    assert_eq!(basket_ids(&b2100), vec![3155, 3133]);
    assert_eq!((b2100.spent_gold, b2100.free_slots_after), (2000, 0));

    let tight = basket_for(&db, 3156, (900, 1), &[3111], ("Renekton", &magic_threat));
    assert_eq!((tight.items.len(), tight.free_slots_after), (1, 0));

    let zero_slot = basket_for(
        &db,
        3156,
        (850, 0),
        &[3111, 3155, 3133],
        ("Renekton", &magic_threat),
    );
    assert_eq!(
        zero_slot.items.first().map(|i| i.kind),
        Some(PurchaseKind::ItemCompletion)
    );
    assert_eq!(basket_ids(&zero_slot), vec![3156, 2055]);
    assert_eq!(zero_slot.free_slots_after, 0);
    Ok(())
}

#[test]
fn back_basket_prioritizes_sitting_component_and_map_fillers() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let neutral = EnemyThreatProfile::default();
    let ahri = db.champion_by_name("Ahri");

    let boots_filler = basket_for(&db, 6655, (1575, 3), &[], ("Ahri", &neutral));
    assert_eq!(basket_ids(&boots_filler), vec![3802, 1001, 2055]);

    let sitting = SittingComponentRecommendation {
        kind: SittingComponentKind::AntiHeal,
        item_id: 3916,
        name: String::from("Orbe de l'oubli"),
        remaining_cost: 800,
        priority: 0.85,
        short_reason: String::from("Anti-heal 800g"),
        upgrades_into: Some(3165),
    };
    let base_comp = ComponentContext {
        owned_ids: &[3020],
        champion: ahri,
        threat: &neutral,
        lane_diff: 0,
        game_time_sec: 720,
    };
    let with_sitting = solve_back_basket(
        &BackBasketContext {
            target_item_id: 6655,
            sitting_components: &[sitting],
            current_gold: 1250,
            free_item_slots: 3,
            map: GameMap::SummonersRift,
            component_ctx: base_comp,
        },
        &db,
    );
    assert_eq!(basket_ids(&with_sitting), vec![3916, 1052]);

    let aram = solve_back_basket(
        &BackBasketContext {
            target_item_id: 6655,
            sitting_components: &[],
            current_gold: 1350,
            free_item_slots: 3,
            map: GameMap::HowlingAbyss,
            component_ctx: base_comp,
        },
        &db,
    );
    assert_eq!(basket_ids(&aram), vec![3802]);
    Ok(())
}

struct PlayerRow {
    id: (&'static str, &'static str, &'static str),
    lvl: u8,
    kda: (u16, u16, u16, u16),
    items: &'static [u32],
    local: bool,
}

const BENCH_ROSTER: &[PlayerRow] = &[
    PlayerRow {
        id: ("Renekton", "ORDER", "TOP"),
        lvl: 12,
        kda: (2, 2, 3, 130),
        items: &[3071, 3047],
        local: false,
    },
    PlayerRow {
        id: ("Ahri", "ORDER", "MID"),
        lvl: 13,
        kda: (4, 2, 4, 150),
        items: &[3118, 4645, 3020],
        local: true,
    },
    PlayerRow {
        id: ("Jinx", "ORDER", "BOTTOM"),
        lvl: 12,
        kda: (3, 3, 2, 145),
        items: &[3032, 3006],
        local: false,
    },
    PlayerRow {
        id: ("Aatrox", "CHAOS", "TOP"),
        lvl: 13,
        kda: (4, 1, 2, 140),
        items: &[6692, 3047],
        local: false,
    },
    PlayerRow {
        id: ("Syndra", "CHAOS", "MID"),
        lvl: 14,
        kda: (6, 1, 3, 160),
        items: &[6655, 4645, 3020],
        local: false,
    },
    PlayerRow {
        id: ("Kai'Sa", "CHAOS", "BOTTOM"),
        lvl: 12,
        kda: (3, 2, 4, 150),
        items: &[3087, 3115, 1052],
        local: false,
    },
    PlayerRow {
        id: ("Dr. Mundo", "CHAOS", "JUNGLE"),
        lvl: 12,
        kda: (2, 2, 5, 120),
        items: &[3084, 3065],
        local: false,
    },
    PlayerRow {
        id: ("Nautilus", "CHAOS", "UTILITY"),
        lvl: 10,
        kda: (0, 4, 9, 24),
        items: &[3111],
        local: false,
    },
];

fn bench_players() -> Vec<PlayerSnapshot> {
    BENCH_ROSTER
        .iter()
        .map(|row| player(row.id, row.lvl, row.kda, row.items, row.local))
        .collect()
}

#[test]
fn full_engine_pipeline_completes_under_one_millisecond() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let meta = ahri_meta();
    let mut game = make_in_game("Ahri", 1300, 1420, 3, bench_players());
    game.champion_stats = Some(live_stats());
    let threat = compute_enemy_threat(&game, &db, GameMap::SummonersRift);
    let advice = recommend_items(
        &ItemizationContext {
            in_game: &game,
            map: GameMap::SummonersRift,
            threat: &threat,
            allies: &AllyProfile::default(),
            combat: None,
            lane_diff: -650,
            meta: &meta,
            page: None,
        },
        &db,
    );
    assert_ne!(advice.recommended_items.len(), 0);

    let fastest = (0..100)
        .map(|_| {
            let start = Instant::now();
            let decision = evaluate_match(&game, GameMode::RankedSolo, &db, &meta);
            assert!(decision.back_basket.is_some());
            start.elapsed().as_micros()
        })
        .min()
        .unwrap_or(u128::MAX);
    assert!(fastest < 1000, "latence trop élevée : {fastest} µs");
    Ok(())
}

const LATE_GAME_ROSTER: &[PlayerRow] = &[
    PlayerRow {
        id: ("Ahri", "ORDER", "MID"),
        lvl: 17,
        kda: (6, 4, 7, 260),
        items: &[3118, 4645, 3089, 3157, 3020],
        local: true,
    },
    PlayerRow {
        id: ("Renekton", "ORDER", "TOP"),
        lvl: 17,
        kda: (5, 4, 6, 250),
        items: &[6692, 3071, 3053, 3156, 3047],
        local: false,
    },
    PlayerRow {
        id: ("Jinx", "ORDER", "BOTTOM"),
        lvl: 17,
        kda: (8, 4, 6, 290),
        items: &[3032, 3031, 3036, 6673, 3006],
        local: false,
    },
    PlayerRow {
        id: ("Kayle", "ORDER", "JUNGLE"),
        lvl: 17,
        kda: (5, 4, 7, 240),
        items: &[3115, 3089, 3157, 3135, 3006],
        local: false,
    },
    PlayerRow {
        id: ("Nautilus", "ORDER", "UTILITY"),
        lvl: 15,
        kda: (1, 5, 16, 40),
        items: &[3084, 3068, 3075, 3111],
        local: false,
    },
    PlayerRow {
        id: ("Syndra", "CHAOS", "MID"),
        lvl: 18,
        kda: (5, 4, 5, 290),
        items: &[6655, 4645, 3089, 3157, 3135, 3020],
        local: false,
    },
    PlayerRow {
        id: ("Malzahar", "CHAOS", "TOP"),
        lvl: 18,
        kda: (5, 4, 5, 220),
        items: &[6653, 3157, 3020],
        local: false,
    },
    PlayerRow {
        id: ("Kai'Sa", "CHAOS", "BOTTOM"),
        lvl: 17,
        kda: (5, 4, 6, 260),
        items: &[3087, 3115, 3157, 3089, 3006],
        local: false,
    },
    PlayerRow {
        id: ("Aatrox", "CHAOS", "JUNGLE"),
        lvl: 17,
        kda: (5, 4, 6, 250),
        items: &[6692, 3071, 3053, 3047],
        local: false,
    },
    PlayerRow {
        id: ("Soraka", "CHAOS", "UTILITY"),
        lvl: 15,
        kda: (1, 5, 16, 30),
        items: &[6617, 3083, 3065, 3111],
        local: false,
    },
];

#[test]
fn threat_averages_do_not_overflow_u16_in_late_game() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let players: Vec<PlayerSnapshot> = LATE_GAME_ROSTER
        .iter()
        .map(|row| player(row.id, row.lvl, row.kda, row.items, row.local))
        .collect();
    let game = make_in_game("Ahri", 2200, 1500, 1, players);
    let gold = compute_team_gold(&game, &db, GameMap::SummonersRift);
    assert!(gold.allies_equipped_gold + gold.enemies_equipped_gold > u32::from(u16::MAX));

    let threat = compute_enemy_threat(&game, &db, GameMap::SummonersRift);
    let syndra = threat
        .enemies
        .iter()
        .find(|e| e.champion == "Syndra")
        .ok_or(CoreError::OfflineCacheUnavailable)?;
    let malzahar = threat
        .enemies
        .iter()
        .find(|e| e.champion == "Malzahar")
        .ok_or(CoreError::OfflineCacheUnavailable)?;
    assert!(syndra.equipped_gold > malzahar.equipped_gold + 6000);
    assert!(syndra.threat_score > malzahar.threat_score + 0.15);
    Ok(())
}

#[test]
fn owned_basic_component_upgrades_epic_and_avoids_duplicate_leaves() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let neutral = EnemyThreatProfile::default();
    let luden_ctx = ComponentContext {
        owned_ids: &[3020, 1052],
        champion: db.champion_by_name("Ahri"),
        threat: &neutral,
        lane_diff: 0,
        game_time_sec: 540,
    };
    let plan =
        prioritize_components(&luden_ctx, &db, 6655).ok_or(CoreError::OfflineCacheUnavailable)?;
    assert_eq!(
        plan.steps.first().map(|s| (s.item_id, s.remaining_cost)),
        Some((3802, 800))
    );

    let basket = basket_for(&db, 6655, (850, 3), &[3020, 1052], ("Ahri", &neutral));
    assert_eq!(basket_ids(&basket), vec![3802]);
    assert_eq!(basket.spent_gold, 800);

    let rabadon = basket_for(&db, 3089, (2500, 3), &[3020, 1058], ("Ahri", &neutral));
    assert_eq!(basket_ids(&rabadon), vec![3089, 2055]);
    let rabadon_part = basket_for(&db, 3089, (1300, 3), &[3020, 1058], ("Ahri", &neutral));
    assert_eq!(basket_ids(&rabadon_part), vec![1058, 2055]);

    let cleaver = basket_for(&db, 3071, (900, 3), &[3047, 1037], ("Renekton", &neutral));
    assert!(cleaver.items.iter().all(|i| i.item_id != 1037));
    Ok(())
}

#[test]
fn tier3_boots_excluded_and_manaless_mage_gets_no_mana_sitting() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let vlad_meta = build_meta(
        8,
        LaneRole::Mid,
        vec![4645, 3089, 3157],
        &[
            (
                ItemSlot::Boots,
                vec![stat(3020, 0.525, 0.50), stat(3111, 0.515, 0.25)],
            ),
            (ItemSlot::Slot1, vec![stat(4645, 0.530, 0.45)]),
        ],
    );
    let players = vec![
        player(
            ("Vladimir", "ORDER", "MID"),
            8,
            (2, 1, 1, 78),
            &[1001],
            true,
        ),
        player(
            ("Syndra", "CHAOS", "MID"),
            9,
            (5, 0, 2, 88),
            &[6655, 3020],
            false,
        ),
        player(
            ("Nautilus", "CHAOS", "UTILITY"),
            7,
            (0, 1, 6, 18),
            &[3111],
            false,
        ),
    ];
    let item = evaluate_match(
        &make_in_game("Vladimir", 600, 1300, 4, players),
        GameMode::RankedSolo,
        &db,
        &vlad_meta,
    )
    .itemization;
    assert!(item.boots_candidates.iter().all(|b| b.item_id != 3173));
    assert_eq!(
        item.boots_recommendation.as_ref().map(|b| b.item_id),
        Some(3111)
    );
    assert!(
        item.sitting_components
            .iter()
            .all(|s| s.kind != SittingComponentKind::EarlyMana)
    );
    Ok(())
}

#[test]
fn illegal_target_override_is_rejected_without_dead_components() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let players = vec![
        player(
            ("Renekton", "ORDER", "TOP"),
            15,
            (4, 3, 4, 210),
            &[6692, 3071, 3053, 3111],
            true,
        ),
        player(
            ("Syndra", "CHAOS", "MID"),
            15,
            (8, 1, 4, 195),
            &[6655, 4645, 3020],
            false,
        ),
    ];
    let game = make_in_game("Renekton", 1750, 1400, 2, players);
    let dec = evaluate_match_for_target(
        &game,
        GameMode::RankedSolo,
        &db,
        &bruiser_meta(),
        BuildSelection {
            target_item_id: Some(3156),
            ..BuildSelection::default()
        },
    );
    assert_ne!(
        dec.back_basket.as_ref().map(|b| b.target_item_id),
        Some(3156)
    );

    let direct = basket_for(
        &db,
        3156,
        (1400, 2),
        &[3053, 3111],
        ("Renekton", &EnemyThreatProfile::default()),
    );
    assert!(
        direct.items.iter().all(
            |i| i.kind != PurchaseKind::EpicComponent && i.kind != PurchaseKind::BasicComponent
        )
    );
    Ok(())
}

#[test]
fn basket_falls_back_to_affordable_sitting_and_stacks_second_ward() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let neutral = EnemyThreatProfile::default();
    let sittings = [
        SittingComponentRecommendation {
            kind: SittingComponentKind::QuicksilverSash,
            item_id: 3140,
            name: String::from("Ceinture de mercure"),
            remaining_cost: 1300,
            priority: 0.92,
            short_reason: String::from("Purge suppression / CC"),
            upgrades_into: Some(3139),
        },
        SittingComponentRecommendation {
            kind: SittingComponentKind::AntiHeal,
            item_id: 3123,
            name: String::from("Marque du bourreau"),
            remaining_cost: 800,
            priority: 0.88,
            short_reason: String::from("Anti-heal 800g"),
            upgrades_into: Some(3033),
        },
    ];
    let basket = solve_back_basket(
        &BackBasketContext {
            target_item_id: 3031,
            sitting_components: &sittings,
            current_gold: 900,
            free_item_slots: 3,
            map: GameMap::SummonersRift,
            component_ctx: ComponentContext {
                owned_ids: &[3006],
                champion: db.champion_by_name("Jinx"),
                threat: &neutral,
                lane_diff: 0,
                game_time_sec: 1100,
            },
        },
        &db,
    );
    assert_eq!(basket_ids(&basket), vec![3123, 2055]);

    let ward_stack = basket_for(&db, 3031, (100, 0), &[3006, 2055], ("Jinx", &neutral));
    assert_eq!(basket_ids(&ward_stack), vec![2055]);
    assert_eq!(ward_stack.items.first().map(|i| i.slot_delta), Some(0));
    assert_eq!(ward_stack.free_slots_after, 0);
    Ok(())
}

#[test]
fn meta_query_resolves_role_and_opponent_by_mode() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let game = make_in_game("Ahri", 1200, 1400, 3, bench_players());
    let rift_q = meta_query_for_match(
        &game,
        GameMode::RankedSolo,
        String::from("16.23.1"),
        EloBracket::EmeraldPlus,
        &db,
    );
    assert_eq!(
        (rift_q.champion_id, rift_q.role, rift_q.opponent_id),
        (103, LaneRole::Mid, Some(134))
    );

    let aram_q = meta_query_for_match(
        &game,
        GameMode::Aram,
        String::from("16.23.1"),
        EloBracket::EmeraldPlus,
        &db,
    );
    assert_eq!((aram_q.role, aram_q.opponent_id), (LaneRole::Aram, None));
    Ok(())
}

#[test]
fn slot_stat_fallback_prefers_highest_game_volume() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let low_vol = SlotItemStat {
        item_id: 3157,
        raw_win_rate: 0.49,
        smoothed_win_rate: 0.49,
        pick_rate: 0.02,
        games: 80,
        score: 0.49,
    };
    let high_vol = SlotItemStat {
        item_id: 3157,
        raw_win_rate: 0.56,
        smoothed_win_rate: 0.56,
        pick_rate: 0.28,
        games: 25_000,
        score: 0.56,
    };
    let meta = build_meta(
        103,
        LaneRole::Mid,
        vec![3118, 4645, 3089],
        &[
            (ItemSlot::Slot2, vec![low_vol]),
            (ItemSlot::Slot3, vec![high_vol]),
        ],
    );
    let slot4_players = vec![
        player(
            ("Ahri", "ORDER", "MID"),
            15,
            (5, 2, 5, 210),
            &[3118, 4645, 3089, 3020],
            true,
        ),
        player(
            ("Zed", "CHAOS", "MID"),
            15,
            (9, 2, 4, 200),
            &[6697, 6692, 3158],
            false,
        ),
    ];
    let slot4 = evaluate_match(
        &make_in_game("Ahri", 1800, 1600, 2, slot4_players),
        GameMode::RankedSolo,
        &db,
        &meta,
    );
    let zhonya = slot4
        .itemization
        .recommended_items
        .iter()
        .find(|r| r.item_id == 3157)
        .ok_or(CoreError::OfflineCacheUnavailable)?;
    assert!(zhonya.slot_win_rate.is_some_and(|wr| wr > 0.555));
    Ok(())
}

fn ahri_against_ad(items: &[u32], meta: &MetaBuildData) -> Result<Vec<u32>, CoreError> {
    let db = fixture_db()?;
    let players = vec![
        player(("Ahri", "ORDER", "MID"), 16, (5, 5, 5, 60), items, true),
        player(
            ("Zed", "CHAOS", "MID"),
            16,
            (12, 2, 4, 60),
            &[6697, 6692, 3158],
            false,
        ),
        player(
            ("Jinx", "CHAOS", "BOTTOM"),
            16,
            (10, 3, 4, 60),
            &[3032, 3031, 3006],
            false,
        ),
    ];
    let game = make_in_game("Ahri", 1200, 250, 3, players);
    let decision = evaluate_match(&game, GameMode::Aram, &db, meta);
    Ok(decision
        .itemization
        .recommended_items
        .iter()
        .map(|r| r.item_id)
        .collect())
}

#[test]
fn off_meta_counters_are_ignored_and_full_build_stops_advice() -> Result<(), CoreError> {
    let mut meta = ahri_meta();
    let ghost = SlotItemStat {
        games: 1,
        pick_rate: 0.0003,
        raw_win_rate: 1.0,
        smoothed_win_rate: 0.52,
        ..stat(3075, 0.52, 0.0)
    };
    meta.slot_priors
        .entry(ItemSlot::Slot3)
        .or_default()
        .push(ghost);

    let late = ahri_against_ad(&[3118, 3020, 3157], &meta)?;
    assert_eq!(late.first(), Some(&4645));
    assert!(!late.contains(&3075));

    let full = ahri_against_ad(&[3118, 4645, 3157, 3102, 3089, 3020], &meta)?;
    assert_eq!(full, Vec::<u32>::new());
    Ok(())
}

#[test]
fn next_item_follows_paths_matching_owned_items() -> Result<(), CoreError> {
    let mut meta = ahri_meta();
    meta.core_paths = vec![
        core_path(&[3118, 4645, 3089], 6000, 3200),
        core_path(&[6655, 6653, 3157], 5000, 2600),
    ];
    let after_malignance = ahri_against_ad(&[3118, 3020], &meta)?;
    let after_luden = ahri_against_ad(&[6655, 3020], &meta)?;
    assert_eq!(after_malignance.first(), Some(&4645));
    assert_eq!(after_luden.first(), Some(&6653));
    Ok(())
}

fn ahri_with_augment(augment_id: &str) -> Result<Vec<ScoredItemRecommendation>, CoreError> {
    let db = fixture_db()?;
    let players = vec![
        player(("Ahri", "ORDER", "MID"), 9, (2, 2, 2, 40), &[3020], true),
        player(("Zed", "CHAOS", "MID"), 9, (2, 2, 2, 40), &[3158], false),
    ];
    let mut game = make_in_game("Ahri", 600, 400, 5, players);
    game.mayhem = Some(MayhemStateSnapshot {
        picked_augments: vec![MayhemAugmentSnapshot {
            id: String::from(augment_id),
            name: String::from("Augment"),
            tier: String::from("Prismatique"),
            summary: String::new(),
        }],
        ..MayhemStateSnapshot::default()
    });
    Ok(
        evaluate_match(&game, GameMode::AramMayhem, &db, &ahri_meta())
            .itemization
            .recommended_items,
    )
}

#[test]
fn transformative_augments_pivot_the_item_pool() -> Result<(), CoreError> {
    let baseline = ahri_with_augment("ARAM_Deft")?;
    assert!(
        baseline
            .iter()
            .all(|r| r.item_id != 3084 && r.item_id != 3031)
    );

    let heartsteel = ahri_with_augment("ARAM_Quest_SteelYourHeart")?;
    let first = heartsteel
        .first()
        .ok_or(CoreError::OfflineCacheUnavailable)?;
    assert_eq!(first.item_id, 3084);
    assert_eq!(first.short_reason, "Pivot Augment");

    let gauntlet = ahri_with_augment("ARAM_JeweledGauntlet")?;
    assert!(gauntlet.iter().take(3).any(|r| r.item_id == 3031));

    let db = fixture_db()?;
    let physical = ahri_with_augment("ARAM_escAPADe")?;
    let top = physical.first().and_then(|r| db.item(r.item_id));
    assert!(top.is_some_and(|e| e.stats.ad > 0.0 && e.stats.ap < 1.0));
    Ok(())
}

#[test]
fn picked_augments_favor_items_sharing_their_stats() {
    use crate::engine::evidence::{augment_axes, augment_synergy, stat_axes};

    let picked = [MayhemAugmentSnapshot {
        id: String::from("dual_wield"),
        name: String::from("Ambidextrie"),
        tier: String::from("Prismatique"),
        summary: String::from("Vitesse d'attaque et effets à l'impact"),
    }];
    let axes = augment_axes(&picked);
    let attack_speed = stat_axes(&build_stats(&[("as", 0.45)]));
    let ability_power = stat_axes(&build_stats(&[("ap", 100.0)]));
    assert!(augment_synergy(&axes, &attack_speed) > augment_synergy(&axes, &ability_power));
}

#[test]
fn champ_select_bundle_prioritizes_pool_counters_and_aram_modifiers() -> Result<(), CoreError> {
    use crate::config::{ChampionPoolConfig, FlashKey};
    use crate::data::builtin::builtin_fallback_db;
    use crate::engine::{ChampSelectContext, build_champ_select_bundle};
    use crate::meta::fallback::{NoopLcuRuneProvider, build_fallback_meta};
    use crate::meta::types::MetaQuery;
    use crate::mock::MockEngine;
    use crate::state::MockScenarioId;

    let db = builtin_fallback_db();
    let cs = MockEngine::default()
        .load_scenario(MockScenarioId::ChampSelectRanked)
        .champ_select
        .ok_or(CoreError::OfflineCacheUnavailable)?;
    let query = |id, key: &str, opp| MetaQuery {
        patch: String::from("offline"),
        champion_id: id,
        champion_key: String::from(key),
        role: LaneRole::Mid,
        elo: EloBracket::EmeraldPlus,
        opponent_id: opp,
    };
    let local_meta = build_fallback_meta(
        &query(103, "Ahri", Some(238)),
        Some(&db),
        &NoopLcuRuneProvider,
    );
    let opp_meta = build_fallback_meta(&query(238, "Zed", None), Some(&db), &NoopLcuRuneProvider);
    let pool = ChampionPoolConfig {
        mid: vec![String::from("Orianna")],
        ..ChampionPoolConfig::default()
    };

    let ctx = ChampSelectContext {
        db: &db,
        pool: &pool,
        opponent_override: Some("Zed"),
        role_override: None,
        flash_key: FlashKey::D,
    };
    let bundle =
        build_champ_select_bundle(&cs, GameMode::RankedSolo, local_meta, Some(&opp_meta), ctx);
    assert!(bundle.opponent_overridden && bundle.opponent_name == "Zed");
    assert!(
        bundle
            .meta
            .rune_page
            .as_ref()
            .is_some_and(|r| r.matchup_specific)
    );
    assert_eq!(bundle.counters[0].champion_name, "Orianna");
    assert!(bundle.counters[0].in_pool && bundle.aram_modifiers.is_none());

    let aram_ctx = ChampSelectContext {
        opponent_override: None,
        ..ctx
    };
    let aram = build_champ_select_bundle(&cs, GameMode::AramMayhem, bundle.meta, None, aram_ctx);
    assert!(aram.aram_modifiers.is_some());
    Ok(())
}

#[test]
fn builtin_fallback_evaluates_all_mock_ingame_scenarios() -> Result<(), CoreError> {
    use crate::data::builtin::builtin_fallback_db;
    use crate::meta::fallback::{NoopLcuRuneProvider, build_fallback_meta};
    use crate::mock::MockEngine;
    use crate::state::MockScenarioId;

    let db = builtin_fallback_db();
    let mut mock = MockEngine::default();
    for scenario in [
        MockScenarioId::InGameRift,
        MockScenarioId::InGameAram,
        MockScenarioId::InGameMayhem,
    ] {
        let snap = mock.load_scenario(scenario);
        let mode = snap.game_mode.ok_or(CoreError::OfflineCacheUnavailable)?;
        let ig = snap.in_game.ok_or(CoreError::OfflineCacheUnavailable)?;
        let query = meta_query_for_match(&ig, mode, db.patch.clone(), EloBracket::EmeraldPlus, &db);
        let meta = build_fallback_meta(&query, Some(&db), &NoopLcuRuneProvider);
        let decision = evaluate_match(&ig, mode, &db, &meta);
        assert_ne!(decision.itemization.recommended_items.len(), 0);
        assert!(decision.back_basket.is_some());
        assert_ne!(decision.enemy_summoners.len(), 0);
        if scenario == MockScenarioId::InGameMayhem {
            assert!(decision.mayhem_advice.is_some());
        }
    }
    Ok(())
}

#[test]
fn role_resolution_infers_champion_role_without_blind_mid_fallback() {
    use crate::config::ChampionPoolConfig;
    use crate::engine::resolve_lane_role;

    let gnar_profile = ChampionProfile {
        id: 150,
        key: String::from("Gnar"),
        name: String::from("Gnar"),
        archetypes: vec![ChampionArchetype::Fighter, ChampionArchetype::Tank],
        primary_role: None,
        damage_profile: DamageProfile::default(),
        scaling: ScalingCurve::default(),
        aram_modifiers: AramBalanceModifiers::default(),
        base_stats: ChampionBaseStats::default(),
    };
    let (gnar_role, gnar_overridden) = resolve_lane_role(
        GameMode::NormalDraft,
        "FLEX",
        None,
        ("Gnar", Some(&gnar_profile), None),
    );
    assert_eq!(gnar_role, LaneRole::Top);
    assert!(!gnar_overridden);

    let (swapped_role, swapped_overridden) = resolve_lane_role(
        GameMode::RankedSolo,
        "TOP",
        Some(LaneRole::Mid),
        ("Gnar", Some(&gnar_profile), None),
    );
    assert_eq!(swapped_role, LaneRole::Mid);
    assert!(swapped_overridden);

    let pool = ChampionPoolConfig {
        jungle: vec![String::from("Gnar")],
        ..ChampionPoolConfig::default()
    };
    let (pool_role, _) = resolve_lane_role(
        GameMode::NormalDraft,
        "FLEX",
        None,
        ("Gnar", Some(&gnar_profile), Some(&pool)),
    );
    assert_eq!(pool_role, LaneRole::Jungle);

    let meraki_support = ChampionProfile {
        id: 999,
        key: String::from("CustomMage"),
        name: String::from("CustomMage"),
        archetypes: vec![ChampionArchetype::Mage],
        primary_role: Some(LaneRole::Support),
        damage_profile: DamageProfile::default(),
        scaling: ScalingCurve::default(),
        aram_modifiers: AramBalanceModifiers::default(),
        base_stats: ChampionBaseStats::default(),
    };
    let (meraki_role, _) = resolve_lane_role(
        GameMode::NormalDraft,
        "",
        None,
        ("CustomMage", Some(&meraki_support), None),
    );
    assert_eq!(meraki_role, LaneRole::Support);
}

fn ahri_sale(items: &[u32], free_slots: u8, gold: u32) -> Result<Option<SellAdvice>, CoreError> {
    ahri_sale_with(items, (free_slots, gold), None, &ahri_meta())
}

fn ahri_sale_with(
    items: &[u32],
    slots_gold: (u8, u32),
    augment_name: Option<&str>,
    meta: &MetaBuildData,
) -> Result<Option<SellAdvice>, CoreError> {
    let (free_slots, gold) = slots_gold;
    let db = fixture_db()?;
    let players = vec![
        player(("Ahri", "ORDER", "MID"), 16, (5, 5, 5, 60), items, true),
        player(
            ("Zed", "CHAOS", "MID"),
            16,
            (12, 2, 4, 60),
            &[6697, 6692, 3158],
            false,
        ),
    ];
    let mut game = make_in_game("Ahri", 1800, gold, free_slots, players);
    game.mayhem = augment_name.map(|name| MayhemStateSnapshot {
        picked_augments: vec![MayhemAugmentSnapshot {
            id: String::from("upgrade"),
            name: String::from(name),
            tier: String::from("Or"),
            summary: String::new(),
        }],
        offered_augments: Vec::new(),
        rerolls_remaining: 0,
        cards: Vec::new(),
        detection_note: None,
    });
    Ok(evaluate_match(&game, GameMode::NormalDraft, &db, meta)
        .itemization
        .sell_advice)
}

#[test]
fn full_inventory_only_sells_items_that_hurt_the_build() -> Result<(), CoreError> {
    let swap = ahri_sale(&[3118, 4645, 3089, 3157, 3075, 3020], 0, 5000)?
        .ok_or(CoreError::OfflineCacheUnavailable)?;
    let target = swap.replacement.ok_or(CoreError::OfflineCacheUnavailable)?;
    assert_eq!(swap.item_id, 3075);
    assert_eq!(target.missing_gold, 0);
    assert!(target.net_cost > 0);

    let upgraded = ahri_sale_with(
        &[3118, 4645, 3089, 3157, 3075, 3020],
        (0, 5000),
        Some("Cotte épineuse améliorée"),
        &ahri_meta(),
    )?;
    assert_eq!(upgraded, None);

    let mut meta = ahri_meta();
    let slots = &mut meta.slot_priors;
    slots
        .entry(ItemSlot::Slot1)
        .or_default()
        .push(stat(6653, 0.60, 0.01));
    slots
        .entry(ItemSlot::Slot2)
        .or_default()
        .retain(|s| s.item_id != 6653);
    for late in slots.entry(ItemSlot::Slot3).or_default() {
        match late.item_id {
            6653 => *late = stat(6653, 0.40, 0.035),
            3135 => late.raw_win_rate = 0.62,
            _ => {}
        }
    }
    let popular_late = ahri_sale_with(
        &[3118, 4645, 3089, 3157, 6653, 3020],
        (0, 5000),
        None,
        &meta,
    )?;
    assert_eq!(popular_late, None);

    let coherent = ahri_sale(&[3118, 4645, 3089, 3157, 6653, 3020], 0, 5000)?;
    let off_meta = ahri_sale(&[3075, 3071, 3053, 3156, 3089, 3020], 0, 5000)?;
    assert_eq!(coherent, None);
    assert_eq!(off_meta, None);
    Ok(())
}

#[test]
fn starter_is_sold_only_when_its_slot_blocks_the_next_purchase() -> Result<(), CoreError> {
    let full = [3118, 4645, 3020, 1056, 1036, 1018];
    let blocked = ahri_sale(&full, 0, 1300)?.ok_or(CoreError::OfflineCacheUnavailable)?;
    assert_eq!((blocked.item_id, blocked.replacement), (1056, None));
    assert_eq!(ahri_sale(&full, 1, 1300)?, None);
    assert_eq!(ahri_sale(&full, 0, 0)?, None);
    Ok(())
}

#[test]
fn support_quest_slot_is_skipped_when_reading_first_item_stats() -> Result<(), CoreError> {
    let mut db = fixture_db()?;
    let quest = db
        .items
        .get_mut(&3118)
        .ok_or(CoreError::OfflineCacheUnavailable)?;
    quest.exclusivity.push(ExclusivityGroup::Support);
    let meta = build_meta(
        103,
        LaneRole::Support,
        vec![3157],
        &[
            (
                ItemSlot::Slot1,
                vec![stat(3118, 0.5, 0.9), stat(3089, 0.5, 0.1)],
            ),
            (
                ItemSlot::Slot2,
                vec![stat(3157, 0.5, 0.8), stat(3089, 0.5, 0.2)],
            ),
        ],
    );
    let candidates = [3157, 3089].into();
    let evidence = weigh_candidates(&meta, &db, &[3118], &candidates, ItemSlot::Slot1);
    assert!(evidence[&3157].popularity > evidence[&3089].popularity);
    Ok(())
}

fn core_path(items: &[u32], games: u32, wins: u32) -> CorePath {
    CorePath {
        items: items.to_vec(),
        games,
        wins,
    }
}

fn corki_meta() -> MetaBuildData {
    let mut meta = build_meta(
        222,
        LaneRole::Bottom,
        vec![3078, 3004, 6676],
        &[
            (ItemSlot::Boots, vec![stat(3006, 0.53, 0.70)]),
            (
                ItemSlot::Slot1,
                vec![stat(3031, 0.54, 0.55), stat(3078, 0.52, 0.25)],
            ),
            (
                ItemSlot::Slot2,
                vec![stat(3004, 0.53, 0.40), stat(6676, 0.54, 0.30)],
            ),
            (
                ItemSlot::Slot3,
                vec![
                    stat(6673, 0.54, 0.30),
                    stat(3036, 0.53, 0.20),
                    stat(6692, 0.52, 0.20),
                    stat(3053, 0.52, 0.15),
                    stat(3156, 0.52, 0.15),
                ],
            ),
        ],
    );
    meta.core_paths = vec![
        core_path(&[3078, 3004, 6676], 3000, 1650),
        core_path(&[3070, 3031, 6676, 3032], 2500, 1400),
        core_path(&[3004, 3078, 6676], 1500, 800),
        core_path(&[3078, 3042, 6676], 900, 480),
        core_path(&[3031, 6676, 6673], 800, 420),
    ];
    meta
}

fn page_ids(page: &BuildPage) -> Vec<u32> {
    page.items.iter().map(|slot| slot.item.id).collect()
}

#[test]
fn build_pages_collapse_permutations_and_name_distinct_families() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let pages = build_pages(&corki_meta(), &db, GameMap::SummonersRift);
    assert_eq!(pages.len(), 2);
    let sorts = pages.iter().find(|p| p.name == "SORTS AD");
    let crit = pages.iter().find(|p| p.name == "CRITIQUE");
    assert_eq!(
        sorts.map(|p| (p.id.as_str(), p.games)),
        Some(("3078-3004-6676", 5400))
    );
    assert_eq!(
        crit.map(|p| (p.id.as_str(), p.games)),
        Some(("3031-6676-3032", 3300))
    );

    for page in &pages {
        let ids = page_ids(page);
        assert_eq!(ids.len(), 5);
        assert_eq!(ids.iter().collect::<BTreeSet<_>>().len(), 5);
        assert!(!ids.contains(&3070) && !ids.contains(&3042));
        for (idx, id) in ids.iter().enumerate() {
            assert!(
                db.can_purchase_item(*id, &ids[..idx], GameMap::SummonersRift)
                    .is_ok()
            );
        }
        let alternatives: Vec<u32> = page
            .items
            .iter()
            .flat_map(|slot| slot.alternatives.iter().map(|alt| alt.item.id))
            .collect();
        assert_eq!(
            alternatives.iter().collect::<BTreeSet<_>>().len(),
            alternatives.len()
        );
        assert!(alternatives.iter().all(|id| !ids.contains(id)));
    }
    let crit_id = crit.map(|p| p.id.as_str());
    assert_eq!(
        active_page(&pages, None, &[3031, 3032]).map(|p| p.page.id.as_str()),
        crit_id
    );
    assert_eq!(
        active_page(&pages, Some("inconnu"), &[3031]).map(|p| p.page.id.as_str()),
        crit_id
    );
    Ok(())
}

fn jinx_alone(items: &[u32]) -> InGameState {
    let players = vec![
        player(("Jinx", "ORDER", "BOTTOM"), 9, (1, 1, 1, 80), items, true),
        player(("Ahri", "CHAOS", "MID"), 9, (1, 1, 1, 80), &[], false),
    ];
    make_in_game("Jinx", 600, 500, 4, players)
}

#[test]
fn engine_follows_the_selected_page_even_when_another_item_is_more_popular() -> Result<(), CoreError>
{
    let db = fixture_db()?;
    let meta = trinity_meta();
    let game = jinx_alone(&[]);
    let threat = compute_enemy_threat(&game, &db, GameMap::SummonersRift);
    let plain = recommend_items(
        &ItemizationContext {
            in_game: &game,
            map: GameMap::SummonersRift,
            threat: &threat,
            allies: &AllyProfile::default(),
            combat: None,
            lane_diff: 0,
            meta: &meta,
            page: None,
        },
        &db,
    );
    assert_eq!(
        plain.recommended_items.first().map(|r| r.item_id),
        Some(3031)
    );
    let decision = evaluate_match_for_target(
        &game,
        GameMode::RankedSolo,
        &db,
        &meta,
        BuildSelection {
            page_id: Some("3078-3004-6676"),
            target_item_id: None,
        },
    );
    let first = decision.itemization.recommended_items.first();
    assert_eq!(first.map(|r| r.item_id), Some(3078));
    assert_eq!(
        first.map(|r| r.short_reason.as_str()),
        Some("Suite du build SORTS AD")
    );
    assert_eq!(
        decision
            .itemization
            .planned_item
            .as_ref()
            .map(|p| p.item_id),
        Some(3078)
    );
    assert_eq!(decision.target_item_id, Some(3078));
    assert_eq!(decision.active_page_id.as_deref(), Some("3078-3004-6676"));
    Ok(())
}

fn trinity_meta() -> MetaBuildData {
    let mut meta = corki_meta();
    meta.core_paths = vec![
        core_path(&[3031, 6676, 3032], 6000, 3300),
        core_path(&[3078, 3004, 6676], 1500, 800),
    ];
    meta
}

#[test]
fn inferred_page_ranks_by_engine_and_only_nudges_the_list() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let meta = trinity_meta();
    let game = jinx_alone(&[]);
    let threat = compute_enemy_threat(&game, &db, GameMap::SummonersRift);
    let plain = recommend_items(
        &ItemizationContext {
            in_game: &game,
            map: GameMap::SummonersRift,
            threat: &threat,
            allies: &AllyProfile::default(),
            combat: None,
            lane_diff: 0,
            meta: &meta,
            page: None,
        },
        &db,
    );
    let plain_first = plain.recommended_items.first().map(|r| r.item_id);
    assert_eq!(plain_first, Some(3031));
    let inferred = evaluate_match_for_target(
        &game,
        GameMode::RankedSolo,
        &db,
        &meta,
        BuildSelection::default(),
    );
    assert_eq!(
        inferred.build_pages.first().map(|p| p.items[0].item.id),
        plain_first
    );
    let drifting = evaluate_match_for_target(
        &jinx_alone(&[3078]),
        GameMode::RankedSolo,
        &db,
        &meta,
        BuildSelection::default(),
    );
    assert_eq!(drifting.active_page_id.as_deref(), Some("3078-3004-6676"));
    let owned_game = jinx_alone(&[3078]);
    let owned_threat = compute_enemy_threat(&owned_game, &db, GameMap::SummonersRift);
    let plain_owned = recommend_items(
        &ItemizationContext {
            in_game: &owned_game,
            map: GameMap::SummonersRift,
            threat: &owned_threat,
            allies: &AllyProfile::default(),
            combat: None,
            lane_diff: 0,
            meta: &meta,
            page: None,
        },
        &db,
    );
    let first_id = |advice: &crate::engine::items::ItemizationAdvice| {
        advice.recommended_items.first().map(|r| r.item_id)
    };
    assert_eq!(first_id(&drifting.itemization), first_id(&plain_owned));

    Ok(())
}

#[test]
fn strong_threat_can_still_beat_the_next_page_item_late() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let mut meta = jinx_meta();
    meta.core_paths = vec![core_path(&[3032, 3031, 6673], 5000, 2600)];
    let decision = evaluate_match_for_target(
        &jinx_vs_healers_and_suppression(),
        GameMode::RankedSolo,
        &db,
        &meta,
        BuildSelection {
            page_id: Some("3032-3031-6673"),
            target_item_id: None,
        },
    );
    assert_eq!(
        decision
            .itemization
            .planned_item
            .as_ref()
            .map(|p| p.item_id),
        Some(6673)
    );
    assert!(matches!(
        decision
            .itemization
            .recommended_items
            .first()
            .map(|r| r.item_id),
        Some(3033 | 3036)
    ));
    Ok(())
}

#[test]
fn shared_component_of_an_off_page_item_does_not_hijack_the_list() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let mut meta = corki_meta();
    meta.source = MetaSource::LocalPreset;
    meta.slot_priors.clear();
    meta.core_paths = vec![core_path(&[6676, 3036, 6673], 4000, 2200)];
    let pages = build_pages(&meta, &db, GameMap::SummonersRift);
    let game = jinx_alone(&[3155]);
    let threat = compute_enemy_threat(&game, &db, GameMap::SummonersRift);
    let advise = |page| {
        recommend_items(
            &ItemizationContext {
                in_game: &game,
                map: GameMap::SummonersRift,
                threat: &threat,
                allies: &AllyProfile::default(),
                combat: None,
                lane_diff: 0,
                meta: &meta,
                page,
            },
            &db,
        )
        .recommended_items
        .first()
        .map(|r| r.item_id)
    };
    assert_ne!(advise(None), Some(6676));
    let explicit = pages.first().map(|page| ActivePage {
        page,
        explicit: true,
    });
    assert_eq!(advise(explicit), Some(6676));
    Ok(())
}

#[test]
fn page_survives_a_meta_refresh_and_a_bought_alternative_fills_its_slot() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let meta = trinity_meta();
    let mut pages = build_pages(&meta, &db, GameMap::SummonersRift);
    assert_eq!(
        find_page(&pages, "3078-3004-3031").map(|page| page.id.as_str()),
        Some("3078-3004-6676")
    );
    pages.retain(|page| page.id == "3078-3004-6676");
    let Some(first) = pages.first_mut().and_then(|page| page.items.first_mut()) else {
        return Err(CoreError::InvalidItemSet {
            reason: String::from("page absente"),
        });
    };
    first.alternatives = vec![PageAlternative {
        item: ResolvedItemRef {
            id: 3031,
            name: String::new(),
            total_gold: 0,
        },
        reason: String::new(),
    }];
    let game = jinx_alone(&[3031]);
    let threat = compute_enemy_threat(&game, &db, GameMap::SummonersRift);
    let advice = recommend_items(
        &ItemizationContext {
            in_game: &game,
            map: GameMap::SummonersRift,
            threat: &threat,
            allies: &AllyProfile::default(),
            combat: None,
            lane_diff: 0,
            meta: &meta,
            page: pages.first().map(|page| ActivePage {
                page,
                explicit: true,
            }),
        },
        &db,
    );
    assert_eq!(advice.planned_item.map(|p| p.item_id), Some(3004));
    Ok(())
}

#[test]
fn shop_import_writes_one_item_set_per_page_with_the_chosen_page_first() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let meta = corki_meta();
    let cs = ChampSelectState {
        local_champion: String::from("Corki"),
        local_champion_id: 42,
        assigned_role: String::from("MID"),
        detected_opponent: String::new(),
        detected_opponent_id: None,
        rune_page_name: String::new(),
        runes_imported: false,
        item_set_name: String::new(),
        item_set_imported: false,
        allies: Vec::new(),
        enemies: Vec::new(),
        bans: Vec::new(),
        ..ChampSelectState::default()
    };
    for (page_id, expected) in [
        ("3078-3004-6676", ["Scio • SORTS AD", "Scio • CRITIQUE"]),
        ("3031-6676-3032", ["Scio • CRITIQUE", "Scio • SORTS AD"]),
    ] {
        let sets = build_scio_item_sets(&ItemSetBuildInput {
            cs: &cs,
            mode: GameMode::RankedSolo,
            meta: &meta,
            page_id: Some(page_id),
            db: &db,
        })?;
        let titles: Vec<&str> = sets.iter().map(|set| set.title.as_str()).collect();
        assert_eq!(titles, expected);
        assert_eq!(
            sets.iter().map(|set| set.sortrank).collect::<Vec<_>>(),
            [1, 0]
        );
        let uids: BTreeSet<&str> = sets.iter().map(|set| set.uid.as_str()).collect();
        assert_eq!(uids.len(), 2);
        let first_block: Vec<&str> = sets
            .first()
            .and_then(|set| {
                set.blocks
                    .iter()
                    .find(|b| b.block_type.starts_with("Build complet"))
            })
            .map_or_default(|block| block.items.iter().map(|item| item.id.as_str()).collect());
        let wanted: Vec<&str> = page_id.split('-').collect();
        assert!(wanted.iter().all(|id| first_block.contains(id)));
    }
    Ok(())
}

#[test]
fn page_starters_reject_off_build_components_and_match_each_build_family() -> Result<(), CoreError>
{
    let db = fixture_db()?;
    let mut meta = build_meta(
        54,
        LaneRole::Aram,
        vec![3068, 3075, 3065],
        &[
            (
                ItemSlot::Slot1,
                vec![stat(3068, 0.56, 0.38), stat(3118, 0.49, 0.52)],
            ),
            (
                ItemSlot::Slot2,
                vec![stat(3075, 0.56, 0.35), stat(4645, 0.50, 0.45)],
            ),
            (
                ItemSlot::Slot3,
                vec![stat(3065, 0.57, 0.30), stat(3157, 0.51, 0.35)],
            ),
        ],
    );
    meta.core_paths = vec![
        CorePath {
            items: vec![3068, 3075, 3065],
            games: 1200,
            wins: 680,
        },
        CorePath {
            items: vec![3118, 4645, 3157],
            games: 2000,
            wins: 980,
        },
    ];
    meta.starter_items = vec![3802, 2003];
    meta.starter_options = vec![
        vec![1028, 1028, 1028, 1028],
        vec![3802, 2003],
        vec![2051, 2003],
    ];
    let starter_ids = |pages: &[BuildPage], first: u32| -> Vec<u32> {
        pages
            .iter()
            .find(|p| p.items.first().is_some_and(|s| s.item.id == first))
            .map_or_default(|p| p.starter_items.iter().map(|i| i.id).collect())
    };

    let pages = build_pages(&meta, &db, GameMap::HowlingAbyss);
    assert_eq!(starter_ids(&pages, 3068), vec![2051, 2003]);
    assert_eq!(starter_ids(&pages, 3118), vec![3802, 2003]);

    meta.starter_options.clear();
    let fallback_pages = build_pages(&meta, &db, GameMap::HowlingAbyss);
    assert_eq!(starter_ids(&fallback_pages, 3068), vec![1028]);
    Ok(())
}

fn test_mr_item(id: u32, name: &str, tier: ItemTier, total: u32, from: &[u32]) -> ItemEntry {
    ItemEntry {
        id,
        name: String::from(name),
        tier,
        gold: ItemGold {
            base: total,
            total,
            sell: total * 7 / 10,
            purchasable: true,
        },
        maps: MapMask {
            summoners_rift: true,
            howling_abyss: true,
        },
        from: from.to_vec(),
        into: Vec::new(),
        stats: NormalizedStats {
            hp: if tier == ItemTier::Legendary {
                400.0
            } else {
                0.0
            },
            mr: 60.0,
            ..NormalizedStats::default()
        },
        exclusivity: Vec::new(),
        tags: Vec::new(),
        passive_summary: String::new(),
        component_spike_score: 0.6,
        sheet: ItemSheet::default(),
    }
}

#[test]
fn shared_epic_component_keeps_higher_scored_target_over_cheaper_sibling() -> Result<(), CoreError>
{
    let mut db = fixture_db()?;
    let _ = db.items.insert(
        1057,
        test_mr_item(1057, "Négatron", ItemTier::Epic, 850, &[]),
    );
    let _ = db.items.insert(
        2504,
        test_mr_item(2504, "Rookern", ItemTier::Legendary, 2900, &[1057]),
    );
    let _ = db.items.insert(
        4401,
        test_mr_item(4401, "Force", ItemTier::Legendary, 2800, &[1057]),
    );
    let meta = build_meta(
        54,
        LaneRole::Aram,
        vec![3068, 2504, 3075],
        &[
            (ItemSlot::Slot1, vec![stat(3068, 0.55, 0.50)]),
            (
                ItemSlot::Slot2,
                vec![stat(2504, 0.56, 0.30), stat(4401, 0.51, 0.08)],
            ),
        ],
    );
    let players = vec![
        player(
            ("Ahri", "ORDER", "MID"),
            11,
            (2, 1, 5, 30),
            &[3068, 1057],
            true,
        ),
        player(
            ("Syndra", "CHAOS", "MID"),
            11,
            (5, 1, 3, 50),
            &[6655, 4645],
            false,
        ),
    ];
    let decision = evaluate_match(
        &make_in_game("Ahri", 800, 500, 3, players),
        GameMode::Aram,
        &db,
        &meta,
    );
    assert_eq!(
        decision
            .itemization
            .recommended_items
            .first()
            .map(|r| r.item_id),
        Some(2504)
    );
    Ok(())
}

fn basket_of(items: &[(u32, PurchaseKind)]) -> BackBasket {
    BackBasket {
        target_item_id: 3078,
        target_name: String::new(),
        starting_gold: 0,
        spent_gold: 0,
        remaining_gold: 0,
        free_slots_before: 3,
        free_slots_after: 3,
        items: items
            .iter()
            .map(|&(item_id, kind)| BasketItem {
                item_id,
                name: format!("Objet {item_id}"),
                cost: 0,
                kind,
                slot_delta: 0,
                reason: String::new(),
            })
            .collect(),
    }
}

fn tempo_game(seconds: u32) -> InGameState {
    let mut game = jinx_alone(&[]);
    game.at_fountain = false;
    game.objectives = vec![
        ObjectiveTimerSnapshot {
            name: String::from("Baron Nashor"),
            seconds_until_spawn: 0,
            status: String::from("Disponible"),
        },
        ObjectiveTimerSnapshot {
            name: String::from("Dragon infernal (1-0)"),
            seconds_until_spawn: seconds,
            status: String::from("Respawn"),
        },
    ];
    game
}

#[test]
fn back_window_needs_a_reachable_objective_and_something_to_buy() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let rift = GameMap::SummonersRift;
    let finished = basket_of(&[(3078, PurchaseKind::ItemCompletion)]);
    let window = compute_back_window(&tempo_game(55), rift, Some(&finished), &db);
    assert_eq!(
        window.map(|w| (w.item_id, w.objective, w.seconds)),
        Some((3078, String::from("Dragon infernal"), 55))
    );

    let components = basket_of(&[
        (1026, PurchaseKind::BasicComponent),
        (1038, PurchaseKind::EpicComponent),
    ]);
    let pick = compute_back_window(&tempo_game(40), rift, Some(&components), &db);
    assert_eq!(pick.map(|w| w.item_id), Some(1038));

    let weak = basket_of(&[(1026, PurchaseKind::BasicComponent)]);
    assert!(compute_back_window(&tempo_game(55), rift, Some(&weak), &db).is_none());
    assert!(compute_back_window(&tempo_game(55), rift, Some(&basket_of(&[])), &db).is_none());

    for seconds in [29, 70] {
        assert!(compute_back_window(&tempo_game(seconds), rift, Some(&finished), &db).is_none());
    }
    assert!(compute_back_window(&tempo_game(30), rift, Some(&finished), &db).is_some());

    let mut at_fountain = tempo_game(55);
    at_fountain.at_fountain = true;
    let mut dead = tempo_game(55);
    dead.is_dead = true;
    for game in [&at_fountain, &dead] {
        assert!(compute_back_window(game, rift, Some(&finished), &db).is_none());
    }
    let aram = compute_back_window(&tempo_game(55), GameMap::HowlingAbyss, Some(&finished), &db);
    assert!(aram.is_none());
    Ok(())
}

fn skill_keys(raw: &str) -> Vec<SkillKey> {
    raw.chars()
        .filter_map(|c| SkillKey::parse(&c.to_string()))
        .collect()
}

fn ranks(q: u8, w: u8, e: u8, r: u8) -> SkillRanks {
    SkillRanks { q, w, e, r }
}

#[test]
fn skill_badge_follows_order_deviation_and_free_ultimates() {
    let order = skill_keys("QWEQQRQWQWRWWEEREE");
    let pick = |champ: &str, level: u8, owned: SkillRanks| {
        next_skill(champ, level, owned, &order, &skill_keys("QEW"))
    };
    assert_eq!(pick("Ahri", 3, ranks(1, 1, 0, 0)), Some(SkillKey::E));
    assert_eq!(pick("Ahri", 4, ranks(0, 2, 1, 0)), Some(SkillKey::Q));
    assert_eq!(pick("Ahri", 3, ranks(1, 1, 1, 0)), None);
    assert_eq!(pick("Aphelios", 3, ranks(1, 1, 0, 0)), None);
    assert_eq!(pick("Ahri", 6, ranks(3, 1, 1, 1)), None);
    assert_eq!(pick("Karma", 6, ranks(3, 1, 1, 1)), Some(SkillKey::R));
    assert_eq!(pick("Karma", 5, ranks(2, 1, 1, 1)), Some(SkillKey::Q));
}

#[test]
fn upcoming_skills_follow_actual_ranks_then_priority() {
    let steps = upcoming_skills(
        "Ahri",
        11,
        ranks(5, 1, 2, 2),
        &skill_keys("QWEQQRQEQER"),
        &skill_keys("QEW"),
    );
    let keys: Vec<SkillKey> = steps.iter().map(|s| s.key).collect();
    assert_eq!(keys, skill_keys("EEEWWRW"));
    assert_eq!(steps.first().map(|s| s.level), Some(11));
    assert_eq!(steps.last().map(|s| s.level), Some(17));
}

#[test]
fn skill_badge_falls_back_to_priority_once_the_order_is_exhausted() {
    let priority = skill_keys("QEW");
    assert_eq!(
        next_skill("Ahri", 3, ranks(1, 0, 1, 0), &[], &priority),
        Some(SkillKey::W)
    );
    assert_eq!(
        next_skill("Ahri", 6, ranks(3, 1, 1, 0), &[], &priority),
        Some(SkillKey::R)
    );
    let fifteen_levels = skill_keys("QWEQQRQEQEREEWW");
    assert_eq!(
        next_skill("Ahri", 16, ranks(5, 3, 5, 2), &fifteen_levels, &priority),
        Some(SkillKey::R)
    );
    assert_eq!(
        next_skill("Ahri", 20, ranks(5, 4, 5, 3), &fifteen_levels, &priority),
        Some(SkillKey::W)
    );
    assert_eq!(
        next_skill("Ahri", 20, ranks(5, 5, 5, 3), &fifteen_levels, &priority),
        None
    );
    assert_eq!(
        next_skill("Jayce", 4, ranks(1, 1, 1, 1), &[], &priority),
        None
    );
    assert_eq!(
        next_skill("Udyr", 4, ranks(1, 1, 1, 0), &[], &priority),
        None
    );
}

fn live_stats() -> ChampionStatsSnapshot {
    ChampionStatsSnapshot {
        attack_damage: 180.0,
        ability_power: 180.0,
        attack_speed: 1.4,
        crit_chance: 0.5,
        crit_damage: 1.75,
        ability_haste: 20.0,
        max_health: 2000.0,
        armor: 70.0,
        magic_resist: 45.0,
        lethality: 0.0,
        armor_pen_pct: 0.0,
        magic_pen_flat: 0.0,
        magic_pen_pct: 0.0,
    }
}

fn recommended_rank(decision: &MatchDecision, item_id: u32) -> Option<usize> {
    decision
        .itemization
        .recommended_items
        .iter()
        .position(|r| r.item_id == item_id)
}

#[test]
fn anti_heal_loses_priority_once_the_team_already_applies_it() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let mut game = jinx_vs_healers_and_suppression();
    let before = evaluate_match(&game, GameMode::RankedSolo, &db, &jinx_meta());
    game.players.push(player(
        ("Ahri", "ORDER", "MID"),
        13,
        (2, 2, 2, 150),
        &[3916],
        false,
    ));
    game.players.push(player(
        ("Renekton", "ORDER", "TOP"),
        13,
        (2, 2, 2, 150),
        &[3123],
        false,
    ));
    let after = evaluate_match(&game, GameMode::RankedSolo, &db, &jinx_meta());
    let sitting = |decision: &MatchDecision| {
        decision
            .itemization
            .sitting_components
            .iter()
            .find(|s| s.kind == SittingComponentKind::AntiHeal)
            .map_or(0.0, |s| s.priority)
    };

    assert_eq!(recommended_rank(&before, 3033), Some(0));
    assert!(recommended_rank(&after, 3033).is_some_and(|rank| rank > 0));
    assert!(sitting(&before) >= 0.80);
    assert!(sitting(&after) < 0.60);
    Ok(())
}

fn support_advice(
    db: &PatchDatabase,
    meta: &MetaBuildData,
    carry: Option<(&str, DamageProfile, bool)>,
    hard_cc: f32,
) -> Vec<(u32, String)> {
    let game = make_in_game(
        "Soraka",
        900,
        1000,
        4,
        vec![
            player(("Soraka", "ORDER", "UTILITY"), 9, (0, 1, 8, 20), &[], true),
            player(("Ahri", "CHAOS", "MID"), 9, (1, 1, 1, 80), &[], false),
        ],
    );
    let allies = AllyProfile {
        carry: carry.map(|(champion, damage_profile, is_auto_attacker)| AllyCarry {
            champion: String::from(champion),
            threat_score: 0.8,
            damage_profile,
            is_auto_attacker,
        }),
        ..AllyProfile::default()
    };
    let threat = EnemyThreatProfile {
        hard_cc,
        ..EnemyThreatProfile::default()
    };
    recommend_items(
        &ItemizationContext {
            in_game: &game,
            map: GameMap::SummonersRift,
            threat: &threat,
            allies: &allies,
            combat: None,
            lane_diff: 0,
            meta,
            page: None,
        },
        db,
    )
    .recommended_items
    .into_iter()
    .map(|r| (r.item_id, r.short_reason))
    .collect()
}

const ATTACK_DAMAGE: DamageProfile = DamageProfile {
    physical: 0.95,
    magic: 0.05,
    true_dmg: 0.0,
};
const MAGIC_DAMAGE: DamageProfile = DamageProfile {
    physical: 0.05,
    magic: 0.95,
    true_dmg: 0.0,
};

fn support_db() -> Result<PatchDatabase, CoreError> {
    let sem = ItemSemantics::embedded()?;
    let mut db = fixture_db()?;
    let template = db
        .item(3165)
        .cloned()
        .ok_or(CoreError::OfflineCacheUnavailable)?;
    for id in [3504, 6616, 3222, 3109] {
        let _ = db.items.insert(
            id,
            ItemEntry {
                id,
                from: Vec::new(),
                tags: sem.tags_for(id),
                exclusivity: Vec::new(),
                ..template.clone()
            },
        );
    }
    Ok(db)
}

fn support_meta(ids: &[u32]) -> MetaBuildData {
    build_meta(
        16,
        LaneRole::Support,
        ids.to_vec(),
        &[(
            ItemSlot::Slot1,
            ids.iter().map(|&id| stat(id, 0.5, 0.25)).collect(),
        )],
    )
}

#[test]
fn support_items_follow_the_fed_carry() -> Result<(), CoreError> {
    let db = support_db()?;
    let enchanter = support_meta(&[3504, 6616]);
    let guardian = support_meta(&[3165, 3222, 3109]);
    let jinx = Some(("Jinx", ATTACK_DAMAGE, true));
    let ahri = Some(("Ahri", MAGIC_DAMAGE, false));
    let first = |meta: &MetaBuildData, carry, hard_cc| {
        support_advice(&db, meta, carry, hard_cc).into_iter().next()
    };

    for (meta, carry, hard_cc, expected) in [
        (&enchanter, jinx, 0.0, (3504, "Renforce Jinx")),
        (&enchanter, ahri, 0.0, (6616, "Renforce Ahri")),
        (&guardian, jinx, 0.3, (3109, "Protège Jinx")),
        (&guardian, jinx, 1.0, (3222, "Purge Jinx")),
    ] {
        assert_eq!(
            first(meta, carry, hard_cc),
            Some((expected.0, String::from(expected.1)))
        );
    }
    assert!(
        support_advice(&db, &guardian, None, 1.0)
            .iter()
            .all(|(_, reason)| !reason.contains("Protège") && !reason.contains("Purge"))
    );
    Ok(())
}

#[test]
fn real_resistances_settle_close_penetration_choices() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let mut meta = build_meta(
        103,
        LaneRole::Mid,
        vec![3118, 3135, 4645],
        &[(
            ItemSlot::Slot3,
            vec![stat(3135, 0.53, 0.30), stat(4645, 0.53, 0.30)],
        )],
    );
    meta.source = MetaSource::LocalPreset;
    let decide = |enemy: (&str, &[u32])| {
        let mut game = make_in_game(
            "Ahri",
            1500,
            3000,
            3,
            vec![
                player(
                    ("Ahri", "ORDER", "MID"),
                    14,
                    (3, 3, 3, 180),
                    &[3118, 3157],
                    true,
                ),
                player(
                    (enemy.0, "CHAOS", "TOP"),
                    14,
                    (3, 3, 3, 180),
                    enemy.1,
                    false,
                ),
            ],
        );
        game.champion_stats = Some(live_stats());
        evaluate_match(&game, GameMode::RankedSolo, &db, &meta)
    };
    let against_tank = decide(("Dr. Mundo", &[3065, 4401]));
    let against_squishy = decide(("Jinx", &[]));

    assert!(recommended_rank(&against_tank, 3135) < recommended_rank(&against_tank, 4645));
    assert!(recommended_rank(&against_squishy, 4645) < recommended_rank(&against_squishy, 3135));
    assert!(
        against_tank
            .itemization
            .combat_summary
            .is_some_and(|s| s.contains("% DPS vs tanks"))
    );
    Ok(())
}

pub(super) fn kayle_aram_meta() -> MetaBuildData {
    let late = vec![
        stat(3089, 0.560, 0.25),
        stat(2510, 0.545, 0.18),
        stat(3157, 0.540, 0.16),
        stat(6672, 0.525, 0.08),
    ];
    let mut meta = build_meta(
        10,
        LaneRole::AramMayhem,
        vec![3115, 3089, 4645],
        &[
            (
                ItemSlot::Boots,
                vec![stat(3006, 0.525, 0.55), stat(3020, 0.530, 0.35)],
            ),
            (
                ItemSlot::Slot1,
                vec![
                    stat(3115, 0.540, 0.55),
                    stat(3153, 0.525, 0.20),
                    stat(6672, 0.520, 0.15),
                ],
            ),
            (
                ItemSlot::Slot2,
                vec![
                    stat(3089, 0.555, 0.35),
                    stat(2510, 0.545, 0.25),
                    stat(3124, 0.530, 0.20),
                    stat(6672, 0.520, 0.12),
                ],
            ),
            (
                ItemSlot::Slot3,
                vec![
                    stat(4645, 0.550, 0.28),
                    stat(3157, 0.540, 0.18),
                    stat(2510, 0.540, 0.16),
                    stat(3302, 0.535, 0.12),
                    stat(3091, 0.530, 0.10),
                ],
            ),
            (ItemSlot::Slot4, late.clone()),
            (ItemSlot::Slot5, late),
        ],
    );
    meta.core_paths = vec![
        core_path(&[3115, 3089, 4645], 6000, 3300),
        core_path(&[3153, 3124, 3302], 1800, 960),
    ];
    meta
}

pub(super) fn kayle_crit_enemies() -> Vec<PlayerSnapshot> {
    vec![
        player(
            ("Garen", "CHAOS", "NONE"),
            21,
            (22, 12, 9, 60),
            &[3006, 3046, 6676, 3031, 3036, 1038],
            false,
        ),
        player(
            ("Jarvan IV", "CHAOS", "NONE"),
            21,
            (10, 11, 28, 55),
            &[6697, 3068, 6692, 6676, 3031],
            false,
        ),
        player(
            ("Tryndamere", "CHAOS", "NONE"),
            20,
            (6, 8, 29, 50),
            &[3006, 3153, 3031, 3033, 1037],
            false,
        ),
        player(
            ("Nilah", "CHAOS", "NONE"),
            21,
            (6, 10, 20, 50),
            &[6676, 3006, 3031, 1037],
            false,
        ),
        player(
            ("Zoé", "CHAOS", "NONE"),
            21,
            (1, 9, 26, 45),
            &[6655, 4645, 3020],
            false,
        ),
    ]
}

#[test]
fn slot5_onhit_kayle_pivots_to_randuin_and_jaksho_over_dusk_and_kraken_vs_crit_ad()
-> Result<(), CoreError> {
    let db = fixture_db()?;
    let meta = kayle_aram_meta();
    let mut players = vec![player(
        ("Kayle", "ORDER", "NONE"),
        21,
        (12, 8, 30, 80),
        &[3006, 3153, 3124, 3091, 3302, 1028],
        true,
    )];
    players.extend(kayle_crit_enemies());
    let game = make_in_game("Kayle", 1100, 2400, 0, players.clone());
    let decision = evaluate_match_for_target(
        &game,
        GameMode::AramMayhem,
        &db,
        &meta,
        BuildSelection::default(),
    );
    let ids: Vec<u32> = decision
        .itemization
        .recommended_items
        .iter()
        .map(|r| r.item_id)
        .collect();
    assert_eq!(ids.first(), Some(&3143));
    let rank = |id: u32| ids.iter().position(|&item| item == id);
    let jaksho = rank(6665).ok_or(CoreError::OfflineCacheUnavailable)?;
    assert!(rank(2510).is_none_or(|dusk| jaksho < dusk));
    assert!(rank(6672).is_none_or(|kraken| jaksho < kraken));

    let _ = players[0].items.pop();
    players[0].items.push(ItemSnapshot {
        id: 3143,
        name: String::new(),
        total_gold: 0,
    });
    let full = make_in_game("Kayle", 1200, 3500, 0, players);
    let full_decision = evaluate_match(&full, GameMode::AramMayhem, &db, &meta);
    assert_eq!(full_decision.itemization.sell_advice, None);
    Ok(())
}

#[test]
fn slot5_onhit_kayle_picks_jaksho_vs_mixed_burst_and_ap_kayle_keeps_zhonya() -> Result<(), CoreError>
{
    let db = fixture_db()?;
    let meta = kayle_aram_meta();
    let mixed = vec![
        player(
            ("Zed", "CHAOS", "MID"),
            18,
            (12, 3, 5, 220),
            &[6697, 6692, 3158],
            false,
        ),
        player(
            ("Syndra", "CHAOS", "MID"),
            18,
            (11, 3, 6, 210),
            &[6655, 4645, 3089, 3020],
            false,
        ),
        player(
            ("Renekton", "CHAOS", "TOP"),
            18,
            (8, 4, 8, 200),
            &[6692, 3071, 3053, 3047],
            false,
        ),
    ];
    let first_rec = |items: &[u32], free_slots: u8| {
        let mut players = vec![player(
            ("Kayle", "ORDER", "TOP"),
            18,
            (9, 4, 10, 240),
            items,
            true,
        )];
        players.extend(mixed.clone());
        evaluate_match(
            &make_in_game("Kayle", 1900, 2600, free_slots, players),
            GameMode::RankedSolo,
            &db,
            &meta,
        )
        .itemization
        .recommended_items
        .first()
        .map(|r| r.item_id)
    };
    assert_eq!(
        first_rec(&[3006, 3153, 3124, 3091, 3302, 1028], 0),
        Some(6665)
    );
    assert_eq!(first_rec(&[3020, 3115, 3089, 4645, 2510], 1), Some(3157));
    Ok(())
}

#[test]
fn slot5_build_coherence_keeps_onhit_offense_ahead_of_pure_ap() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let meta = kayle_aram_meta();
    let calm = vec![
        player(
            ("Kayle", "ORDER", "TOP"),
            18,
            (8, 2, 8, 250),
            &[3006, 3153, 3124, 3091, 3302],
            true,
        ),
        player(
            ("Dr. Mundo", "CHAOS", "TOP"),
            18,
            (3, 5, 4, 210),
            &[3084, 3083],
            false,
        ),
    ];
    let calm_ids: Vec<u32> = evaluate_match(
        &make_in_game("Kayle", 1900, 2600, 1, calm),
        GameMode::RankedSolo,
        &db,
        &meta,
    )
    .itemization
    .recommended_items
    .iter()
    .map(|r| r.item_id)
    .collect();
    let kraken_pos = calm_ids
        .iter()
        .position(|&id| id == 6672)
        .ok_or(CoreError::OfflineCacheUnavailable)?;
    let rabadon_pos = calm_ids
        .iter()
        .position(|&id| id == 3089)
        .ok_or(CoreError::OfflineCacheUnavailable)?;
    assert!(kraken_pos < rabadon_pos);
    Ok(())
}

#[test]
fn slot5_carry_without_mr_injects_kaenic_against_heavy_ap() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let mut full_ap = vec![player(
        ("Jinx", "ORDER", "BOTTOM"),
        18,
        (8, 4, 7, 260),
        &[3006, 3032, 3031, 3036, 6676],
        true,
    )];
    full_ap.extend(heavy_ap_enemies());
    let vs_ap = evaluate_match(
        &make_in_game("Jinx", 2000, 2900, 1, full_ap),
        GameMode::RankedSolo,
        &db,
        &jinx_meta(),
    );
    let ids: Vec<u32> = vs_ap
        .itemization
        .recommended_items
        .iter()
        .map(|r| r.item_id)
        .collect();
    assert!(ids.contains(&2504));
    assert!(!ids.contains(&6665));
    Ok(())
}

pub(super) fn heavy_ap_enemies() -> Vec<PlayerSnapshot> {
    vec![
        player(
            ("Syndra", "CHAOS", "MID"),
            18,
            (12, 2, 6, 220),
            &[6655, 4645, 3089, 3020],
            false,
        ),
        player(
            ("Vladimir", "CHAOS", "TOP"),
            18,
            (10, 2, 5, 210),
            &[4645, 3089, 3157, 3020],
            false,
        ),
        player(
            ("Ahri", "CHAOS", "UTILITY"),
            17,
            (8, 3, 12, 160),
            &[3118, 4645, 3020],
            false,
        ),
    ]
}

pub(super) fn zed_meta() -> MetaBuildData {
    let late = vec![
        stat(6694, 0.540, 0.24),
        stat(3814, 0.535, 0.20),
        stat(6333, 0.545, 0.16),
        stat(3026, 0.540, 0.14),
        stat(3156, 0.535, 0.12),
    ];
    build_meta(
        238,
        LaneRole::Mid,
        vec![6697, 6692, 6694],
        &[
            (ItemSlot::Boots, vec![stat(3158, 0.530, 0.65)]),
            (ItemSlot::Slot1, vec![stat(6697, 0.535, 0.50)]),
            (ItemSlot::Slot2, vec![stat(6692, 0.535, 0.45)]),
            (ItemSlot::Slot3, late.clone()),
            (ItemSlot::Slot4, late.clone()),
            (ItemSlot::Slot5, late),
        ],
    )
}

#[test]
fn slot5_ap_mage_never_gets_pure_tank_items_over_zhonya_or_banshee() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let meta = ahri_meta();
    let rec_ids = |ahri_items: &[u32], enemies: Vec<PlayerSnapshot>| -> Vec<u32> {
        let mut players = vec![player(
            ("Ahri", "ORDER", "MID"),
            18,
            (9, 4, 10, 250),
            ahri_items,
            true,
        )];
        players.extend(enemies);
        evaluate_match(
            &make_in_game("Ahri", 2000, 3200, 1, players),
            GameMode::RankedSolo,
            &db,
            &meta,
        )
        .itemization
        .recommended_items
        .iter()
        .map(|r| r.item_id)
        .collect()
    };

    let vs_crit_no_zhonya = rec_ids(&[3020, 3118, 4645, 3089, 3135], kayle_crit_enemies());
    assert_eq!(vs_crit_no_zhonya.first(), Some(&3157));
    assert!(!vs_crit_no_zhonya.contains(&3143) && !vs_crit_no_zhonya.contains(&6665));

    let vs_crit_with_zhonya = rec_ids(&[3020, 3118, 4645, 3089, 3157], kayle_crit_enemies());
    assert!(!vs_crit_with_zhonya.contains(&3143) && !vs_crit_with_zhonya.contains(&6665));

    let vs_ap = rec_ids(&[3020, 3118, 4645, 3089, 3135], heavy_ap_enemies());
    assert_eq!(vs_ap.first(), Some(&3102));
    assert!(!vs_ap.contains(&2504) && !vs_ap.contains(&6665));
    Ok(())
}

#[test]
fn slot5_ad_assassin_stays_on_fighter_defenses_never_pure_tank() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let meta = zed_meta();
    let rec_ids = |enemies: Vec<PlayerSnapshot>| -> Vec<u32> {
        let mut players = vec![player(
            ("Zed", "ORDER", "MID"),
            18,
            (11, 4, 6, 240),
            &[3158, 6697, 6692, 6676, 6694],
            true,
        )];
        players.extend(enemies);
        evaluate_match(
            &make_in_game("Zed", 2000, 3200, 1, players),
            GameMode::RankedSolo,
            &db,
            &meta,
        )
        .itemization
        .recommended_items
        .iter()
        .map(|r| r.item_id)
        .collect()
    };

    let vs_crit = rec_ids(kayle_crit_enemies());
    assert!(matches!(vs_crit.first(), Some(6333 | 3026)));
    assert!(!vs_crit.contains(&3143) && !vs_crit.contains(&6665));

    let vs_ap = rec_ids(heavy_ap_enemies());
    assert!(matches!(vs_ap.first(), Some(3156 | 3814)));
    assert!(vs_ap.contains(&3156));
    assert!(!vs_ap.contains(&2504) && !vs_ap.contains(&6665));
    Ok(())
}

#[test]
fn crit_adc_waits_for_slot5_and_lifeline_locked_bruiser_pivots_to_mr_tank() -> Result<(), CoreError>
{
    let db = fixture_db()?;
    let mut jinx_players = vec![player(
        ("Jinx", "ORDER", "BOTTOM"),
        16,
        (7, 3, 6, 230),
        &[3006, 3032, 3031, 3036],
        true,
    )];
    jinx_players.extend(kayle_crit_enemies());
    let jinx_slot4: Vec<u32> = evaluate_match(
        &make_in_game("Jinx", 1700, 3000, 2, jinx_players),
        GameMode::RankedSolo,
        &db,
        &jinx_meta(),
    )
    .itemization
    .recommended_items
    .iter()
    .map(|r| r.item_id)
    .collect();
    assert_eq!(jinx_slot4.first(), Some(&6673));
    assert!(!jinx_slot4.contains(&3143) && !jinx_slot4.contains(&6665));

    let mut renekton_players = vec![player(
        ("Renekton", "ORDER", "TOP"),
        16,
        (6, 4, 6, 220),
        &[3047, 6692, 3071, 3053],
        true,
    )];
    renekton_players.extend(heavy_ap_enemies());
    let renekton_slot4: Vec<u32> = evaluate_match(
        &make_in_game("Renekton", 1800, 3000, 2, renekton_players),
        GameMode::RankedSolo,
        &db,
        &bruiser_meta(),
    )
    .itemization
    .recommended_items
    .iter()
    .map(|r| r.item_id)
    .collect();
    assert!(!renekton_slot4.contains(&3156));
    assert!(matches!(renekton_slot4.first(), Some(2504 | 6665)));
    Ok(())
}

#[test]
fn hp_mage_with_liandry_morello_zhonya_never_turns_into_tank() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let mut players = vec![player(
        ("Ahri", "ORDER", "MID"),
        18,
        (9, 4, 10, 250),
        &[3020, 3118, 6653, 3165, 3157],
        true,
    )];
    players.extend(kayle_crit_enemies());
    let ids: Vec<u32> = evaluate_match(
        &make_in_game("Ahri", 2100, 3600, 1, players),
        GameMode::RankedSolo,
        &db,
        &ahri_meta(),
    )
    .itemization
    .recommended_items
    .iter()
    .map(|r| r.item_id)
    .collect();
    assert!(!ids.contains(&3143) && !ids.contains(&6665));
    assert!(matches!(ids.first(), Some(3089 | 4645 | 3135)));
    Ok(())
}

#[test]
fn explicit_slot5_yields_to_extreme_counter_and_covered_carry_resumes_offense()
-> Result<(), CoreError> {
    let db = fixture_db()?;
    let meta = kayle_aram_meta();
    let mut explicit_players = vec![player(
        ("Kayle", "ORDER", "NONE"),
        21,
        (12, 8, 30, 80),
        &[3006, 3153, 3124, 3091, 3302, 1028],
        true,
    )];
    explicit_players.extend(kayle_crit_enemies());
    let explicit = evaluate_match_for_target(
        &make_in_game("Kayle", 1100, 2400, 0, explicit_players),
        GameMode::AramMayhem,
        &db,
        &meta,
        BuildSelection {
            page_id: Some("3153-3124-3302"),
            target_item_id: None,
        },
    );
    assert_eq!(
        explicit
            .itemization
            .recommended_items
            .first()
            .map(|r| r.item_id),
        Some(3143)
    );

    let mut covered_players = vec![player(
        ("Kayle", "ORDER", "NONE"),
        21,
        (12, 8, 30, 80),
        &[3006, 3153, 3124, 3302, 3143],
        true,
    )];
    covered_players.extend(kayle_crit_enemies());
    let covered = evaluate_match(
        &make_in_game("Kayle", 1100, 2800, 1, covered_players),
        GameMode::AramMayhem,
        &db,
        &meta,
    );
    assert_ne!(
        covered
            .itemization
            .recommended_items
            .first()
            .map(|r| r.item_id),
        Some(6665)
    );
    Ok(())
}

#[test]
fn tank_stacks_second_mr_and_pure_crit_enemy_triggers_burst_ad() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let tank_meta = build_meta(
        36,
        LaneRole::Top,
        vec![3084, 3083, 3065],
        &[
            (ItemSlot::Boots, vec![stat(3047, 0.52, 0.60)]),
            (ItemSlot::Slot1, vec![stat(3084, 0.53, 0.65)]),
            (ItemSlot::Slot2, vec![stat(3083, 0.53, 0.55)]),
            (
                ItemSlot::Slot3,
                vec![
                    stat(3065, 0.53, 0.45),
                    stat(3068, 0.52, 0.25),
                    stat(3075, 0.52, 0.20),
                ],
            ),
        ],
    );
    let mut mundo_players = vec![player(
        ("Dr. Mundo", "ORDER", "TOP"),
        17,
        (4, 4, 8, 220),
        &[3047, 3084, 3083, 3065],
        true,
    )];
    mundo_players.extend(heavy_ap_enemies());
    let mundo = evaluate_match(
        &make_in_game("Dr. Mundo", 1900, 2900, 2, mundo_players),
        GameMode::RankedSolo,
        &db,
        &tank_meta,
    );
    assert!(
        mundo
            .itemization
            .recommended_items
            .iter()
            .any(|r| r.item_id == 2504)
    );

    let pure_crit = vec![
        player(("Ahri", "ORDER", "MID"), 17, (5, 5, 5, 220), &[3118], true),
        player(
            ("Tryndamere", "CHAOS", "TOP"),
            18,
            (15, 2, 4, 260),
            &[3006, 3046, 3031, 3036, 3032],
            false,
        ),
    ];
    let threat = compute_enemy_threat(
        &make_in_game("Ahri", 1900, 2000, 3, pure_crit),
        &db,
        GameMap::SummonersRift,
    );
    assert!(threat.burst_ad >= 0.42);
    Ok(())
}

#[test]
fn shared_basic_component_does_not_hijack_higher_scoring_target() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let meta = build_meta(
        58,
        LaneRole::Top,
        vec![3071, 3053, 6692],
        &[
            (ItemSlot::Boots, vec![stat(3047, 0.52, 0.60)]),
            (ItemSlot::Slot1, vec![stat(3071, 0.54, 0.60)]),
            (
                ItemSlot::Slot2,
                vec![stat(3053, 0.55, 0.50), stat(6692, 0.51, 0.15)],
            ),
            (
                ItemSlot::Slot3,
                vec![stat(3053, 0.55, 0.45), stat(6692, 0.51, 0.15)],
            ),
        ],
    );
    let players = vec![
        player(
            ("Renekton", "ORDER", "TOP"),
            12,
            (4, 2, 3, 160),
            &[3047, 3071, 1037],
            true,
        ),
        player(
            ("Zed", "CHAOS", "MID"),
            13,
            (8, 2, 3, 170),
            &[6697, 6692, 3158],
            false,
        ),
    ];
    let decision = evaluate_match(
        &make_in_game("Renekton", 1200, 900, 3, players),
        GameMode::RankedSolo,
        &db,
        &meta,
    );
    assert_eq!(
        decision
            .itemization
            .recommended_items
            .first()
            .map(|r| r.item_id),
        Some(3053)
    );
    Ok(())
}

#[test]
fn bruiser_with_chempunk_gets_executioners_sitting_against_healers() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let mut meta = bruiser_meta();
    meta.slot_priors
        .entry(ItemSlot::Slot3)
        .or_default()
        .push(stat(6609, 0.535, 0.14));
    let players = vec![
        player(
            ("Renekton", "ORDER", "TOP"),
            14,
            (5, 3, 4, 190),
            &[3047, 6692, 3071],
            true,
        ),
        player(
            ("Aatrox", "CHAOS", "TOP"),
            14,
            (7, 2, 3, 190),
            &[6692, 3071],
            false,
        ),
        player(
            ("Soraka", "CHAOS", "UTILITY"),
            12,
            (1, 2, 14, 20),
            &[6617, 3083],
            false,
        ),
    ];
    let dec = evaluate_match(
        &make_in_game("Renekton", 1500, 1200, 3, players),
        GameMode::RankedSolo,
        &db,
        &meta,
    );
    assert!(dec.itemization.sitting_components.iter().any(|s| {
        s.kind == SittingComponentKind::AntiHeal
            && s.item_id == 3123
            && s.upgrades_into == Some(6609)
    }));
    Ok(())
}

#[test]
fn slot5_skipped_page_later_items_never_override_counter() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let meta = kayle_aram_meta();
    let mut kayle_players = vec![player(
        ("Kayle", "ORDER", "TOP"),
        18,
        (10, 4, 12, 240),
        &[3006, 3153, 3091, 6672, 3115],
        true,
    )];
    kayle_players.extend(kayle_crit_enemies());
    let skipped = evaluate_match_for_target(
        &make_in_game("Kayle", 1900, 2800, 1, kayle_players),
        GameMode::RankedSolo,
        &db,
        &meta,
        BuildSelection {
            page_id: Some("3153-3124-3302"),
            target_item_id: None,
        },
    );
    assert_eq!(
        skipped
            .itemization
            .recommended_items
            .first()
            .map(|r| r.item_id),
        Some(3143)
    );
    Ok(())
}

#[test]
fn tank_support_with_primary_support_tag_gets_late_capstones() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let thresh_meta = build_meta(
        412,
        LaneRole::Support,
        vec![3068, 3075, 3065],
        &[
            (ItemSlot::Boots, vec![stat(3047, 0.52, 0.55)]),
            (ItemSlot::Slot1, vec![stat(3068, 0.53, 0.50)]),
            (ItemSlot::Slot2, vec![stat(3075, 0.53, 0.45)]),
            (
                ItemSlot::Slot3,
                vec![stat(3065, 0.53, 0.35), stat(3083, 0.52, 0.25)],
            ),
        ],
    );
    let mut thresh_players = vec![player(
        ("Thresh", "ORDER", "UTILITY"),
        16,
        (1, 5, 22, 40),
        &[3047, 3068, 3075, 3065],
        true,
    )];
    thresh_players.extend(kayle_crit_enemies());
    let thresh = evaluate_match(
        &make_in_game("Thresh", 1800, 2700, 2, thresh_players),
        GameMode::RankedSolo,
        &db,
        &thresh_meta,
    );
    assert!(
        thresh
            .itemization
            .recommended_items
            .iter()
            .any(|r| r.item_id == 3143)
    );
    Ok(())
}

#[test]
fn defensive_boots_adapt_outside_narrow_pool() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let mut jinx_players = vec![player(
        ("Jinx", "ORDER", "BOTTOM"),
        11,
        (3, 3, 4, 130),
        &[3032, 1001],
        true,
    )];
    jinx_players.extend(heavy_ap_enemies());
    jinx_players.push(player(
        ("Nautilus", "CHAOS", "TOP"),
        11,
        (2, 2, 10, 60),
        &[3068, 3111],
        false,
    ));
    let dec = evaluate_match(
        &make_in_game("Jinx", 1100, 1300, 4, jinx_players),
        GameMode::RankedSolo,
        &db,
        &jinx_meta(),
    );
    assert!(
        dec.itemization
            .boots_candidates
            .iter()
            .any(|b| b.item_id == 3111)
    );
    Ok(())
}

fn yone_crit_meta() -> MetaBuildData {
    let mut meta = build_meta(
        777,
        LaneRole::Top,
        vec![3153, 6673, 3031],
        &[
            (ItemSlot::Boots, vec![stat(3006, 0.52, 0.88)]),
            (ItemSlot::Slot1, vec![stat(3153, 0.52, 0.80)]),
            (ItemSlot::Slot2, vec![stat(6673, 0.55, 0.65)]),
            (ItemSlot::Slot3, vec![stat(3031, 0.58, 0.68)]),
            (
                ItemSlot::Slot4,
                vec![
                    stat(6333, 0.60, 0.19),
                    stat(3026, 0.63, 0.07),
                    stat(3036, 0.59, 0.05),
                    stat(3072, 0.61, 0.04),
                    stat(3091, 0.59, 0.03),
                    stat(3139, 0.57, 0.02),
                    stat(6665, 0.61, 0.03),
                ],
            ),
            (
                ItemSlot::Slot5,
                vec![
                    stat(3026, 0.63, 0.15),
                    stat(6333, 0.61, 0.14),
                    stat(6665, 0.62, 0.08),
                    stat(3091, 0.60, 0.04),
                    stat(3139, 0.58, 0.03),
                    stat(3036, 0.59, 0.04),
                ],
            ),
        ],
    );
    meta.core_paths = vec![core_path(&[3153, 6673, 3031], 15_000, 9_750)];
    meta
}

fn ap_cc_enemies_with_zhonya() -> Vec<PlayerSnapshot> {
    vec![
        player(
            ("Syndra", "CHAOS", "JUNGLE"),
            14,
            (10, 4, 5, 160),
            &[6653, 4645, 3157, 3020],
            false,
        ),
        player(
            ("Ahri", "CHAOS", "MIDDLE"),
            14,
            (5, 6, 8, 190),
            &[6655, 4645, 3020],
            false,
        ),
        player(
            ("Nautilus", "CHAOS", "UTILITY"),
            12,
            (2, 6, 11, 20),
            &[3068, 3111],
            false,
        ),
        player(
            ("Jinx", "CHAOS", "BOTTOM"),
            13,
            (6, 8, 4, 140),
            &[6672, 3124, 3006],
            false,
        ),
        player(
            ("Aatrox", "CHAOS", "TOP"),
            14,
            (0, 9, 0, 120),
            &[3078, 3111],
            false,
        ),
    ]
}

fn yone_decision(
    db: &PatchDatabase,
    meta: &MetaBuildData,
    owned: &[u32],
    enemies: Vec<PlayerSnapshot>,
    page_id: Option<&str>,
) -> MatchDecision {
    let mut players = vec![player(
        ("Yone", "ORDER", "TOP"),
        18,
        (10, 2, 4, 250),
        owned,
        true,
    )];
    players.extend(enemies);
    let mut game = make_in_game(
        "Yone",
        1650,
        1200,
        6_u8.saturating_sub(u8::try_from(owned.len()).unwrap_or(6)),
        players,
    );
    game.champion_stats = Some(ChampionStatsSnapshot {
        attack_damage: 270.0,
        ability_power: 0.0,
        attack_speed: 1.75,
        crit_chance: 1.0,
        crit_damage: 2.05,
        ability_haste: 0.0,
        max_health: 2450.0,
        armor: 105.0,
        magic_resist: 66.0,
        lethality: 0.0,
        armor_pen_pct: 0.0,
        magic_pen_flat: 0.0,
        magic_pen_pct: 0.0,
    });
    evaluate_match_for_target(
        &game,
        GameMode::RankedSolo,
        db,
        meta,
        BuildSelection {
            page_id,
            target_item_id: None,
        },
    )
}

#[test]
fn yone_adapts_slot4_and_slot5_to_ap_cc() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let meta = yone_crit_meta();
    let into_magic = yone_decision(
        &db,
        &meta,
        &[3006, 3153, 6673, 3031],
        ap_cc_enemies_with_zhonya(),
        Some("3153-6673-3031"),
    );
    assert!(into_magic.threat.armor_stacking < 0.42);
    assert_eq!(
        into_magic
            .itemization
            .recommended_items
            .first()
            .map(|r| r.item_id),
        Some(3091)
    );
    assert!(recommended_rank(&into_magic, 3139) < recommended_rank(&into_magic, 6333));
    assert!(
        into_magic
            .itemization
            .combat_summary
            .as_deref()
            .is_some_and(|summary| summary.contains("EHP") && !summary.contains("Dominik"))
    );

    let s5_after_wits = yone_decision(
        &db,
        &meta,
        &[3006, 3153, 6673, 3031, 3091],
        ap_cc_enemies_with_zhonya(),
        Some("3153-6673-3031"),
    );
    let top_two: Vec<u32> = s5_after_wits
        .itemization
        .recommended_items
        .iter()
        .take(2)
        .map(|r| r.item_id)
        .collect();
    assert_eq!(top_two, vec![3026, 6665]);
    Ok(())
}

#[test]
fn shieldbow_keeps_anti_ad_score_and_ad_assassin_rejects_wits_end() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let into_physical = yone_decision(
        &db,
        &yone_crit_meta(),
        &[3006, 3153, 6673, 3031],
        kayle_crit_enemies(),
        Some("3153-6673-3031"),
    );
    let ad_top: Vec<u32> = into_physical
        .itemization
        .recommended_items
        .iter()
        .take(2)
        .map(|r| r.item_id)
        .collect();
    assert!(ad_top.contains(&6333) && ad_top.contains(&3026));
    assert!(!ad_top.contains(&3091));
    assert!(
        into_physical
            .itemization
            .recommended_items
            .first()
            .is_some_and(|top| top.threat_match_score >= 0.40)
    );

    let mut zed_meta_with_wits = zed_meta();
    zed_meta_with_wits
        .slot_priors
        .entry(ItemSlot::Slot4)
        .or_default()
        .push(stat(3091, 0.50, 0.02));
    let mut zed_players = vec![player(
        ("Zed", "ORDER", "MID"),
        17,
        (8, 3, 5, 220),
        &[3158, 6697, 6692, 6694],
        true,
    )];
    zed_players.extend(ap_cc_enemies_with_zhonya());
    let zed_vs_ap = evaluate_match(
        &make_in_game("Zed", 1650, 1200, 2, zed_players),
        GameMode::RankedSolo,
        &db,
        &zed_meta_with_wits,
    );
    assert!(
        zed_vs_ap
            .itemization
            .recommended_items
            .iter()
            .take(3)
            .all(|r| r.item_id != 3091)
    );
    Ok(())
}

#[test]
fn explicit_page_alternative_commit_triggers_in_progress() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let meta = yone_crit_meta();
    let committed = yone_decision(
        &db,
        &meta,
        &[3006, 3153, 6673, 3031, 1057, 1043],
        ap_cc_enemies_with_zhonya(),
        Some("3153-6673-3031"),
    );
    let first = committed
        .itemization
        .recommended_items
        .first()
        .ok_or(CoreError::OfflineCacheUnavailable)?;
    assert_eq!(first.item_id, 3091);
    assert_eq!(first.short_reason, "Item en cours");

    let early_sitting = yone_decision(
        &db,
        &meta,
        &[1057],
        ap_cc_enemies_with_zhonya(),
        Some("3153-6673-3031"),
    );
    assert_eq!(
        early_sitting
            .itemization
            .recommended_items
            .first()
            .map(|r| r.item_id),
        Some(3153)
    );
    Ok(())
}

fn corki_trinity_meta() -> MetaBuildData {
    let mut meta = build_meta(
        42,
        LaneRole::AramMayhem,
        vec![3078, 3004, 6676],
        &[
            (ItemSlot::Boots, vec![stat(3111, 0.50, 0.35)]),
            (
                ItemSlot::Slot1,
                vec![stat(3078, 0.505, 0.46), stat(6676, 0.495, 0.25)],
            ),
            (
                ItemSlot::Slot2,
                vec![stat(3004, 0.510, 0.44), stat(6676, 0.500, 0.20)],
            ),
            (
                ItemSlot::Slot3,
                vec![stat(6676, 0.505, 0.22), stat(3031, 0.520, 0.22)],
            ),
            (
                ItemSlot::Slot4,
                vec![
                    stat(3031, 0.505, 0.15),
                    stat(3036, 0.500, 0.15),
                    stat(3156, 0.530, 0.015),
                ],
            ),
            (
                ItemSlot::Slot5,
                vec![stat(3036, 0.505, 0.12), stat(3156, 0.545, 0.012)],
            ),
        ],
    );
    meta.core_paths = vec![
        core_path(&[3078, 3004, 6676], 4000, 2040),
        core_path(&[3078, 3031, 3036], 1000, 505),
    ];
    meta
}

#[test]
fn slot2_tear_build_buys_tear_and_sheen_before_phage() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let meta = corki_trinity_meta();
    let players = vec![
        player(("Corki", "CHAOS", ""), 3, (0, 0, 0, 0), &[], true),
        player(("Syndra", "ORDER", ""), 3, (0, 0, 0, 0), &[], false),
    ];
    let game = make_in_game("Corki", 30, 1400, 6, players);
    let tear_page = evaluate_match_for_target(
        &game,
        GameMode::AramMayhem,
        &db,
        &meta,
        BuildSelection {
            page_id: Some("3078-3004-6676"),
            ..BuildSelection::default()
        },
    );
    assert!(tear_page.itemization.sitting_components.iter().any(|s| {
        s.kind == SittingComponentKind::EarlyMana
            && s.item_id == 3070
            && s.upgrades_into == Some(3004)
    }));
    let order = tear_page
        .component_order
        .as_ref()
        .ok_or(CoreError::OfflineCacheUnavailable)?;
    assert_eq!(order.steps.first().map(|s| s.item_id), Some(3057));
    let basket = tear_page
        .back_basket
        .as_ref()
        .ok_or(CoreError::OfflineCacheUnavailable)?;
    assert_eq!(basket_ids(basket), vec![3070, 3057]);

    let no_tear_page = evaluate_match_for_target(
        &game,
        GameMode::AramMayhem,
        &db,
        &meta,
        BuildSelection {
            page_id: Some("3078-3031-3036"),
            ..BuildSelection::default()
        },
    );
    assert_eq!(
        no_tear_page.active_page_id.as_deref(),
        Some("3078-3031-3036")
    );
    assert!(
        no_tear_page
            .itemization
            .sitting_components
            .iter()
            .all(|s| s.item_id != 3070)
    );
    let no_tear_basket = no_tear_page
        .back_basket
        .as_ref()
        .ok_or(CoreError::OfflineCacheUnavailable)?;
    assert_eq!(basket_ids(no_tear_basket), vec![3057, 1036]);
    Ok(())
}

fn eval_corki_vs_ap(
    db: &PatchDatabase,
    meta: &MetaBuildData,
    items: &[u32],
    gold: u32,
    free_slots: u8,
) -> MatchDecision {
    let players = vec![
        player(("Corki", "CHAOS", ""), 16, (16, 4, 10, 40), items, true),
        player(
            ("Syndra", "ORDER", ""),
            16,
            (13, 4, 8, 120),
            &[6655, 4645, 3020, 3089],
            false,
        ),
        player(
            ("Soraka", "ORDER", ""),
            15,
            (1, 5, 22, 20),
            &[6617, 3083],
            false,
        ),
    ];
    evaluate_match_for_target(
        &make_in_game("Corki", 867, gold, free_slots, players),
        GameMode::AramMayhem,
        db,
        meta,
        BuildSelection::default(),
    )
}

#[test]
fn late_defensive_sitting_skips_slot4_full_build_and_full_inventory() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let meta = corki_trinity_meta();
    let has_hex = |dec: &MatchDecision| {
        dec.itemization
            .sitting_components
            .iter()
            .any(|s| s.item_id == 3155)
    };

    let slot4 = eval_corki_vs_ap(&db, &meta, &[3078, 3111, 3042, 6676, 1037], 2400, 1);
    assert!(!has_hex(&slot4));
    let slot4_basket = slot4
        .back_basket
        .as_ref()
        .ok_or(CoreError::OfflineCacheUnavailable)?;
    assert_eq!(basket_ids(slot4_basket), vec![1038]);

    let full_inv = eval_corki_vs_ap(&db, &meta, &[3078, 3111, 1037, 1038, 1018, 2022], 1500, 0);
    assert!(!has_hex(&full_inv));

    let mergeable = eval_corki_vs_ap(&db, &meta, &[3078, 3111, 1036, 1033, 1037, 1018], 1500, 0);
    assert!(has_hex(&mergeable));

    let full_build = eval_corki_vs_ap(&db, &meta, &[3078, 3111, 3042, 6676, 3031, 3036], 1700, 0);
    assert_eq!(full_build.itemization.sitting_components.len(), 0);
    Ok(())
}

#[test]
fn external_sitting_component_never_steals_last_free_slot_from_target() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let sitting = SittingComponentRecommendation {
        kind: SittingComponentKind::Hexdrinker,
        item_id: 3155,
        name: String::from("Hexterminateur"),
        remaining_cost: 1300,
        priority: 0.80,
        short_reason: String::from("Tampon anti-burst AP"),
        upgrades_into: Some(3156),
    };
    let comp_ctx = ComponentContext {
        owned_ids: &[3078, 3111, 3042, 6676, 1037],
        champion: db.champion_by_name("Corki"),
        threat: &EnemyThreatProfile::default(),
        lane_diff: 0,
        game_time_sec: 867,
    };
    let basket = |free_item_slots: u8| {
        solve_back_basket(
            &BackBasketContext {
                target_item_id: 3031,
                sitting_components: std::slice::from_ref(&sitting),
                current_gold: 2400,
                free_item_slots,
                map: GameMap::HowlingAbyss,
                component_ctx: comp_ctx,
            },
            &db,
        )
    };
    assert_eq!(basket_ids(&basket(1)), vec![1038]);
    assert_eq!(basket_ids(&basket(2)), vec![3155, 1018]);
    Ok(())
}

mod focus_tests {
    use std::collections::BTreeMap;

    use super::{
        BackBasket, BasketItem, CoreError, EloBracket, EnemyThreatProfile, GameMode, InGameState,
        ObjectiveTimerSnapshot, PurchaseKind, SittingComponentKind, SittingComponentRecommendation,
        SkillKey, evaluate_match, fixture_db, make_in_game, meta_query_for_match,
    };
    use crate::config::OverlayWidget;
    use crate::data::types::DamageProfile;
    use crate::engine::MatchDecision;
    use crate::engine::focus::{
        FOCUS_HOLD_SEC, FocusCue, FocusPriority, pick_focus, stabilize_focus,
    };
    use crate::engine::gold::TeamGoldSummary;
    use crate::engine::items::ItemizationAdvice;
    use crate::engine::tempo::BackWindow;
    use crate::engine::threat::EnemyThreatSummary;
    use crate::meta::types::{ItemSlot, MetaBuildData};
    use crate::state::{
        ActiveTimerKind, ActiveTimerSnapshot, EnemySpike, EnemySpikeAlert, EnemySpikeEffect,
    };

    fn empty_decision() -> MatchDecision {
        MatchDecision {
            gold: TeamGoldSummary {
                allies_equipped_gold: 0,
                enemies_equipped_gold: 0,
                team_gold_diff: 0,
                lane_diff: None,
                players: Vec::new(),
            },
            threat: EnemyThreatProfile::default(),
            itemization: ItemizationAdvice {
                enemy_counters: Vec::new(),
                target_slot: ItemSlot::Slot1,
                planned_item: None,
                recommended_items: Vec::new(),
                boots_recommendation: None,
                boots_candidates: Vec::new(),
                boots_due: false,
                sitting_components: Vec::new(),
                sell_advice: None,
                combat_summary: None,
            },
            component_order: None,
            back_basket: None,
            enemy_summoners: Vec::new(),
            skill_priority: Vec::new(),
            skill_order: Vec::new(),
            mayhem_advice: None,
            build_pages: Vec::new(),
            active_page_id: None,
            target_item_id: None,
            back_window: None,
            spike_ready: false,
            skill_up: None,
            upcoming_skills: Vec::new(),
            lane_win_rate: None,
            focus: None,
        }
    }

    fn cue(
        widget: OverlayWidget,
        priority: FocusPriority,
        text_key: &str,
        expires_at_sec: u32,
    ) -> FocusCue {
        FocusCue {
            widget,
            priority,
            text_key: text_key.to_owned(),
            args: BTreeMap::new(),
            expires_at_sec,
        }
    }

    fn sample_basket() -> BackBasket {
        BackBasket {
            target_item_id: 3118,
            target_name: String::from("Malignité"),
            starting_gold: 1450,
            spent_gold: 1200,
            remaining_gold: 250,
            free_slots_before: 2,
            free_slots_after: 1,
            items: vec![BasketItem {
                item_id: 3802,
                name: String::from("Chapitre perdu"),
                cost: 1200,
                kind: PurchaseKind::EpicComponent,
                slot_delta: 1,
                reason: String::new(),
            }],
        }
    }

    fn anti_heal_sitting() -> SittingComponentRecommendation {
        SittingComponentRecommendation {
            kind: SittingComponentKind::AntiHeal,
            item_id: 3916,
            name: String::from("Orbe de l'oubli"),
            remaining_cost: 800,
            priority: 1.0,
            short_reason: String::new(),
            upgrades_into: None,
        }
    }

    fn assert_focus(
        decision: &MatchDecision,
        game: &InGameState,
        expected: (OverlayWidget, FocusPriority, &str),
    ) -> Result<FocusCue, CoreError> {
        let got = pick_focus(decision, game).ok_or(CoreError::OfflineCacheUnavailable)?;
        assert_eq!((got.widget, got.priority, got.text_key.as_str()), expected);
        Ok(got)
    }

    #[test]
    fn focus_lower_tiers_escalate_to_spike() -> Result<(), CoreError> {
        let mut game = make_in_game("Ahri", 900, 1450, 2, Vec::new());
        game.at_fountain = false;
        let mut decision = empty_decision();
        assert_eq!(pick_focus(&decision, &game), None);

        decision.skill_up = Some(SkillKey::W);
        let _ = assert_focus(
            &decision,
            &game,
            (OverlayWidget::Items, FocusPriority::Other, "focus.skillUp"),
        )?;

        decision
            .itemization
            .sitting_components
            .push(anti_heal_sitting());
        let _ = assert_focus(
            &decision,
            &game,
            (
                OverlayWidget::Items,
                FocusPriority::ItemThreat,
                "focus.antiHeal",
            ),
        )?;

        decision.spike_ready = true;
        decision.back_basket = Some(sample_basket());
        let _ = assert_focus(
            &decision,
            &game,
            (
                OverlayWidget::Items,
                FocusPriority::SpikeOrBack,
                "focus.backSpike",
            ),
        )?;

        game.at_fountain = true;
        let _ = assert_focus(
            &decision,
            &game,
            (
                OverlayWidget::Items,
                FocusPriority::SpikeOrBack,
                "focus.buySpike",
            ),
        )?;
        Ok(())
    }

    #[test]
    fn focus_objective_and_danger_preempt_spike() -> Result<(), CoreError> {
        let mut game = make_in_game("Ahri", 900, 1450, 2, Vec::new());
        let mut decision = empty_decision();
        decision.spike_ready = true;
        decision.back_basket = Some(sample_basket());
        decision.back_window = Some(BackWindow {
            item_id: 3802,
            item_name: String::from("Chapitre perdu"),
            objective: String::from("Baron Nashor"),
            seconds: 50,
        });

        let obj = assert_focus(
            &decision,
            &game,
            (
                OverlayWidget::Items,
                FocusPriority::ObjectiveWindow,
                "focus.backObjective",
            ),
        )?;
        assert_eq!(obj.args.get("objective").map(String::as_str), Some("Baron"));
        assert_eq!(obj.args.get("seconds").map(String::as_str), Some("50"));

        game.spike_alerts.push(EnemySpikeAlert {
            champion: String::from("Syndra"),
            spike: EnemySpike::Item {
                item_id: 3157,
                name: String::from("Sablier de Zhonya"),
                effect: EnemySpikeEffect::Stasis,
            },
            expires_at_sec: 912,
        });
        let danger = assert_focus(
            &decision,
            &game,
            (
                OverlayWidget::GoldDiff,
                FocusPriority::ImmediateDanger,
                "focus.enemyItemSpike",
            ),
        )?;
        assert_eq!(danger.expires_at_sec, 900 + FOCUS_HOLD_SEC);
        Ok(())
    }

    #[test]
    fn focus_immediate_danger_covers_enemy_buff_and_combat_threat() -> Result<(), CoreError> {
        let mut game = make_in_game("Ahri", 1200, 500, 2, Vec::new());
        game.objectives.push(ObjectiveTimerSnapshot {
            name: String::from("Dragon infernal"),
            seconds_until_spawn: 45,
            status: String::from("Respawn"),
        });
        let mut decision = empty_decision();

        let obj = pick_focus(&decision, &game).ok_or(CoreError::OfflineCacheUnavailable)?;
        assert_eq!(obj.priority, FocusPriority::ObjectiveWindow);
        assert_eq!(obj.widget, OverlayWidget::Objectives);
        assert_eq!(obj.text_key, "focus.objectiveSoon");

        game.active_timers.push(ActiveTimerSnapshot {
            kind: ActiveTimerKind::Baron,
            label: String::from("Baron"),
            favors_ally: false,
            seconds_remaining: 95,
        });
        let buff = pick_focus(&decision, &game).ok_or(CoreError::OfflineCacheUnavailable)?;
        assert_eq!(buff.priority, FocusPriority::ImmediateDanger);
        assert_eq!(buff.widget, OverlayWidget::Objectives);
        assert_eq!(buff.text_key, "focus.enemyBuff");

        game.active_timers.clear();
        game.in_combat = true;
        decision.threat.primary_threat = Some(EnemyThreatSummary {
            champion: String::from("Syndra"),
            role: String::from("MID"),
            level: 12,
            kills: 6,
            deaths: 1,
            assists: 3,
            equipped_gold: 7150,
            threat_score: 0.78,
            threat_weight: 0.45,
            damage_profile: DamageProfile {
                physical: 0.05,
                magic: 0.90,
                true_dmg: 0.05,
            },
            tags: vec![String::from("Burst AP")],
        });
        let combat = pick_focus(&decision, &game).ok_or(CoreError::OfflineCacheUnavailable)?;
        assert_eq!(combat.priority, FocusPriority::ImmediateDanger);
        assert_eq!(combat.widget, OverlayWidget::GoldDiff);
        assert_eq!(combat.text_key, "focus.combatThreat");
        Ok(())
    }

    #[test]
    fn focus_stabilize_prevents_flicker_and_allows_preemption() -> Result<(), CoreError> {
        let active = cue(
            OverlayWidget::Items,
            FocusPriority::SpikeOrBack,
            "focus.backSpike",
            105,
        );
        let lower = cue(
            OverlayWidget::Items,
            FocusPriority::ItemThreat,
            "focus.antiHeal",
            107,
        );
        let same_prio_other = cue(
            OverlayWidget::Items,
            FocusPriority::SpikeOrBack,
            "focus.buySpike",
            107,
        );
        let higher = cue(
            OverlayWidget::Objectives,
            FocusPriority::ObjectiveWindow,
            "focus.objectiveSoon",
            107,
        );

        let held_lower = stabilize_focus(Some(&active), Some(lower.clone()), 102)
            .ok_or(CoreError::OfflineCacheUnavailable)?;
        assert_eq!(held_lower.text_key, "focus.backSpike");
        assert_eq!(held_lower.expires_at_sec, 105);

        let held_same = stabilize_focus(Some(&active), Some(same_prio_other), 103)
            .ok_or(CoreError::OfflineCacheUnavailable)?;
        assert_eq!(held_same.text_key, "focus.backSpike");

        let held_none =
            stabilize_focus(Some(&active), None, 104).ok_or(CoreError::OfflineCacheUnavailable)?;
        assert_eq!(held_none.text_key, "focus.backSpike");

        let preempted = stabilize_focus(Some(&active), Some(higher), 102)
            .ok_or(CoreError::OfflineCacheUnavailable)?;
        assert_eq!(preempted.priority, FocusPriority::ObjectiveWindow);
        assert_eq!(preempted.text_key, "focus.objectiveSoon");

        let expired = stabilize_focus(Some(&active), Some(lower), 105)
            .ok_or(CoreError::OfflineCacheUnavailable)?;
        assert_eq!(expired.text_key, "focus.antiHeal");
        assert_eq!(expired.expires_at_sec, 107);

        assert_eq!(stabilize_focus(Some(&active), None, 105), None);

        let rewound = stabilize_focus(
            Some(&active),
            Some(cue(
                OverlayWidget::Items,
                FocusPriority::Other,
                "focus.skillUp",
                15,
            )),
            10,
        )
        .ok_or(CoreError::OfflineCacheUnavailable)?;
        assert_eq!(rewound.text_key, "focus.skillUp");
        Ok(())
    }

    #[test]
    fn evaluate_match_populates_focus_field() -> Result<(), CoreError> {
        let db = fixture_db()?;
        let mut game: InGameState = make_in_game("Ahri", 860, 500, 2, Vec::new());
        game.objectives.push(ObjectiveTimerSnapshot {
            name: String::from("Héraut de la Faille"),
            seconds_until_spawn: 40,
            status: String::from("Respawn"),
        });
        let query = meta_query_for_match(
            &game,
            GameMode::RankedSolo,
            String::from("15.1.1"),
            EloBracket::EmeraldPlus,
            &db,
        );
        let decision = evaluate_match(
            &game,
            GameMode::RankedSolo,
            &db,
            &MetaBuildData::empty_for(&query),
        );
        let focus = decision.focus.ok_or(CoreError::OfflineCacheUnavailable)?;
        assert_eq!(focus.widget, OverlayWidget::Objectives);
        assert_eq!(focus.priority, FocusPriority::ObjectiveWindow);
        assert_eq!(focus.text_key, "focus.objectiveSoon");
        assert_eq!(
            focus.args.get("objective").map(String::as_str),
            Some("Héraut")
        );
        Ok(())
    }

    #[test]
    fn focus_stabilize_distinguishes_same_vs_different_subject() -> Result<(), CoreError> {
        let syndra = FocusCue {
            widget: OverlayWidget::GoldDiff,
            priority: FocusPriority::ImmediateDanger,
            text_key: String::from("focus.enemyItemSpike"),
            args: BTreeMap::from([
                (String::from("champion"), String::from("Syndra")),
                (String::from("item"), String::from("Sablier de Zhonya")),
            ]),
            expires_at_sec: 105,
        };
        let aatrox = FocusCue {
            args: BTreeMap::from([
                (String::from("champion"), String::from("Aatrox")),
                (String::from("item"), String::from("Danse de la mort")),
            ]),
            expires_at_sec: 107,
            ..syndra.clone()
        };
        let held = stabilize_focus(Some(&syndra), Some(aatrox), 102)
            .ok_or(CoreError::OfflineCacheUnavailable)?;
        assert_eq!(
            held.args.get("champion").map(String::as_str),
            Some("Syndra")
        );
        assert_eq!(held.expires_at_sec, 105);

        let dragon_50 = FocusCue {
            widget: OverlayWidget::Objectives,
            priority: FocusPriority::ObjectiveWindow,
            text_key: String::from("focus.objectiveSoon"),
            args: BTreeMap::from([
                (String::from("objective"), String::from("Dragon")),
                (String::from("seconds"), String::from("50")),
            ]),
            expires_at_sec: 105,
        };
        let dragon_48 = FocusCue {
            args: BTreeMap::from([
                (String::from("objective"), String::from("Dragon")),
                (String::from("seconds"), String::from("48")),
            ]),
            expires_at_sec: 107,
            ..dragon_50.clone()
        };
        let updated = stabilize_focus(Some(&dragon_50), Some(dragon_48), 102)
            .ok_or(CoreError::OfflineCacheUnavailable)?;
        assert_eq!(updated.args.get("seconds").map(String::as_str), Some("48"));
        assert_eq!(updated.expires_at_sec, 105);
        Ok(())
    }

    #[test]
    fn focus_skips_owned_anti_heal_and_picks_real_spike_over_ward() -> Result<(), CoreError> {
        let mut game = make_in_game("Ahri", 900, 1275, 2, Vec::new());
        game.at_fountain = false;
        let mut decision = empty_decision();
        decision.threat.healing = 0.85;
        decision
            .threat
            .alerts
            .push(String::from("Anti-heal requis"));
        decision.skill_up = Some(SkillKey::Q);

        let other = assert_focus(
            &decision,
            &game,
            (OverlayWidget::Items, FocusPriority::Other, "focus.skillUp"),
        )?;
        assert_eq!(other.args.get("skill").map(String::as_str), Some("Q"));

        decision.spike_ready = true;
        let mut basket = sample_basket();
        basket.items.insert(
            0,
            BasketItem {
                item_id: 2055,
                name: String::from("Balise de contrôle"),
                cost: 75,
                kind: PurchaseKind::ControlWard,
                slot_delta: 1,
                reason: String::new(),
            },
        );
        decision.back_basket = Some(basket);
        let spike = assert_focus(
            &decision,
            &game,
            (
                OverlayWidget::Items,
                FocusPriority::SpikeOrBack,
                "focus.backSpike",
            ),
        )?;
        assert_eq!(
            spike.args.get("item").map(String::as_str),
            Some("Chapitre perdu")
        );
        Ok(())
    }

    #[test]
    fn focus_picks_mayhem_augment_or_reroll() -> Result<(), CoreError> {
        use super::{MayhemAugmentSnapshot, MayhemStateSnapshot};
        use crate::meta::mayhem::{MayhemAugmentEvaluation, MayhemPickAdvice};

        let mut game = make_in_game("Jinx", 690, 400, 2, Vec::new());
        game.mayhem = Some(MayhemStateSnapshot {
            picked_augments: Vec::new(),
            offered_augments: vec![MayhemAugmentSnapshot {
                id: String::from("dual_wield"),
                name: String::from("Ambidextrie"),
                tier: String::from("Prismatique"),
                summary: String::new(),
            }],
            rerolls_remaining: 1,
            cards: Vec::new(),
            detection_note: None,
        });
        let mut decision = empty_decision();
        decision.mayhem_advice = Some(MayhemPickAdvice {
            evaluations: vec![MayhemAugmentEvaluation {
                id: String::from("dual_wield"),
                name: String::from("Ambidextrie"),
                rarity: String::from("Prismatique"),
                tier: String::from("S"),
                score: 9.5,
                rank: Some(1),
                reason: String::new(),
            }],
            best_index: Some(0),
            should_reroll: false,
            reroll_indices: Vec::new(),
            reroll_reason: String::new(),
        });

        let pick = assert_focus(
            &decision,
            &game,
            (
                OverlayWidget::Mayhem,
                FocusPriority::Other,
                "focus.mayhemPick",
            ),
        )?;
        assert_eq!(
            pick.args.get("name").map(String::as_str),
            Some("Ambidextrie")
        );

        if let Some(advice) = decision.mayhem_advice.as_mut() {
            advice.should_reroll = true;
        }
        let _ = assert_focus(
            &decision,
            &game,
            (
                OverlayWidget::Mayhem,
                FocusPriority::Other,
                "focus.mayhemReroll",
            ),
        )?;
        Ok(())
    }
}
