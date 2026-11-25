use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::CoreError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EloBracket {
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HotkeyConfig {
    pub toggle_overlay: String,
    pub edit_layout: String,
    pub interactive_unlock: String,
}

impl Default for HotkeyConfig {
    fn default() -> Self {
        Self {
            toggle_overlay: String::from("F8"),
            edit_layout: String::from("Alt+Shift+E"),
            interactive_unlock: String::from("Alt+Shift+C"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OverlayConfig {
    pub opacity: f32,
    pub enabled_widgets: BTreeSet<OverlayWidget>,
}

impl Default for OverlayConfig {
    fn default() -> Self {
        Self {
            opacity: 0.88,
            enabled_widgets: BTreeSet::from([
                OverlayWidget::GoldDiff,
                OverlayWidget::Objectives,
                OverlayWidget::Items,
                OverlayWidget::Summoners,
                OverlayWidget::Mayhem,
            ]),
        }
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DataSourceMode {
    #[default]
    Live,
    Mock,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppConfig {
    pub elo_bracket: EloBracket,
    pub autostart: bool,
    #[serde(default)]
    pub data_source: DataSourceMode,
    #[serde(default)]
    pub lcu_lockfile_path: String,
    pub hotkeys: HotkeyConfig,
    pub overlay: OverlayConfig,
    pub ai: AiConfig,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            elo_bracket: EloBracket::EmeraldPlus,
            autostart: false,
            data_source: DataSourceMode::Live,
            lcu_lockfile_path: String::new(),
            hotkeys: HotkeyConfig::default(),
            overlay: OverlayConfig::default(),
            ai: AiConfig::default(),
        }
    }
}

impl AppConfig {
    pub fn load_or_default(path: &Path) -> Result<Self, CoreError> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let raw = fs::read_to_string(path)?;
        let mut parsed: Self = toml::from_str(&raw)?;
        parsed.overlay.opacity = parsed.overlay.opacity.clamp(0.35, 1.0);
        Ok(parsed)
    }

    pub fn save(&self, path: &Path) -> Result<(), CoreError> {
        let mut sanitized = self.clone();
        sanitized.overlay.opacity = sanitized.overlay.opacity.clamp(0.35, 1.0);
        let serialized = toml::to_string_pretty(&sanitized)?;
        crate::write_atomic(path, &serialized)
    }
}

#[cfg(test)]
mod tests {
    use super::{AiConfig, AiProvider, AppConfig, EloBracket, OverlayConfig};
    use crate::error::CoreError;

    #[test]
    fn config_round_trip_and_clamp() -> Result<(), CoreError> {
        let dir = tempfile::tempdir()?;
        let file = dir.path().join("config.toml");

        let defaults = AppConfig::load_or_default(&file)?;
        assert_eq!(defaults, AppConfig::default());

        let custom = AppConfig {
            elo_bracket: EloBracket::Gold,
            ai: AiConfig {
                provider: AiProvider::GeminiFlashLite,
                ..AiConfig::default()
            },
            overlay: OverlayConfig {
                opacity: 1.5,
                ..OverlayConfig::default()
            },
            ..AppConfig::default()
        };
        custom.save(&file)?;

        let loaded = AppConfig::load_or_default(&file)?;
        assert_eq!(loaded.elo_bracket, EloBracket::Gold);
        assert_eq!(loaded.ai.provider, AiProvider::GeminiFlashLite);
        assert!((loaded.overlay.opacity - 1.0).abs() < f32::EPSILON);

        std::fs::write(&file, "invalid = [toml")?;
        let parse_err = AppConfig::load_or_default(&file);
        assert!(matches!(parse_err, Err(CoreError::ConfigParse(_))));
        Ok(())
    }
}
