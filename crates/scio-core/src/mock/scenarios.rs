use crate::state::{
    ActiveTimerKind, ActiveTimerSnapshot, AppPhase, AppSnapshot, AramModifiersSnapshot,
    ChampSelectState, ChampionStatsSnapshot, DraftPick, GameMode, InGameState, ItemSnapshot,
    MatchEventsSummary, MayhemAugmentSnapshot, MayhemStateSnapshot, MockScenarioId,
    ObjectiveTimerSnapshot, OfferedCard, PlayerSnapshot, SkillRanks,
};

struct ItemFixture {
    id: u32,
    name: &'static str,
    total_gold: u32,
}

struct PlayerFixture {
    champion: &'static str,
    team: &'static str,
    role: &'static str,
    level: u8,
    kda: (u16, u16, u16),
    creep_score: u16,
    summoners: [&'static str; 2],
    items: &'static [ItemFixture],
    is_local_player: bool,
}

const fn item_fix(id: u32, name: &'static str, total_gold: u32) -> ItemFixture {
    ItemFixture {
        id,
        name,
        total_gold,
    }
}

const RIFT_PLAYERS: &[PlayerFixture] = &[
    PlayerFixture {
        champion: "Renekton",
        team: "ORDER",
        role: "TOP",
        level: 11,
        kda: (2, 2, 3),
        creep_score: 118,
        summoners: ["Saut éclair", "Téléportation"],
        items: &[
            item_fix(3071, "Couperet noir", 3000),
            item_fix(3047, "Coques en acier", 1200),
        ],
        is_local_player: false,
    },
    PlayerFixture {
        champion: "Viego",
        team: "ORDER",
        role: "JUNGLE",
        level: 10,
        kda: (3, 3, 4),
        creep_score: 104,
        summoners: ["Saut éclair", "Châtiment"],
        items: &[
            item_fix(6672, "Tueur de krakens", 3100),
            item_fix(3006, "Jambières du berzerker", 1100),
        ],
        is_local_player: false,
    },
    PlayerFixture {
        champion: "Ahri",
        team: "ORDER",
        role: "MID",
        level: 11,
        kda: (3, 2, 4),
        creep_score: 126,
        summoners: ["Saut éclair", "Embrasement"],
        items: &[
            item_fix(3118, "Malignité", 2700),
            item_fix(3020, "Chaussures de sorcier", 1100),
            item_fix(1056, "Anneau de Doran", 400),
        ],
        is_local_player: true,
    },
    PlayerFixture {
        champion: "Jinx",
        team: "ORDER",
        role: "BOTTOM",
        level: 10,
        kda: (2, 3, 2),
        creep_score: 121,
        summoners: ["Saut éclair", "Barrière"],
        items: &[
            item_fix(3032, "Flèches sauvages de Yun Tal", 3000),
            item_fix(3006, "Jambières du berzerker", 1100),
        ],
        is_local_player: false,
    },
    PlayerFixture {
        champion: "Thresh",
        team: "ORDER",
        role: "UTILITY",
        level: 8,
        kda: (0, 3, 7),
        creep_score: 24,
        summoners: ["Saut éclair", "Embrasement"],
        items: &[
            item_fix(3190, "Médaillon de l'Iron Solari", 2200),
            item_fix(3117, "Bottes de mobilité", 900),
        ],
        is_local_player: false,
    },
    PlayerFixture {
        champion: "Aatrox",
        team: "CHAOS",
        role: "TOP",
        level: 11,
        kda: (3, 1, 2),
        creep_score: 124,
        summoners: ["Saut éclair", "Téléportation"],
        items: &[
            item_fix(6610, "Ciel éventré", 3100),
            item_fix(3047, "Coques en acier", 1200),
            item_fix(1036, "Épée longue", 350),
        ],
        is_local_player: false,
    },
    PlayerFixture {
        champion: "Vi",
        team: "CHAOS",
        role: "JUNGLE",
        level: 10,
        kda: (2, 2, 6),
        creep_score: 98,
        summoners: ["Saut éclair", "Châtiment"],
        items: &[
            item_fix(6610, "Ciel éventré", 3100),
            item_fix(3111, "Sandales de Mercure", 1300),
        ],
        is_local_player: false,
    },
    PlayerFixture {
        champion: "Syndra",
        team: "CHAOS",
        role: "MID",
        level: 12,
        kda: (6, 1, 3),
        creep_score: 141,
        summoners: ["Saut éclair", "Téléportation"],
        items: &[
            item_fix(6655, "Compagnon de Luden", 2850),
            item_fix(4645, "Flamme-ombre", 3200),
            item_fix(3020, "Chaussures de sorcier", 1100),
        ],
        is_local_player: false,
    },
    PlayerFixture {
        champion: "Kai'Sa",
        team: "CHAOS",
        role: "BOTTOM",
        level: 10,
        kda: (2, 2, 4),
        creep_score: 128,
        summoners: ["Saut éclair", "Barrière"],
        items: &[
            item_fix(3087, "Poignard de Statikk", 2700),
            item_fix(3115, "Dent de Nashor", 2900),
            item_fix(1052, "Tome d'amplification", 400),
        ],
        is_local_player: false,
    },
    PlayerFixture {
        champion: "Nautilus",
        team: "CHAOS",
        role: "UTILITY",
        level: 8,
        kda: (0, 4, 8),
        creep_score: 22,
        summoners: ["Saut éclair", "Embrasement"],
        items: &[
            item_fix(3190, "Médaillon de l'Iron Solari", 2200),
            item_fix(3111, "Sandales de Mercure", 1300),
        ],
        is_local_player: false,
    },
];

const ARAM_PLAYERS: &[PlayerFixture] = &[
    PlayerFixture {
        champion: "Lux",
        team: "ORDER",
        role: "ARAM",
        level: 13,
        kda: (7, 4, 15),
        creep_score: 48,
        summoners: ["Saut éclair", "Marquage"],
        items: &[
            item_fix(6655, "Compagnon de Luden", 2850),
            item_fix(3020, "Chaussures de sorcier", 1100),
            item_fix(4628, "Concentration lointaine", 2700),
        ],
        is_local_player: true,
    },
    PlayerFixture {
        champion: "Ornn",
        team: "ORDER",
        role: "ARAM",
        level: 13,
        kda: (2, 5, 19),
        creep_score: 35,
        summoners: ["Saut éclair", "Marquage"],
        items: &[
            item_fix(2051, "Corne du gardien", 950),
            item_fix(3084, "Cœuracier", 3000),
            item_fix(3111, "Sandales de Mercure", 1300),
        ],
        is_local_player: false,
    },
    PlayerFixture {
        champion: "Soraka",
        team: "CHAOS",
        role: "ARAM",
        level: 13,
        kda: (2, 3, 21),
        creep_score: 19,
        summoners: ["Saut éclair", "Clarté"],
        items: &[
            item_fix(6617, "Régénérateur de pierre de lune", 2200),
            item_fix(3083, "Armure de Warmog", 3100),
        ],
        is_local_player: false,
    },
    PlayerFixture {
        champion: "Dr. Mundo",
        team: "CHAOS",
        role: "ARAM",
        level: 14,
        kda: (8, 4, 10),
        creep_score: 52,
        summoners: ["Saut éclair", "Marquage"],
        items: &[
            item_fix(3084, "Cœuracier", 3000),
            item_fix(3065, "Visage spirituel", 2700),
            item_fix(3111, "Sandales de Mercure", 1300),
        ],
        is_local_player: false,
    },
];

const MAYHEM_PLAYERS: &[PlayerFixture] = &[
    PlayerFixture {
        champion: "Jinx",
        team: "ORDER",
        role: "MAYHEM",
        level: 14,
        kda: (11, 5, 14),
        creep_score: 64,
        summoners: ["Saut éclair", "Fantôme"],
        items: &[
            item_fix(3032, "Flèches sauvages de Yun Tal", 3000),
            item_fix(3085, "Ouragan de Runaan", 2650),
            item_fix(3006, "Jambières du berzerker", 1100),
        ],
        is_local_player: true,
    },
    PlayerFixture {
        champion: "Lulu",
        team: "ORDER",
        role: "MAYHEM",
        level: 13,
        kda: (1, 4, 24),
        creep_score: 20,
        summoners: ["Saut éclair", "Épuisement"],
        items: &[
            item_fix(3504, "Encensoir ardent", 2200),
            item_fix(3158, "Bottes de lucidité", 900),
        ],
        is_local_player: false,
    },
    PlayerFixture {
        champion: "Zed",
        team: "CHAOS",
        role: "MAYHEM",
        level: 15,
        kda: (13, 6, 8),
        creep_score: 55,
        summoners: ["Saut éclair", "Marquage"],
        items: &[
            item_fix(6697, "Hubris", 3000),
            item_fix(6692, "Éclipse", 2900),
            item_fix(3158, "Bottes de lucidité", 900),
        ],
        is_local_player: false,
    },
    PlayerFixture {
        champion: "Tahm Kench",
        team: "CHAOS",
        role: "MAYHEM",
        level: 14,
        kda: (5, 5, 16),
        creep_score: 44,
        summoners: ["Saut éclair", "Marquage"],
        items: &[
            item_fix(3084, "Cœuracier", 3000),
            item_fix(3068, "Égide solaire", 2700),
        ],
        is_local_player: false,
    },
];

fn materialize_players(fixtures: &[PlayerFixture]) -> Vec<PlayerSnapshot> {
    fixtures
        .iter()
        .map(|entry| {
            let items: Vec<ItemSnapshot> = entry
                .items
                .iter()
                .map(|it| ItemSnapshot {
                    id: it.id,
                    name: String::from(it.name),
                    total_gold: it.total_gold,
                })
                .collect();
            let equipped_gold = items.iter().map(|it| it.total_gold).sum();
            let secondary_rune_tree = matches!(entry.champion, "Syndra" | "Nautilus")
                .then(|| String::from("Inspiration"));
            let keystone_rune =
                (entry.champion == "Syndra").then(|| String::from("Comète arcanique"));
            PlayerSnapshot {
                champion: String::from(entry.champion),
                team: String::from(entry.team),
                role: String::from(entry.role),
                level: entry.level,
                kills: entry.kda.0,
                deaths: entry.kda.1,
                assists: entry.kda.2,
                creep_score: entry.creep_score,
                summoners: [
                    String::from(entry.summoners[0]),
                    String::from(entry.summoners[1]),
                ],
                items,
                equipped_gold,
                is_local_player: entry.is_local_player,
                keystone_rune,
                secondary_rune_tree,
                is_dead: false,
                respawn_timer_sec: 0,
            }
        })
        .collect()
}

fn pick(role: &str, champion: &str, is_local_player: bool) -> DraftPick {
    DraftPick {
        role: String::from(role),
        champion: String::from(champion),
        is_local_player,
    }
}

fn augment(id: &str, name: &str, tier: &str, summary: &str) -> MayhemAugmentSnapshot {
    MayhemAugmentSnapshot {
        id: String::from(id),
        name: String::from(name),
        tier: String::from(tier),
        summary: String::from(summary),
    }
}

pub(super) fn compute_team_gold_diff(players: &[PlayerSnapshot]) -> i32 {
    let allies: i64 = players
        .iter()
        .filter(|player| player.team == "ORDER")
        .map(|player| i64::from(player.equipped_gold))
        .sum();
    let enemies: i64 = players
        .iter()
        .filter(|player| player.team == "CHAOS")
        .map(|player| i64::from(player.equipped_gold))
        .sum();
    i32::try_from(allies - enemies).unwrap_or(0)
}

pub(super) fn build_champ_select_ranked() -> AppSnapshot {
    AppSnapshot {
        phase: AppPhase::ChampSelect,
        game_mode: Some(GameMode::RankedSolo),
        active_scenario: MockScenarioId::ChampSelectRanked,
        is_mock: true,
        champ_select: Some(ChampSelectState {
            local_champion: String::from("Ahri"),
            local_champion_id: 103,
            assigned_role: String::from("MID"),
            detected_opponent: String::from("Syndra"),
            detected_opponent_id: Some(134),
            rune_page_name: String::from("Scio • Ahri vs Syndra (Électrocution)"),
            runes_imported: false,
            item_set_name: String::new(),
            item_set_imported: false,
            allies: vec![
                pick("TOP", "Renekton", false),
                pick("JUNGLE", "Viego", false),
                pick("MID", "Ahri", true),
                pick("BOTTOM", "Jinx", false),
                pick("UTILITY", "Thresh", false),
            ],
            enemies: vec![
                pick("TOP", "Aatrox", false),
                pick("JUNGLE", "Vi", false),
                pick("MID", "Syndra", false),
                pick("BOTTOM", "Kai'Sa", false),
                pick("UTILITY", "Nautilus", false),
            ],
            bans: vec![
                String::from("Zed"),
                String::from("Yone"),
                String::from("LeBlanc"),
                String::from("Lulu"),
            ],
            spells: [4, 14],
            ..ChampSelectState::default()
        }),
        in_game: None,
        last_event_note: Some(String::from("Draft Ranked détectée — vis-à-vis Syndra")),
    }
}

pub(super) fn build_champ_select_aram() -> AppSnapshot {
    AppSnapshot {
        phase: AppPhase::ChampSelect,
        game_mode: Some(GameMode::Aram),
        active_scenario: MockScenarioId::ChampSelectAram,
        is_mock: true,
        champ_select: Some(ChampSelectState {
            local_champion: String::from("Jinx"),
            local_champion_id: 222,
            assigned_role: String::from("ARAM"),
            detected_opponent: String::from("Composition adverse"),
            rune_page_name: String::from("Scio • Jinx"),
            allies: vec![
                pick("ARAM", "Yasuo", false),
                pick("ARAM", "Zed", false),
                pick("ARAM", "Jinx", true),
                pick("ARAM", "Kai'Sa", false),
                pick("ARAM", "Yone", false),
            ],
            bench: vec![103, 516, 99, 111],
            spells: [4, 32],
            ..ChampSelectState::default()
        }),
        in_game: None,
        last_event_note: Some(String::from("ARAM détecté — banc de champions disponible")),
    }
}

fn rift_objectives() -> Vec<ObjectiveTimerSnapshot> {
    vec![
        ObjectiveTimerSnapshot {
            name: String::from("Dragon infernal"),
            seconds_until_spawn: 55,
            status: String::from("Respawn"),
        },
        ObjectiveTimerSnapshot {
            name: String::from("Héraut de la Faille"),
            seconds_until_spawn: 40,
            status: String::from("Rappel imminent"),
        },
        ObjectiveTimerSnapshot {
            name: String::from("Baron Nashor"),
            seconds_until_spawn: 340,
            status: String::from("Verrouillé"),
        },
    ]
}

pub(super) fn build_in_game_rift() -> AppSnapshot {
    let players = materialize_players(RIFT_PLAYERS);
    let team_gold_diff = compute_team_gold_diff(&players);

    AppSnapshot {
        phase: AppPhase::InGame,
        game_mode: Some(GameMode::RankedSolo),
        active_scenario: MockScenarioId::InGameRift,
        is_mock: true,
        champ_select: None,
        in_game: Some(InGameState {
            rune_perk_ids: vec![8112, 8139, 8138, 8106, 8226, 8210],
            game_time_sec: 860,
            active_champion: String::from("Ahri"),
            current_gold: 1420,
            free_item_slots: 3,
            at_fountain: false,
            in_combat: false,
            is_dead: false,
            team_gold_diff,
            players,
            objectives: rift_objectives(),
            events_summary: MatchEventsSummary::default(),
            aram_modifiers: None,
            mayhem: None,
            skill_ranks: Some(SkillRanks {
                q: 5,
                w: 1,
                e: 2,
                r: 2,
            }),
            active_timers: vec![ActiveTimerSnapshot {
                kind: ActiveTimerKind::Inhibitor,
                label: String::from("Inhib bot"),
                favors_ally: true,
                seconds_remaining: 180,
            }],
            spike_alerts: Vec::new(),
            timeline: Vec::new(),
            champion_stats: Some(ChampionStatsSnapshot {
                attack_damage: 76.0,
                ability_power: 105.0,
                attack_speed: 0.72,
                crit_chance: 0.0,
                crit_damage: 1.75,
                ability_haste: 20.0,
                max_health: 1710.0,
                armor: 62.0,
                magic_resist: 42.0,
                lethality: 0.0,
                armor_pen_pct: 0.0,
                magic_pen_flat: 12.0,
                magic_pen_pct: 0.0,
            }),
        }),
        last_event_note: Some(String::from("Faille 14:20 — Syndra 6/1 + Kai'Sa AP")),
    }
}

pub(super) fn build_in_game_aram() -> AppSnapshot {
    let players = materialize_players(ARAM_PLAYERS);
    let team_gold_diff = compute_team_gold_diff(&players);

    AppSnapshot {
        phase: AppPhase::InGame,
        game_mode: Some(GameMode::Aram),
        active_scenario: MockScenarioId::InGameAram,
        is_mock: true,
        champ_select: None,
        in_game: Some(InGameState {
            rune_perk_ids: vec![8229, 8226, 8210, 8237, 8345, 8347],
            game_time_sec: 720,
            active_champion: String::from("Lux"),
            current_gold: 1150,
            free_item_slots: 3,
            at_fountain: true,
            in_combat: false,
            is_dead: false,
            team_gold_diff,
            players,
            objectives: Vec::new(),
            events_summary: MatchEventsSummary::default(),
            aram_modifiers: Some(AramModifiersSnapshot {
                dmg_dealt: 0.90,
                dmg_taken: 1.05,
                healing: 1.00,
                shielding: 0.85,
                ability_haste: -10,
                summoner_haste: 70,
            }),
            mayhem: None,
            skill_ranks: None,
            active_timers: Vec::new(),
            spike_alerts: Vec::new(),
            timeline: Vec::new(),
            champion_stats: Some(ChampionStatsSnapshot {
                attack_damage: 71.0,
                ability_power: 190.0,
                attack_speed: 0.66,
                crit_chance: 0.0,
                crit_damage: 1.75,
                ability_haste: 35.0,
                max_health: 1500.0,
                armor: 54.0,
                magic_resist: 41.0,
                lethality: 0.0,
                armor_pen_pct: 0.0,
                magic_pen_flat: 12.0,
                magic_pen_pct: 0.0,
            }),
        }),
        last_event_note: Some(String::from("ARAM 12:00 — +70 Summoner Haste actif")),
    }
}

fn initial_mayhem_state() -> MayhemStateSnapshot {
    MayhemStateSnapshot {
        picked_augments: vec![augment(
            "tap_dancer",
            "Danseur de claquettes",
            "Prismatique",
            "Vitesse de déplacement et vitesse d'attaque cumulables",
        )],
        offered_augments: vec![
            augment(
                "scoped_weapons",
                "Armes à lunette",
                "Or",
                "+75 portée d'attaque à distance",
            ),
            augment(
                "dual_wield",
                "Ambidextrie",
                "Prismatique",
                "Double attaque à effets réduits",
            ),
            augment(
                "celestial_body",
                "Corps céleste",
                "Or",
                "+1 000 PV, -10 % dégâts infligés",
            ),
        ],
        rerolls_remaining: 2,
        cards: mayhem_cards(2),
        detection_note: None,
    }
}

pub(super) fn mayhem_cards(rerolls_remaining: u8) -> Vec<OfferedCard> {
    [315, 500, 684]
        .into_iter()
        .zip(0..)
        .map(|(center_permille, slot)| OfferedCard {
            center_permille,
            width_permille: 167,
            reroll_available: slot < rerolls_remaining,
        })
        .collect()
}

pub(super) fn build_in_game_mayhem() -> AppSnapshot {
    let players = materialize_players(MAYHEM_PLAYERS);
    let team_gold_diff = compute_team_gold_diff(&players);

    AppSnapshot {
        phase: AppPhase::InGame,
        game_mode: Some(GameMode::AramMayhem),
        active_scenario: MockScenarioId::InGameMayhem,
        is_mock: true,
        champ_select: None,
        in_game: Some(InGameState {
            rune_perk_ids: vec![8008, 8009, 9104, 8014, 8139, 8135],
            game_time_sec: 690,
            active_champion: String::from("Jinx"),
            current_gold: 1650,
            free_item_slots: 3,
            at_fountain: true,
            in_combat: false,
            is_dead: false,
            team_gold_diff,
            players,
            objectives: Vec::new(),
            events_summary: MatchEventsSummary::default(),
            aram_modifiers: Some(AramModifiersSnapshot {
                dmg_dealt: 0.95,
                dmg_taken: 1.05,
                healing: 1.00,
                shielding: 1.00,
                ability_haste: 0,
                summoner_haste: 70,
            }),
            mayhem: Some(initial_mayhem_state()),
            skill_ranks: None,
            active_timers: Vec::new(),
            spike_alerts: Vec::new(),
            timeline: Vec::new(),
            champion_stats: Some(ChampionStatsSnapshot {
                attack_damage: 150.0,
                ability_power: 0.0,
                attack_speed: 1.45,
                crit_chance: 0.5,
                crit_damage: 1.75,
                ability_haste: 0.0,
                max_health: 1880.0,
                armor: 60.0,
                magic_resist: 43.0,
                lethality: 0.0,
                armor_pen_pct: 0.0,
                magic_pen_flat: 0.0,
                magic_pen_pct: 0.0,
            }),
        }),
        last_event_note: Some(String::from(
            "ARAM: Mayhem — tirage de 3 augments disponible",
        )),
    }
}

pub(super) fn reroll_pool(rerolls_left_after: u8) -> Vec<MayhemAugmentSnapshot> {
    if rerolls_left_after == 1 {
        return vec![
            augment(
                "symphony_of_war",
                "Symphonie de la guerre",
                "Prismatique",
                "Tempo mortel + Conquérant simultanés",
            ),
            augment(
                "vulnerability",
                "Vulnérabilité",
                "Or",
                "Objets et dégâts sur la durée peuvent crit",
            ),
            augment("deft", "Agile", "Argent", "+60 % vitesse d'attaque"),
        ];
    }

    vec![
        augment(
            "jeweled_gauntlet",
            "Gantelet précieux",
            "Prismatique",
            "Les compétences peuvent infliger des coups critiques",
        ),
        augment(
            "lightning_strikes",
            "Frappes éclair",
            "Or",
            "Vitesse d'attaque bonus convertie en dégâts à l'impact",
        ),
        augment(
            "witchful_thinking",
            "Pensée magique",
            "Argent",
            "+70 puissance",
        ),
    ]
}
