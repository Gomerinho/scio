use crate::state::{
    ActiveTimerKind, ActiveTimerSnapshot, AppPhase, AppSnapshot, AramModifiersSnapshot,
    ChampSelectState, ChampionStatsSnapshot, DraftPick, GameMode, InGameState, ItemSnapshot,
    MayhemAugmentSnapshot, MayhemStateSnapshot, MockScenarioId, ObjectiveTimerSnapshot,
    OfferedCard, PlayerSnapshot, SkillRanks,
};

const RIFT_PLAYERS: &str = "\
Renekton|O|TOP|11|2,2,3,118|Saut éclair,Téléportation|3071:Couperet noir:3000;3047:Coques en acier:1200
Viego|O|JUNGLE|10|3,3,4,104|Saut éclair,Châtiment|6672:Tueur de krakens:3100;3006:Jambières du berzerker:1100
Ahri|O|MID|11|3,2,4,126|Saut éclair,Embrasement|3118:Malignité:2700;3020:Chaussures de sorcier:1100;1056:Anneau de Doran:400|*
Jinx|O|BOTTOM|10|2,3,2,121|Saut éclair,Barrière|3032:Flèches sauvages de Yun Tal:3000;3006:Jambières du berzerker:1100
Thresh|O|UTILITY|8|0,3,7,24|Saut éclair,Embrasement|3190:Médaillon de l'Iron Solari:2200;3117:Bottes de mobilité:900
Aatrox|C|TOP|11|3,1,2,124|Saut éclair,Téléportation|6610:Ciel éventré:3100;3047:Coques en acier:1200;1036:Épée longue:350
Vi|C|JUNGLE|10|2,2,6,98|Saut éclair,Châtiment|6610:Ciel éventré:3100;3111:Sandales de Mercure:1300
Syndra|C|MID|12|6,1,3,141|Saut éclair,Téléportation|6655:Compagnon de Luden:2850;4645:Flamme-ombre:3200;3020:Chaussures de sorcier:1100
Kai'Sa|C|BOTTOM|10|2,2,4,128|Saut éclair,Barrière|3087:Poignard de Statikk:2700;3115:Dent de Nashor:2900;1052:Tome d'amplification:400
Nautilus|C|UTILITY|8|0,4,8,22|Saut éclair,Embrasement|3190:Médaillon de l'Iron Solari:2200;3111:Sandales de Mercure:1300";

const ARAM_PLAYERS: &str = "\
Lux|O|ARAM|13|7,4,15,48|Saut éclair,Marquage|6655:Compagnon de Luden:2850;3020:Chaussures de sorcier:1100;4628:Concentration lointaine:2700|*
Ornn|O|ARAM|13|2,5,19,35|Saut éclair,Marquage|2051:Corne du gardien:950;3084:Cœuracier:3000;3111:Sandales de Mercure:1300
Soraka|C|ARAM|13|2,3,21,19|Saut éclair,Clarté|6617:Régénérateur de pierre de lune:2200;3083:Armure de Warmog:3100
Dr. Mundo|C|ARAM|14|8,4,10,52|Saut éclair,Marquage|3084:Cœuracier:3000;3065:Visage spirituel:2700;3111:Sandales de Mercure:1300";

const MAYHEM_PLAYERS: &str = "\
Jinx|O|MAYHEM|14|11,5,14,64|Saut éclair,Fantôme|3032:Flèches sauvages de Yun Tal:3000;3085:Ouragan de Runaan:2650;3006:Jambières du berzerker:1100|*
Lulu|O|MAYHEM|13|1,4,24,20|Saut éclair,Épuisement|3504:Encensoir ardent:2200;3158:Bottes de lucidité:900
Zed|C|MAYHEM|15|13,6,8,55|Saut éclair,Marquage|6697:Hubris:3000;6692:Éclipse:2900;3158:Bottes de lucidité:900
Tahm Kench|C|MAYHEM|14|5,5,16,44|Saut éclair,Marquage|3084:Cœuracier:3000;3068:Égide solaire:2700";

fn materialize_players(table: &str) -> Vec<PlayerSnapshot> {
    table.lines().map(parse_player).collect()
}

fn parse_player(line: &str) -> PlayerSnapshot {
    let mut parts = line.split('|');
    let champion = String::from(parts.next().unwrap_or_default());
    let team = String::from(match parts.next().unwrap_or("O") {
        "C" => "CHAOS",
        _ => "ORDER",
    });
    let role = String::from(parts.next().unwrap_or_default());
    let level = parts.next().and_then(|s| s.parse().ok()).unwrap_or(1);
    let mut k = parts.next().unwrap_or_default().split(',');
    let n = |v: Option<&str>| v.and_then(|s| s.parse().ok()).unwrap_or(0);
    let (kills, deaths, assists, creep_score) =
        (n(k.next()), n(k.next()), n(k.next()), n(k.next()));
    let mut s = parts.next().unwrap_or_default().split(',');
    let summoners = [
        String::from(s.next().unwrap_or_default()),
        String::from(s.next().unwrap_or_default()),
    ];
    let items: Vec<ItemSnapshot> = parts
        .next()
        .unwrap_or_default()
        .split(';')
        .filter(|entry| !entry.is_empty())
        .filter_map(|entry| {
            let mut f = entry.split(':');
            Some(ItemSnapshot {
                id: f.next()?.parse().ok()?,
                name: String::from(f.next()?),
                total_gold: f.next()?.parse().ok()?,
            })
        })
        .collect();
    let equipped_gold = items.iter().map(|item| item.total_gold).sum();
    let is_local_player = parts.next() == Some("*");
    PlayerSnapshot {
        champion,
        team,
        role,
        level,
        kills,
        deaths,
        assists,
        creep_score,
        summoners,
        items,
        equipped_gold,
        is_local_player,
        ..PlayerSnapshot::default()
    }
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
    let sum = |team: &str| -> i64 {
        players
            .iter()
            .filter(|p| p.team == team)
            .map(|p| i64::from(p.equipped_gold))
            .sum()
    };
    i32::try_from(sum("ORDER") - sum("CHAOS")).unwrap_or(0)
}

