use crate::data::types::{ItemEffect, ItemSheet, ItemStatLine, StatKind};

const STAT_KINDS: &[(&str, StatKind)] = &[
    ("dégâts de coup critique", StatKind::CritDamage),
    ("coup critique", StatKind::CritChance),
    ("pénétration d'armure", StatKind::ArmorPen),
    ("létalité", StatKind::ArmorPen),
    ("pénétration magique", StatKind::MagicPen),
    ("dégâts d'attaque", StatKind::AttackDamage),
    ("force adaptative", StatKind::AdaptiveForce),
    ("puissance", StatKind::AbilityPower),
    ("vitesse d'attaque", StatKind::AttackSpeed),
    ("vitesse de déplacement", StatKind::MoveSpeed),
    ("accélération de compétence", StatKind::AbilityHaste),
    ("régénération de base des pv", StatKind::HealthRegen),
    ("régénération de base du mana", StatKind::ManaRegen),
    ("régénération du mana", StatKind::ManaRegen),
    ("régénération des pv", StatKind::HealthRegen),
    ("mana", StatKind::Mana),
    ("vol de vie", StatKind::LifeSteal),
    ("omnivampirisme", StatKind::Omnivamp),
    ("soins et boucliers", StatKind::HealShieldPower),
    ("ténacité", StatKind::Tenacity),
    ("résistance magique", StatKind::MagicResist),
    ("armure", StatKind::Armor),
    ("portée", StatKind::Range),
    ("po toutes les", StatKind::Gold),
];

#[must_use]
pub fn parse_item_sheet(description: &str) -> ItemSheet {
    let (stats, effects) = match (description.find("<stats>"), description.find("</stats>")) {
        (Some(start), Some(end)) if end > start => (
            &description[start + "<stats>".len()..end],
            &description[end + "</stats>".len()..],
        ),
        _ => ("", description),
    };
    ItemSheet {
        stats: stats.split("<br>").filter_map(parse_stat_line).collect(),
        effects: parse_effects(effects),
    }
}

fn parse_stat_line(raw: &str) -> Option<ItemStatLine> {
    let line = clean_text(raw);
    let (value, rest) = line.split_once(' ')?;
    if !value.contains(|ch: char| ch.is_ascii_digit()) {
        return None;
    }
    let label = rest
        .strip_prefix("de ")
        .or_else(|| rest.strip_prefix("d'"))
        .unwrap_or(rest);
    Some(ItemStatLine {
        value: value.to_owned(),
        label: label.to_owned(),
        kind: stat_kind(label),
    })
}

fn stat_kind(label: &str) -> Option<StatKind> {
    let lower = label.to_lowercase();
    if let Some((_, kind)) = STAT_KINDS.iter().find(|(needle, _)| lower.contains(needle)) {
        return Some(*kind);
    }
    lower
        .split_whitespace()
        .any(|word| word == "pv")
        .then_some(StatKind::Health)
}

fn parse_effects(block: &str) -> Vec<ItemEffect> {
    let body =
        remove_section(&remove_section(block, "rules"), "flavorText").replace("<li>", "<br><br>");
    let mut effects: Vec<ItemEffect> = Vec::new();
    for paragraph in body.split("<br><br>") {
        let (names, active, rest) = leading_names(paragraph);
        let text = clean_text(rest);
        if names.is_empty() {
            if text.is_empty() {
                continue;
            }
            if let Some(last) = effects.last_mut() {
                if !last.text.is_empty() {
                    last.text.push(' ');
                }
                last.text.push_str(&text);
                continue;
            }
        }
        effects.push(ItemEffect {
            name: names.join(" "),
            text,
            active,
        });
    }
    effects
}

fn leading_names(paragraph: &str) -> (Vec<String>, bool, &str) {
    let mut names = Vec::new();
    let mut active = false;
    let mut rest = paragraph;
    loop {
        let start = skip_filler(rest);
        let Some((tag, inner, after)) = ["passive", "active"]
            .iter()
            .find_map(|tag| tagged(start, tag).map(|(inner, after)| (*tag, inner, after)))
        else {
            break;
        };
        let name = clean_text(inner);
        if name.starts_with(|ch: char| ch.is_ascii_digit()) {
            break;
        }
        active |= tag == "active";
        let name = name.trim_end_matches([' ', ':', '-']).trim();
        if !name.to_lowercase().starts_with("propriété active") {
            names.push(name.to_owned());
        }
        rest = after;
    }
    (names, active, rest)
}

