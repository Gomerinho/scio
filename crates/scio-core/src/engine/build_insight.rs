use serde::{Deserialize, Serialize};

use crate::data::types::{FunctionalTag, ItemEntry, PatchDatabase};
use crate::meta::types::{BuildVariant, LOW_SAMPLE_THRESHOLD};

const AXIS_GAP: f32 = 500.0;
const GOLD_GAP: i64 = 250;
const WIN_RATE_GAP: f32 = 0.01;
const RARE_PICK_RATE: f32 = 0.05;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildInsight {
    pub style: String,
    pub signature_items: Vec<String>,
    pub pros: Vec<String>,
    pub cons: Vec<String>,
}

#[derive(Debug, Clone, Copy, Default)]
struct Profile {
    physical: f32,
    crit: f32,
    attack_speed: f32,
    lethality: f32,
    magic: f32,
    defense: f32,
    haste: f32,
    sustain: f32,
    mobility: f32,
    mana: f32,
    heal: f32,
}

impl Profile {
    fn damage(&self) -> f32 {
        self.physical + self.crit + self.attack_speed + self.lethality + self.magic
    }

    fn add(&mut self, entry: &ItemEntry) {
        let s = &entry.stats;
        self.physical = s.ad.mul_add(35.0, self.physical);
        self.crit = s.crit_chance.mul_add(4000.0, self.crit);
        self.attack_speed = s.attack_speed.mul_add(2500.0, self.attack_speed);
        self.lethality += s.lethality.mul_add(30.0, s.armor_pen_pct * 4000.0);
        self.magic += s.ap.mul_add(
            20.0,
            s.magic_pen_flat.mul_add(31.0, s.magic_pen_pct * 4000.0),
        );
        self.defense += s.hp.mul_add(2.67, s.armor.mul_add(20.0, s.mr * 18.0));
        self.haste = s.ability_haste.mul_add(26.67, self.haste);
        self.sustain += s.lifesteal.mul_add(3750.0, s.omnivamp * 4000.0);
        self.mobility += s.move_speed_flat.mul_add(12.0, s.move_speed_pct * 4000.0);
        self.mana += s.mana;
        self.heal = s.heal_shield_power.mul_add(6000.0, self.heal);
    }

    fn axes(&self) -> [f32; 5] {
        [
            self.damage(),
            self.defense,
            self.haste,
            self.sustain,
            self.mobility,
        ]
    }
}

const AXIS_LABELS: [(&str, &str); 5] = [
    ("Plus de dégâts", "Moins de dégâts"),
    ("Plus résistant (PV / armure / RM)", "Plus fragile"),
    (
        "Plus d'accélération de compétences",
        "Moins d'accélération de compétences",
    ),
    (
        "Plus de sustain (vol de vie / omnivamp)",
        "Moins de sustain",
    ),
    ("Plus mobile", "Moins mobile"),
];

const TAG_GROUPS: [(&[FunctionalTag], &str, &str); 4] = [
    (
        &[FunctionalTag::AntiHeal],
        "Anti-soin inclus",
        "Pas d'anti-soin",
    ),
    (
        &[
            FunctionalTag::AntiArmor,
            FunctionalTag::AntiHpTank,
            FunctionalTag::AntiMr,
            FunctionalTag::AntiShield,
        ],
        "Efficace contre les tanks",
        "Moins efficace contre les tanks",
    ),
    (
        &[
            FunctionalTag::SpellShield,
            FunctionalTag::Stasis,
            FunctionalTag::AntiBurstAd,
            FunctionalTag::AntiBurstAp,
        ],
        "Protection contre le burst",
        "Moins de protection contre le burst",
    ),
    (
        &[FunctionalTag::AntiCc, FunctionalTag::Tenacity],
        "Résiste mieux aux contrôles",
        "Plus vulnérable aux contrôles",
    ),
];

fn items<'a>(core: &'a [u32], db: &'a PatchDatabase) -> impl Iterator<Item = &'a ItemEntry> {
    core.iter().filter_map(|&id| db.item(id))
}

fn profile_of(core: &[u32], db: &PatchDatabase) -> Profile {
    let mut profile = Profile::default();
    for entry in items(core, db) {
        profile.add(entry);
    }
    profile
}

fn gold_of(core: &[u32], db: &PatchDatabase) -> i64 {
    items(core, db)
        .map(|entry| i64::from(entry.gold.total))
        .sum()
}

fn offense_flavor(p: &Profile) -> &'static str {
    let physical = p.physical + p.crit + p.attack_speed + p.lethality;
    if p.magic > physical {
        return "Burst magique (AP)";
    }
    if p.crit >= physical * 0.25 {
        return "Critique / DPS";
    }
    if p.lethality >= physical * 0.2 {
        return "Létalité / burst";
    }
    if p.attack_speed >= physical * 0.25 {
        return "On-hit / vitesse d'attaque";
    }
    "Dégâts physiques"
}