fn in_game_snapshot(
    game_mode: GameMode,
    active_scenario: MockScenarioId,
    in_game: InGameState,
    note: &str,
) -> AppSnapshot {
    AppSnapshot {
        phase: AppPhase::InGame,
        game_mode: Some(game_mode),
        active_scenario,
        is_mock: true,
        champ_select: None,
        in_game: Some(in_game),
        last_event_note: Some(String::from(note)),
    }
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
            bans: ["Zed", "Yone", "LeBlanc", "Lulu"]
                .into_iter()
                .map(String::from)
                .collect(),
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
            allies: ["Yasuo", "Zed", "Jinx", "Kai'Sa", "Yone"]
                .into_iter()
                .map(|c| pick("ARAM", c, c == "Jinx"))
                .collect(),
            bench: vec![103, 516, 99, 111],
            spells: [4, 32],
            ..ChampSelectState::default()
        }),
        in_game: None,
        last_event_note: Some(String::from("ARAM détecté — banc de champions disponible")),
    }
}

pub(super) fn build_in_game_rift() -> AppSnapshot {
    let players = materialize_players(RIFT_PLAYERS);
    let team_gold_diff = compute_team_gold_diff(&players);
    let obj = |name: &str, seconds_until_spawn, status: &str| ObjectiveTimerSnapshot {
        name: String::from(name),
        seconds_until_spawn,
        status: String::from(status),
    };
    in_game_snapshot(
        GameMode::RankedSolo,
        MockScenarioId::InGameRift,
        InGameState {
            rune_perk_ids: vec![8112, 8139, 8138, 8106, 8226, 8210],
            game_time_sec: 860,
            active_champion: String::from("Ahri"),
            current_gold: 1420,
            free_item_slots: 3,
            team_gold_diff,
            players,
            objectives: vec![
                obj("Dragon infernal", 55, "Respawn"),
                obj("Héraut de la Faille", 40, "Rappel imminent"),
                obj("Baron Nashor", 340, "Verrouillé"),
            ],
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
            champion_stats: Some(ChampionStatsSnapshot {
                attack_damage: 76.0,
                ability_power: 105.0,
                attack_speed: 0.72,
                crit_damage: 1.75,
                ability_haste: 20.0,
                max_health: 1710.0,
                armor: 62.0,
                magic_resist: 42.0,
                magic_pen_flat: 12.0,
                ..ChampionStatsSnapshot::default()
            }),
            ..InGameState::default()
        },
        "Faille 14:20 — Syndra 6/1 + Kai'Sa AP",
    )
}

pub(super) fn build_in_game_aram() -> AppSnapshot {
    let players = materialize_players(ARAM_PLAYERS);
    let team_gold_diff = compute_team_gold_diff(&players);
    in_game_snapshot(
        GameMode::Aram,
        MockScenarioId::InGameAram,
        InGameState {
            rune_perk_ids: vec![8229, 8226, 8210, 8237, 8345, 8347],
            game_time_sec: 720,
            active_champion: String::from("Lux"),
            current_gold: 1150,
            free_item_slots: 3,
            at_fountain: true,
            team_gold_diff,
            players,
            aram_modifiers: Some(AramModifiersSnapshot {
                dmg_dealt: 0.90,
                dmg_taken: 1.05,
                healing: 1.00,
                shielding: 0.85,
                ability_haste: -10,
                summoner_haste: 70,
            }),
            champion_stats: Some(ChampionStatsSnapshot {
                attack_damage: 71.0,
                ability_power: 190.0,
                attack_speed: 0.66,
                crit_damage: 1.75,
                ability_haste: 35.0,
                max_health: 1500.0,
                armor: 54.0,
                magic_resist: 41.0,
                magic_pen_flat: 12.0,
                ..ChampionStatsSnapshot::default()
            }),
            ..InGameState::default()
        },
        "ARAM 12:00 — +70 Summoner Haste actif",
    )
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

pub(super) fn build_in_game_mayhem() -> AppSnapshot {
    let players = materialize_players(MAYHEM_PLAYERS);
    let team_gold_diff = compute_team_gold_diff(&players);
    in_game_snapshot(
        GameMode::AramMayhem,
        MockScenarioId::InGameMayhem,
        InGameState {
            rune_perk_ids: vec![8008, 8009, 9104, 8014, 8139, 8135],
            game_time_sec: 690,
            active_champion: String::from("Jinx"),
            current_gold: 1650,
            free_item_slots: 3,
            at_fountain: true,
            team_gold_diff,
            players,
            aram_modifiers: Some(AramModifiersSnapshot {
                dmg_dealt: 0.95,
                dmg_taken: 1.05,
                healing: 1.00,
                shielding: 1.00,
                ability_haste: 0,
                summoner_haste: 70,
            }),
            mayhem: Some(initial_mayhem_state()),
            champion_stats: Some(ChampionStatsSnapshot {
                attack_damage: 150.0,
                attack_speed: 1.45,
                crit_chance: 0.5,
                crit_damage: 1.75,
                max_health: 1880.0,
                armor: 60.0,
                magic_resist: 43.0,
                ..ChampionStatsSnapshot::default()
            }),
            ..InGameState::default()
        },
        "ARAM: Mayhem — tirage de 3 augments disponible",
    )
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