fn skip_filler(mut text: &str) -> &str {
    loop {
        text = text.trim_start_matches(|ch: char| ch.is_whitespace() || ch == '-');
        match text.strip_prefix("<br>") {
            Some(after) => text = after,
            None => return text,
        }
    }
}

fn tagged<'a>(text: &'a str, tag: &str) -> Option<(&'a str, &'a str)> {
    let body = text.strip_prefix(&format!("<{tag}>"))?;
    let close = format!("</{tag}>");
    let end = body.find(&close)?;
    Some((&body[..end], &body[end + close.len()..]))
}

fn remove_section(text: &str, tag: &str) -> String {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find(&open) {
        out.push_str(&rest[..start]);
        rest = rest[start..]
            .find(&close)
            .map_or("", |end| &rest[start + end + close.len()..]);
    }
    out.push_str(rest);
    out
}

fn clean_text(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut tag: Option<String> = None;
    for ch in raw.chars() {
        match (&mut tag, ch) {
            (None, '<') => tag = Some(String::new()),
            (Some(name), '>') => {
                if matches!(name.trim_start_matches('/'), "br" | "li") {
                    out.push(' ');
                }
                tag = None;
            }
            (Some(name), c) => name.push(c),
            (None, c) => out.push(c),
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::parse_item_sheet;
    use crate::data::types::{ItemEffect, StatKind};

    fn effect(name: &str, text: &str, active: bool) -> ItemEffect {
        ItemEffect {
            name: name.to_owned(),
            text: text.to_owned(),
            active,
        }
    }

    #[test]
    fn reads_stat_lines_with_kinds_and_named_passives() {
        let sheet = parse_item_sheet(
            "<mainText><stats><attention>+55</attention> dégâts d'attaque<br><attention>+25%</attention> de chances de coup critique<br><attention>+30%</attention> de dégâts de coup critique</stats><br><br><passive>Grossissement</passive><br>Jusqu'à 10% de dégâts bonus.<br><br><passive>Visée arcanique</passive><br>Gagnez de la <OnHit>portée</OnHit>.</mainText>",
        );
        let stats: Vec<_> = sheet
            .stats
            .iter()
            .map(|line| (line.value.as_str(), line.label.as_str(), line.kind))
            .collect();
        assert_eq!(
            stats,
            [
                ("+55", "dégâts d'attaque", Some(StatKind::AttackDamage)),
                (
                    "+25%",
                    "chances de coup critique",
                    Some(StatKind::CritChance)
                ),
                (
                    "+30%",
                    "dégâts de coup critique",
                    Some(StatKind::CritDamage)
                ),
            ]
        );
        assert_eq!(
            sheet.effects,
            [
                effect("Grossissement", "Jusqu'à 10% de dégâts bonus.", false),
                effect("Visée arcanique", "Gagnez de la portée.", false),
            ]
        );
    }

    #[test]
    fn names_actives_and_drops_rules_and_flavor() {
        let sheet = parse_item_sheet(
            "<mainText><stats><attention>+80</attention> PV</stats><br><br><br><br><active>PROPRIÉTÉ ACTIVE</active> <br><active>Mercure</active><br>Vous dissipez les <keyword>contrôles</keyword>.<br><br><rules>Règle cachée.</rules><flavorText>« Citation »</flavorText></mainText>",
        );
        assert_eq!(sheet.stats[0].kind, Some(StatKind::Health));
        let regen = parse_item_sheet(
            "<stats><attention>+50%</attention> de régénération du mana toutes les 5 sec<br><attention>+5</attention> régénération des PV toutes les 5 secondes</stats>",
        );
        let kinds: Vec<_> = regen.stats.iter().map(|line| line.kind).collect();
        assert_eq!(
            kinds,
            [Some(StatKind::ManaRegen), Some(StatKind::HealthRegen)]
        );
        assert_eq!(
            sheet.effects,
            [effect("Mercure", "Vous dissipez les contrôles.", true)]
        );
    }

    #[test]
    fn list_entries_split_and_unnamed_paragraphs_join_previous_effect() {
        let sheet = parse_item_sheet(
            "<mainText><stats></stats><br><br><passive>7%</passive> d'omnivampirisme.<br><li><passive>Brûlure :</passive> brûle les monstres.<br><br>Et les ralentit.</mainText>",
        );
        assert_eq!(sheet.stats, []);
        assert_eq!(
            sheet.effects,
            [
                effect("", "7% d'omnivampirisme.", false),
                effect("Brûlure", "brûle les monstres. Et les ralentit.", false),
            ]
        );
    }
}