fn style_of(p: &Profile) -> String {
    let total = p.damage() + p.defense;
    if total <= 0.0 {
        return String::from("Utilitaire");
    }
    let defense_share = p.defense / total;
    if defense_share >= 0.55 {
        return String::from("Tank");
    }
    let flavor = offense_flavor(p);
    if defense_share >= 0.3 {
        return format!("Bruiser — {flavor}");
    }
    String::from(flavor)
}

fn magic_name(p: &Profile, core: &[u32], db: &PatchDatabase, defense_share: f32) -> &'static str {
    let tagged = |tag: FunctionalTag| items(core, db).any(|entry| entry.tags.contains(&tag));
    if p.heal >= p.magic * 0.35 {
        "ENCHANTEUR"
    } else if tagged(FunctionalTag::OnHit) || p.attack_speed >= p.magic * 0.15 {
        "ON-HIT AP"
    } else if tagged(FunctionalTag::Burn) {
        "AP BRÛLURE"
    } else if defense_share >= 0.25 {
        "AP RÉSISTANT"
    } else {
        "BURST AP"
    }
}

fn physical_name(
    p: &Profile,
    core: &[u32],
    db: &PatchDatabase,
    (physical, defense_share): (f32, f32),
) -> &'static str {
    let crit_items = items(core, db).filter(|e| e.stats.crit_chance >= 0.15);
    let lethal_items = items(core, db).filter(|e| e.stats.lethality >= 8.0);
    let on_hit = if p.magic >= 2000.0 {
        "ON-HIT AP"
    } else {
        "ON-HIT"
    };
    if defense_share >= 0.3 {
        "BRUISER"
    } else if crit_items.count() >= 2 || p.crit >= physical * 0.25 {
        "CRITIQUE"
    } else if p.attack_speed >= physical * 0.25 {
        on_hit
    } else if lethal_items.count() >= 2 || p.lethality >= physical * 0.2 {
        "BURST AD"
    } else if p.haste + p.mana >= physical * 0.15 {
        "SORTS AD"
    } else {
        "DÉGÂTS AD"
    }
}

#[must_use]
pub fn page_name(core: &[u32], db: &PatchDatabase) -> String {
    let p = profile_of(core, db);
    let total = p.damage() + p.defense;
    if total <= 0.0 {
        return String::from("DÉGÂTS AD");
    }
    let defense_share = p.defense / total;
    let physical = p.physical + p.crit + p.attack_speed + p.lethality;
    let name = if defense_share >= 0.55 {
        "TANK"
    } else if p.magic > physical {
        magic_name(&p, core, db, defense_share)
    } else {
        physical_name(&p, core, db, (physical, defense_share))
    };
    String::from(name)
}

#[must_use]
pub fn build_style(core: &[u32], db: &PatchDatabase) -> String {
    style_of(&profile_of(core, db))
}

fn mean(values: impl Iterator<Item = f32>) -> f32 {
    let (sum, count) = values.fold((0.0_f32, 0.0_f32), |(s, c), v| (s + v, c + 1.0));
    if count > 0.0 { sum / count } else { 0.0 }
}

#[must_use]
pub fn decimal_fr(value: f32, precision: usize) -> String {
    format!("{value:.precision$}").replace('.', ",")
}

struct Comparison<'a> {
    variant: &'a BuildVariant,
    others: Vec<&'a BuildVariant>,
    db: &'a PatchDatabase,
}

