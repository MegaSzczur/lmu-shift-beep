use crate::i18n::Language;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    #[default]
    Dark,
    Light,
    Oled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppSettings {
    pub lead_time_ms: i32,
    pub volume: f32,
    pub selected_sound_id: String,
    pub throttle_threshold_percent: i32,
    pub use_static_offsets: bool,
    pub static_timing_adjust_rpm: i32,
    pub muted: bool,
    pub always_on_top: bool,
    pub theme: ThemeMode,
    pub language: Language,
    pub overlay_enabled: bool,
    pub overlay_locked: bool,
    pub overlay_auto_hide: bool,
    pub overlay_opacity: f32,
    pub overlay_pos: Option<[f32; 2]>,
    pub overlay_size: [f32; 2],
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            lead_time_ms: 450,
            volume: 0.80,
            selected_sound_id: "glass".to_string(),
            throttle_threshold_percent: 80,
            use_static_offsets: false,
            static_timing_adjust_rpm: 0,
            muted: false,
            always_on_top: false,
            theme: ThemeMode::Dark,
            language: Language::detect_system(),
            overlay_enabled: false,
            overlay_locked: false,
            overlay_auto_hide: true,
            overlay_opacity: 0.90,
            overlay_pos: None,
            overlay_size: [360.0, 34.0],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CarOverride {
    pub standard_rpm: Option<i32>,
    pub le_mans_rpm: Option<i32>,
    pub lead_time_offset_ms: i32,
    pub enabled: bool,
}

impl Default for CarOverride {
    fn default() -> Self {
        Self {
            standard_rpm: None,
            le_mans_rpm: None,
            lead_time_offset_ms: 0,
            enabled: true,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ConfigStore {
    pub base_dir: PathBuf,
    pub settings_path: PathBuf,
    pub car_overrides_path: PathBuf,
    pub custom_sounds_dir: PathBuf,
}

impl ConfigStore {
    pub fn default_store() -> Self {
        let base = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."))
            .join("LmuShiftBeep");
        Self::new(base)
    }

    pub fn new(base_dir: impl AsRef<Path>) -> Self {
        let base_dir = base_dir.as_ref().to_path_buf();
        Self {
            settings_path: base_dir.join("settings.json"),
            car_overrides_path: base_dir.join("cars.override.json"),
            custom_sounds_dir: base_dir.join("sounds"),
            base_dir,
        }
    }

    pub fn ensure_dirs(&self) -> std::io::Result<()> {
        fs::create_dir_all(&self.base_dir)?;
        fs::create_dir_all(&self.custom_sounds_dir)?;
        Ok(())
    }

    pub fn load_settings(&self) -> AppSettings {
        let Ok(raw) = fs::read_to_string(&self.settings_path) else {
            return AppSettings::default();
        };
        let mut s: AppSettings = serde_json::from_str(&raw).unwrap_or_default();
        s.lead_time_ms = s.lead_time_ms.clamp(100, 1000);
        s.volume = s.volume.clamp(0.0, 1.0);
        s.throttle_threshold_percent = s.throttle_threshold_percent.clamp(0, 100);
        s.overlay_opacity = s.overlay_opacity.clamp(0.2, 1.0);
        s.overlay_size[0] = s.overlay_size[0].clamp(140.0, 1200.0);
        s.overlay_size[1] = s.overlay_size[1].clamp(16.0, 120.0);
        s
    }

    pub fn save_settings(&self, settings: &AppSettings) {
        if self.ensure_dirs().is_err() {
            return;
        }
        if let Ok(json) = serde_json::to_string_pretty(settings) {
            let _ = fs::write(&self.settings_path, json);
        }
    }

    pub fn load_car_overrides(&self) -> HashMap<String, CarOverride> {
        let Ok(raw) = fs::read_to_string(&self.car_overrides_path) else {
            return HashMap::new();
        };
        serde_json::from_str::<HashMap<String, CarOverride>>(&raw)
            .unwrap_or_default()
            .into_iter()
            .map(|(k, v)| (k.to_ascii_lowercase(), v))
            .collect()
    }

    pub fn save_car_overrides(&self, overrides: &HashMap<String, CarOverride>) {
        if self.ensure_dirs().is_err() {
            return;
        }
        if let Ok(json) = serde_json::to_string_pretty(overrides) {
            let _ = fs::write(&self.car_overrides_path, json);
        }
    }
}
