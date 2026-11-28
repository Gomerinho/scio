use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::data::types::PatchDatabase;

const FALLBACK_DDRAGON_PATCH: &str = "16.23.1";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IconManifest {
    pub patch: String,
    pub champions: BTreeMap<String, String>,
    pub augments: BTreeMap<String, String>,
}

fn is_ddragon_version(patch: &str) -> bool {
    let mut parts = patch.split('.');
    parts.clone().count() >= 2 && parts.all(|part| part.parse::<u32>().is_ok())
}

#[must_use]
pub fn icon_manifest(db: &PatchDatabase) -> IconManifest {
    let patch = if is_ddragon_version(&db.patch) {
        db.patch.clone()
    } else {
        String::from(FALLBACK_DDRAGON_PATCH)
    };
    let champions = db
        .champions
        .values()
        .map(|champ| (champ.name.clone(), champ.key.clone()))
        .collect();
    let augments = db
        .augments
        .values()
        .filter(|aug| !aug.icon.is_empty())
        .flat_map(|aug| {
            [
                (aug.api_name.clone(), aug.icon.clone()),
                (aug.name.clone(), aug.icon.clone()),
            ]
        })
        .collect();
    IconManifest {
        patch,
        champions,
        augments,
    }
}

#[must_use]
pub fn normalize_cdragon_asset_path(raw: &str) -> String {
    raw.trim_start_matches("/lol-game-data/assets/")
        .trim_start_matches('/')
        .to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::icon_manifest;
    use crate::data::builtin::builtin_fallback_db;
    use crate::data::parsers::parse_augments;

    #[test]
    fn manifest_maps_champion_names_and_cdragon_augment_icons() {
        let mut db = builtin_fallback_db();
        db.augments = parse_augments(
            Some(
                r#"[{"id":1205,"augmentNameId":"ARAM_ADAPt","nameTRA":"Adaptation","rarity":"kSilver","augmentSmallIconPath":"/lol-game-data/assets/ASSETS/UX/Cherry/Augments/Icons/ADAPt_small.png"}]"#,
            ),
            None,
        );
        let manifest = icon_manifest(&db);
        let icon = Some(&String::from(
            "assets/ux/cherry/augments/icons/adapt_small.png",
        ));
        assert_eq!(manifest.augments.get("ARAM_ADAPt"), icon);
        assert_eq!(manifest.augments.get("Adaptation"), icon);
        assert_eq!(manifest.patch, "16.23.1");
        assert!(manifest.champions.values().any(|key| key == "Ahri"));
    }
}