impl Comparison<'_> {
    fn win_rate(&self, pros: &mut Vec<String>, cons: &mut Vec<String>) {
        let delta = self.variant.win_rate - mean(self.others.iter().map(|o| o.win_rate));
        let gap = (delta * 100.0).abs();
        let pts = decimal_fr(gap, 1);
        let unit = if gap < 2.0 { "pt" } else { "pts" };
        if delta >= WIN_RATE_GAP {
            pros.push(format!(
                "+{pts}\u{a0}{unit} de victoire face aux autres builds"
            ));
        } else if delta <= -WIN_RATE_GAP {
            cons.push(format!(
                "−{pts}\u{a0}{unit} de victoire face aux autres builds"
            ));
        }
    }

    fn popularity(&self, pros: &mut Vec<String>, cons: &mut Vec<String>) {
        let pick = self.variant.pick_rate;
        let pct = decimal_fr(pick * 100.0, 1);
        if pick > 0.0 && self.others.iter().all(|o| o.pick_rate < pick) {
            pros.push(format!("Le plus joué ({pct}\u{202f}%), donc éprouvé"));
        } else if pick > 0.0 && pick < RARE_PICK_RATE {
            cons.push(format!("Peu joué ({pct}\u{202f}%), moins éprouvé"));
        }
        if self.variant.games > 0 && self.variant.games < LOW_SAMPLE_THRESHOLD {
            cons.push(String::from("Échantillon faible, victoires peu fiables"));
        }
    }

    fn cost(&self, pros: &mut Vec<String>, cons: &mut Vec<String>) {
        let own = gold_of(&self.variant.core_items, self.db);
        let others: Vec<i64> = self
            .others
            .iter()
            .map(|o| gold_of(&o.core_items, self.db))
            .collect();
        let Ok(count) = i64::try_from(others.len()) else {
            return;
        };
        if count == 0 || own == 0 {
            return;
        }
        let delta = own - others.iter().sum::<i64>() / count;
        if delta <= -GOLD_GAP {
            pros.push(format!(
                "Moins cher (−{} po), pics de puissance plus tôt",
                -delta
            ));
        } else if delta >= GOLD_GAP {
            cons.push(format!(
                "Plus cher (+{delta} po), pics de puissance plus tard"
            ));
        }
    }

    fn axes(&self, pros: &mut Vec<String>, cons: &mut Vec<String>) {
        let own = profile_of(&self.variant.core_items, self.db).axes();
        let others: Vec<[f32; 5]> = self
            .others
            .iter()
            .map(|o| profile_of(&o.core_items, self.db).axes())
            .collect();
        for (idx, (pro, con)) in AXIS_LABELS.iter().enumerate() {
            let delta = own[idx] - mean(others.iter().map(|axes| axes[idx]));
            if delta >= AXIS_GAP {
                pros.push(String::from(*pro));
            } else if delta <= -AXIS_GAP {
                cons.push(String::from(*con));
            }
        }
    }

    fn has_group(&self, core: &[u32], group: &[FunctionalTag]) -> bool {
        items(core, self.db).any(|entry| entry.tags.iter().any(|tag| group.contains(tag)))
    }

    fn tags(&self, pros: &mut Vec<String>, cons: &mut Vec<String>) {
        for (group, pro, con) in TAG_GROUPS {
            let own = self.has_group(&self.variant.core_items, group);
            let in_others: Vec<bool> = self
                .others
                .iter()
                .map(|o| self.has_group(&o.core_items, group))
                .collect();
            if own && !in_others.iter().all(|&has| has) {
                pros.push(String::from(pro));
            } else if !own && in_others.iter().all(|&has| has) {
                cons.push(String::from(con));
            }
        }
    }

    fn signature_items(&self) -> Vec<String> {
        items(&self.variant.core_items, self.db)
            .filter(|entry| {
                self.others
                    .iter()
                    .all(|o| !o.core_items.contains(&entry.id))
            })
            .map(|entry| entry.name.clone())
            .collect()
    }

    fn insight(&self) -> BuildInsight {
        let mut pros = Vec::new();
        let mut cons = Vec::new();
        self.win_rate(&mut pros, &mut cons);
        self.popularity(&mut pros, &mut cons);
        self.cost(&mut pros, &mut cons);
        self.axes(&mut pros, &mut cons);
        self.tags(&mut pros, &mut cons);
        BuildInsight {
            style: build_style(&self.variant.core_items, self.db),
            signature_items: self.signature_items(),
            pros,
            cons,
        }
    }
}

#[must_use]
pub fn describe_build_variants(variants: &[BuildVariant], db: &PatchDatabase) -> Vec<BuildInsight> {
    if variants.len() < 2 {
        return variants
            .iter()
            .map(|v| BuildInsight {
                style: build_style(&v.core_items, db),
                ..BuildInsight::default()
            })
            .collect();
    }
    variants
        .iter()
        .enumerate()
        .map(|(idx, variant)| {
            Comparison {
                variant,
                others: variants
                    .iter()
                    .enumerate()
                    .filter(|(other, _)| *other != idx)
                    .map(|(_, v)| v)
                    .collect(),
                db,
            }
            .insight()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::describe_build_variants;
    use crate::data::builtin::builtin_fallback_db;
    use crate::meta::types::BuildVariant;

    fn variant(core: &[u32], win_rate: f32, pick_rate: f32, games: u32) -> BuildVariant {
        BuildVariant {
            label: String::new(),
            starter_items: Vec::new(),
            boots_items: Vec::new(),
            core_items: core.to_vec(),
            summoner_spells: None,
            win_rate,
            pick_rate,
            games,
            score: 0.0,
        }
    }

    #[test]
    fn contrasts_crit_and_tank_builds_with_symmetric_pros_and_cons() {
        let db = builtin_fallback_db();
        let insights = describe_build_variants(
            &[
                variant(&[6673, 3031], 0.53, 0.40, 20_000),
                variant(&[3068, 3075], 0.50, 0.02, 60),
            ],
            &db,
        );
        let [crit, tank] = insights.as_slice() else {
            return assert_eq!(insights.len(), 2);
        };
        assert_eq!(crit.style, "Critique / DPS");
        assert_eq!(tank.style, "Tank");
        assert!(
            crit.pros
                .iter()
                .any(|p| p.starts_with("+3,0\u{a0}pts de victoire"))
        );
        assert!(crit.pros.iter().any(|p| p.starts_with("Plus de dégâts")));
        assert!(crit.cons.iter().any(|c| c == "Plus fragile"));
        assert!(tank.pros.iter().any(|p| p.starts_with("Plus résistant")));
        assert!(
            tank.cons
                .iter()
                .any(|c| c.starts_with("Échantillon faible"))
        );
        assert!(tank.cons.iter().any(|c| c.starts_with("Peu joué")));
        assert_eq!(tank.signature_items.len(), 2);
    }
}
