use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::data::types::normalize_lookup;
use crate::error::CoreError;
use crate::meta::types::LaneRole;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EloBracket {
    #[default]
    EmeraldPlus,
    Gold,
    AllRanks,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AiProvider {
    Off,
    GeminiFlashLite,
    OpenAiCompatible,
    Jev,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OverlayWidget {
    GoldDiff,
    Objectives,
    Items,
    Summoners,
    Mayhem,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WidgetLayout {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub opacity: f32,
}

impl WidgetLayout {
    #[must_use]
    pub const fn sanitized(self) -> Self {
        Self {
            x: self.x.clamp(0.0, 92.0),
            y: self.y.clamp(0.0, 92.0),
            width: self.width.clamp(14.0, 65.0),
            opacity: self.opacity.clamp(0.35, 1.0),
        }
    }
}

#[must_use]
pub fn default_widget_layouts() -> BTreeMap<OverlayWidget, WidgetLayout> {
    BTreeMap::from([
        (
            OverlayWidget::GoldDiff,
            WidgetLayout {
                x: 0.8,
                y: 12.0,
                width: 20.0,
                opacity: 0.85,
            },
        ),
        (
            OverlayWidget::Objectives,
            WidgetLayout {
                x: 80.0,
                y: 4.0,
                width: 19.6,
                opacity: 0.85,
            },
        ),
        (
            OverlayWidget::Items,
            WidgetLayout {
                x: 2.0,
                y: 72.0,
                width: 18.0,
                opacity: 0.85,
            },
        ),
        (
            OverlayWidget::Summoners,
            WidgetLayout {
                x: 90.5,
                y: 30.0,
                width: 9.0,
                opacity: 0.85,
            },
        ),
        (
            OverlayWidget::Mayhem,
            WidgetLayout {
                x: 32.5,
                y: 2.0,
                width: 36.0,
                opacity: 0.85,
            },
        ),
    ])
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ChampionPoolConfig {
    pub top: Vec<String>,
    pub jungle: Vec<String>,
    pub mid: Vec<String>,
    pub bottom: Vec<String>,
    pub support: Vec<String>,
}

impl ChampionPoolConfig {
    #[must_use]
    pub fn for_role(&self, raw_role: &str) -> &[String] {
        match raw_role.trim().to_ascii_uppercase().as_str() {
            "TOP" => &self.top,
            "JUNGLE" | "JGL" => &self.jungle,
            "BOTTOM" | "BOT" | "ADC" => &self.bottom,
            "UTILITY" | "SUPPORT" | "SUP" => &self.support,
            _ => &self.mid,
        }
    }

    #[must_use]
    pub fn role_for_champion(&self, champion_name: &str) -> Option<LaneRole> {
        let needle = normalize_lookup(champion_name);
        if needle.is_empty() {
            return None;
        }
        let buckets: [(LaneRole, &[String]); 5] = [
            (LaneRole::Top, &self.top),
            (LaneRole::Jungle, &self.jungle),
            (LaneRole::Mid, &self.mid),
            (LaneRole::Bottom, &self.bottom),
            (LaneRole::Support, &self.support),
        ];
        buckets.into_iter().find_map(|(role, list)| {
            list.iter()
                .any(|entry| normalize_lookup(entry) == needle)
                .then_some(role)
        })
    }

    fn sanitize(&mut self) {
        for list in [
            &mut self.top,
            &mut self.jungle,
            &mut self.mid,
            &mut self.bottom,
            &mut self.support,
        ] {
            let mut seen = BTreeSet::new();
            let cleaned: Vec<String> = list
                .iter()
                .map(|name| name.trim().to_owned())
                .filter(|name| !name.is_empty() && seen.insert(name.to_ascii_lowercase()))
                .take(24)
                .collect();
            *list = cleaned;
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HotkeyConfig {
    pub toggle_overlay: String,
    pub edit_layout: String,
    pub interactive_unlock: String,
    #[serde(default)]
    pub flash_timers: bool,
}

impl Default for HotkeyConfig {
    fn default() -> Self {
        Self {
            toggle_overlay: String::from("F8"),
            edit_layout: String::from("Alt+Shift+E"),
            interactive_unlock: String::from("Alt+Shift+C"),
            flash_timers: false,
        }
    }
}

impl HotkeyConfig {
    fn sanitize(&mut self) {
        let defaults = Self::default();
        self.toggle_overlay = non_empty_or(&self.toggle_overlay, &defaults.toggle_overlay);
        self.edit_layout = non_empty_or(&self.edit_layout, &defaults.edit_layout);
        self.interactive_unlock =
            non_empty_or(&self.interactive_unlock, &defaults.interactive_unlock);

        let mut used = BTreeSet::new();
        let _ = used.insert(self.toggle_overlay.to_ascii_lowercase());
        if !used.insert(self.edit_layout.to_ascii_lowercase()) {
            self.edit_layout = defaults.edit_layout;
            let _ = used.insert(self.edit_layout.to_ascii_lowercase());
        }
        if !used.insert(self.interactive_unlock.to_ascii_lowercase()) {
            self.interactive_unlock = defaults.interactive_unlock;
        }
    }
}

fn non_empty_or(value: &str, fallback: &str) -> String {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        fallback.to_owned()
    } else {
        trimmed.to_owned()
    }
}

const fn default_sound_alerts() -> bool {
    true
}

const fn default_auto_check_updates() -> bool {
    true
}

const fn default_adaptive_hud() -> bool {
    true
}

fn all_widgets() -> BTreeSet<OverlayWidget> {
    BTreeSet::from([
        OverlayWidget::GoldDiff,
        OverlayWidget::Objectives,
        OverlayWidget::Items,
        OverlayWidget::Summoners,
        OverlayWidget::Mayhem,
    ])
}

fn fill_missing_layouts(widgets: &mut BTreeMap<OverlayWidget, WidgetLayout>) {
    for (widget, fallback) in default_widget_layouts() {
        let entry = widgets.entry(widget).or_insert(fallback);
        *entry = entry.sanitized();
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModeLayout {
    pub enabled_widgets: BTreeSet<OverlayWidget>,
    pub widgets: BTreeMap<OverlayWidget, WidgetLayout>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OverlayConfig {
    pub opacity: f32,
    pub enabled_widgets: BTreeSet<OverlayWidget>,
    #[serde(default = "default_sound_alerts")]
    pub sound_alerts: bool,
    #[serde(default = "default_adaptive_hud")]
    pub adaptive_hud: bool,
    #[serde(default = "default_widget_layouts")]
    pub widgets: BTreeMap<OverlayWidget, WidgetLayout>,
    #[serde(default)]
    pub aram: Option<ModeLayout>,
}

impl Default for OverlayConfig {
    fn default() -> Self {
        Self {
            opacity: 0.85,
            enabled_widgets: all_widgets(),
            sound_alerts: true,
            adaptive_hud: true,
            widgets: default_widget_layouts(),
            aram: Some(ModeLayout {
                enabled_widgets: all_widgets(),
                widgets: default_widget_layouts(),
            }),
        }
    }
}

impl OverlayConfig {
    fn sanitize(&mut self) {
        self.opacity = self.opacity.clamp(0.35, 1.0);
        fill_missing_layouts(&mut self.widgets);
        let aram = self.aram.get_or_insert_with(|| ModeLayout {
            enabled_widgets: self.enabled_widgets.clone(),
            widgets: self.widgets.clone(),
        });
        fill_missing_layouts(&mut aram.widgets);
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiConfig {
    pub provider: AiProvider,
    pub max_calls_per_game: u8,
    pub model: String,
    pub base_url: String,
}

impl Default for AiConfig {
    fn default() -> Self {
        Self {
            provider: AiProvider::Off,
            max_calls_per_game: 8,
            model: String::from("gemini-2.5-flash-lite"),
            base_url: String::new(),
        }
    }
}

impl AiConfig {
    fn sanitize(&mut self) {
        self.max_calls_per_game = self.max_calls_per_game.clamp(2, 12);
        self.model = self.model.trim().to_owned();
        self.base_url = self.base_url.trim().to_owned();
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DataSourceMode {
    #[default]
    Live,
    Mock,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FlashKey {
    #[default]
    D,
    F,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    Fr,
    En,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppConfig {
    #[serde(default)]
    pub language: Language,
    pub elo_bracket: EloBracket,
    pub autostart: bool,
    #[serde(default)]
    pub auto_hide_main_on_game_start: bool,
    #[serde(default = "default_auto_check_updates")]
    pub auto_check_updates: bool,
    #[serde(default)]
    pub data_source: DataSourceMode,
    #[serde(default)]
    pub lcu_lockfile_path: String,
    #[serde(default)]
    pub champion_pool: ChampionPoolConfig,
    #[serde(default)]
    pub flash_key: FlashKey,
    pub hotkeys: HotkeyConfig,
    pub overlay: OverlayConfig,
    pub ai: AiConfig,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            language: Language::Fr,
            elo_bracket: EloBracket::EmeraldPlus,
            autostart: false,
            auto_hide_main_on_game_start: false,
            auto_check_updates: true,
            data_source: DataSourceMode::Live,
            lcu_lockfile_path: String::new(),
            champion_pool: ChampionPoolConfig::default(),
            flash_key: FlashKey::default(),
            hotkeys: HotkeyConfig::default(),
            overlay: OverlayConfig::default(),
            ai: AiConfig::default(),
        }
    }
}

pub fn validate_ai_base_url(raw: &str) -> Result<(), CoreError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(());
    }
    let parsed = reqwest::Url::parse(trimmed).map_err(|_| CoreError::InvalidPayload {
        source_name: "ai.baseUrl",
        reason: String::from("URL API IA invalide"),
    })?;
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(CoreError::InvalidPayload {
            source_name: "ai.baseUrl",
            reason: String::from("identifiants interdits dans l'URL API IA"),
        });
    }
    let host = parsed.host_str().unwrap_or("");
    let is_loopback = host.eq_ignore_ascii_case("localhost") || host == "127.0.0.1";
    let allowed = match parsed.scheme() {
        "https" => !host.is_empty(),
        "http" => is_loopback,
        _ => false,
    };
    if !allowed {
        return Err(CoreError::InvalidPayload {
            source_name: "ai.baseUrl",
            reason: String::from("URL API IA doit utiliser https:// (ou http://127.0.0.1 local)"),
        });
    }
    Ok(())
}

impl AppConfig {
    pub fn sanitize(&mut self) {
        self.lcu_lockfile_path = self.lcu_lockfile_path.trim().to_owned();
        self.champion_pool.sanitize();
        self.hotkeys.sanitize();
        self.overlay.sanitize();
        self.ai.sanitize();
    }

    pub fn validate(&self) -> Result<(), CoreError> {
        validate_ai_base_url(&self.ai.base_url)
    }

    pub fn load_or_default(path: &Path) -> Result<Self, CoreError> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let raw = fs::read_to_string(path)?;
        let mut parsed: Self = toml::from_str(&raw)?;
        parsed.sanitize();
        if parsed.validate().is_err() {
            parsed.ai.base_url.clear();
        }
        Ok(parsed)
    }

    pub fn save(&self, path: &Path) -> Result<(), CoreError> {
        let mut sanitized = self.clone();
        sanitized.sanitize();
        sanitized.validate()?;
        let serialized = toml::to_string_pretty(&sanitized)?;
        crate::write_atomic(path, &serialized)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use super::{
        AiConfig, AiProvider, AppConfig, ChampionPoolConfig, EloBracket, HotkeyConfig,
        OverlayConfig, OverlayWidget, WidgetLayout,
    };
    use crate::error::CoreError;

    fn sample_unclamped_config() -> AppConfig {
        AppConfig {
            elo_bracket: EloBracket::Gold,
            champion_pool: ChampionPoolConfig {
                mid: vec![
                    String::from(" Ahri "),
                    String::from("ahri"),
                    String::from("Orianna"),
                    String::new(),
                ],
                ..ChampionPoolConfig::default()
            },
            hotkeys: HotkeyConfig {
                toggle_overlay: String::from("  "),
                edit_layout: String::from("Alt+E"),
                interactive_unlock: String::from("Alt+C"),
                ..HotkeyConfig::default()
            },
            ai: AiConfig {
                provider: AiProvider::GeminiFlashLite,
                max_calls_per_game: 99,
                ..AiConfig::default()
            },
            overlay: OverlayConfig {
                opacity: 1.5,
                sound_alerts: false,
                widgets: BTreeMap::from([(
                    OverlayWidget::Items,
                    WidgetLayout {
                        x: -5.0,
                        y: 120.0,
                        width: 90.0,
                        opacity: 0.1,
                    },
                )]),
                ..OverlayConfig::default()
            },
            ..AppConfig::default()
        }
    }

    #[test]
    fn config_round_trip_clamps_layouts_and_sanitizes_pool() -> Result<(), CoreError> {
        let dir = tempfile::tempdir()?;
        let file = dir.path().join("config.toml");

        assert_eq!(AppConfig::load_or_default(&file)?, AppConfig::default());
        sample_unclamped_config().save(&file)?;

        let loaded = AppConfig::load_or_default(&file)?;
        assert_eq!(
            (
                loaded.elo_bracket,
                loaded.ai.provider,
                loaded.ai.max_calls_per_game,
                loaded.overlay.sound_alerts,
            ),
            (EloBracket::Gold, AiProvider::GeminiFlashLite, 12, false)
        );
        assert_eq!(loaded.hotkeys.toggle_overlay, "F8");
        assert_eq!(loaded.champion_pool.mid, vec!["Ahri", "Orianna"]);
        assert!((loaded.overlay.opacity - 1.0).abs() < f32::EPSILON);

        let items = loaded
            .overlay
            .widgets
            .get(&OverlayWidget::Items)
            .ok_or(CoreError::OfflineCacheUnavailable)?;
        assert!(items.x.abs() < f32::EPSILON && (items.y - 92.0).abs() < f32::EPSILON);
        assert!((items.width - 65.0).abs() < f32::EPSILON);
        assert!((items.opacity - 0.35).abs() < f32::EPSILON);
        assert!(loaded.overlay.widgets.contains_key(&OverlayWidget::Mayhem));

        std::fs::write(&file, "invalid = [toml")?;
        assert!(matches!(
            AppConfig::load_or_default(&file),
            Err(CoreError::ConfigParse(_))
        ));
        Ok(())
    }

    #[test]
    fn config_rejects_insecure_ai_base_url_and_deduplicates_hotkeys() -> Result<(), CoreError> {
        let dir = tempfile::tempdir()?;
        let file = dir.path().join("config.toml");

        let mut cfg = AppConfig {
            hotkeys: HotkeyConfig {
                toggle_overlay: String::from("F8"),
                edit_layout: String::from("f8"),
                interactive_unlock: String::from("F8"),
                ..HotkeyConfig::default()
            },
            ai: AiConfig {
                base_url: String::from("http://api.groq.com/openai/v1"),
                ..AiConfig::default()
            },
            ..AppConfig::default()
        };
        assert!(matches!(
            cfg.save(&file),
            Err(CoreError::InvalidPayload { .. })
        ));

        cfg.ai.base_url = String::from("file:///etc/passwd");
        assert!(matches!(
            cfg.save(&file),
            Err(CoreError::InvalidPayload { .. })
        ));

        cfg.ai.base_url = String::from("https://api.groq.com/openai/v1");
        cfg.save(&file)?;
        let loaded = AppConfig::load_or_default(&file)?;
        assert_eq!(loaded.hotkeys.toggle_overlay, "F8");
        assert_eq!(loaded.hotkeys.edit_layout, "Alt+Shift+E");
        assert_eq!(loaded.hotkeys.interactive_unlock, "Alt+Shift+C");
        assert_eq!(loaded.ai.base_url, "https://api.groq.com/openai/v1");

        cfg.ai.base_url = String::from("http://127.0.0.1:8080/v1");
        cfg.save(&file)?;
        Ok(())
    }

    #[test]
    fn legacy_overlay_layout_is_copied_to_aram() -> Result<(), CoreError> {
        let dir = tempfile::tempdir()?;
        let file = dir.path().join("legacy.toml");
        let legacy = AppConfig {
            overlay: OverlayConfig {
                enabled_widgets: BTreeSet::from([OverlayWidget::Items]),
                aram: None,
                ..OverlayConfig::default()
            },
            ..AppConfig::default()
        };
        std::fs::write(&file, toml::to_string_pretty(&legacy)?)?;

        let loaded = AppConfig::load_or_default(&file)?;
        let aram = loaded
            .overlay
            .aram
            .ok_or(CoreError::OfflineCacheUnavailable)?;
        assert_eq!(aram.enabled_widgets, BTreeSet::from([OverlayWidget::Items]));
        assert_eq!(aram.widgets, loaded.overlay.widgets);
        Ok(())
    }

    #[test]
    fn auto_hide_main_defaults_to_false_and_deserializes_legacy_config() -> Result<(), CoreError> {
        let dir = tempfile::tempdir()?;
        let file = dir.path().join("legacy.toml");

        assert!(!AppConfig::default().auto_hide_main_on_game_start);

        let serialized = toml::to_string_pretty(&AppConfig::default())?;
        let legacy: String = serialized
            .lines()
            .filter(|line| !line.starts_with("autoHideMainOnGameStart"))
            .collect::<Vec<_>>()
            .join("\n");
        std::fs::write(&file, legacy)?;

        let loaded_legacy = AppConfig::load_or_default(&file)?;
        assert!(!loaded_legacy.auto_hide_main_on_game_start);

        let enabled = AppConfig {
            auto_hide_main_on_game_start: true,
            ..AppConfig::default()
        };
        enabled.save(&file)?;
        let reloaded = AppConfig::load_or_default(&file)?;
        assert!(reloaded.auto_hide_main_on_game_start);
        Ok(())
    }
}
