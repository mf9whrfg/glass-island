use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use windows::core::PCWSTR;
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_SZ,
};

use crate::i18n::Lang;
use crate::theme::{DesignStyle, ThemeId};

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const VALUE_NAME: &str = "GlassIsland";
pub const DEFAULT_UPDATE_URL: &str =
    "https://raw.githubusercontent.com/mf9whrfg/glass-island/main/latest.json";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WorldZone {
    pub label: String,
    pub offset_minutes: i32,
}

fn default_alert_region() -> String {
    "м. Київ".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub autostart: bool,
    pub extra_dirs: Vec<String>,
    pub glass_opacity: f32,
    pub lang: Lang,
    pub theme: ThemeId,
    #[serde(default)]
    pub design_style: DesignStyle,
    pub side_button_dodge: bool,
    pub auto_update: bool,
    pub update_url: String,
    pub extra_timezones: Vec<WorldZone>,
    #[serde(default = "default_alert_region")]
    pub alert_region: String,
    #[serde(default)]
    pub recent_paths: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            autostart: true,
            extra_dirs: Vec::new(),
            glass_opacity: 0.54,
            lang: Lang::Ru,
            theme: ThemeId::Obsidian,
            design_style: DesignStyle::LiquidGlass,
            side_button_dodge: true,
            auto_update: true,
            update_url: DEFAULT_UPDATE_URL.to_string(),
            extra_timezones: vec![
                WorldZone {
                    label: "Лондон".to_string(),
                    offset_minutes: 0,
                },
                WorldZone {
                    label: "Нью-Йорк".to_string(),
                    offset_minutes: -300,
                },
            ],
            alert_region: default_alert_region(),
            recent_paths: Vec::new(),
        }
    }
}

pub fn config_path() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("GlassIsland").join("config.json")
}

pub fn load_or_init() -> Config {
    let path = config_path();
    if let Ok(raw) = fs::read_to_string(&path) {
        let trimmed = raw.trim_start_matches('\u{FEFF}');
        if let Ok(mut cfg) = serde_json::from_str::<Config>(trimmed) {
            if cfg.update_url.trim().is_empty() {
                cfg.update_url = DEFAULT_UPDATE_URL.to_string();
                save(&cfg);
            }
            return cfg;
        }
    }
    let cfg = Config::default();
    save(&cfg);
    cfg
}

pub fn save(cfg: &Config) {
    let path = config_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(cfg) {
        let _ = fs::write(path, json);
    }
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn is_autostart_registered() -> bool {
    unsafe {
        let key_w = to_wide(RUN_KEY);
        let val_w = to_wide(VALUE_NAME);
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(key_w.as_ptr()), 0, KEY_READ, &mut hkey).is_err()
        {
            return false;
        }
        let res = RegQueryValueExW(hkey, PCWSTR(val_w.as_ptr()), None, None, None, None);
        let _ = RegCloseKey(hkey);
        res.is_ok()
    }
}

pub fn set_autostart(enable: bool) -> bool {
    unsafe {
        let key_w = to_wide(RUN_KEY);
        let val_w = to_wide(VALUE_NAME);
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(key_w.as_ptr()),
            0,
            KEY_WRITE,
            &mut hkey,
        )
        .is_err()
        {
            return false;
        }

        let ok = if enable {
            if let Ok(exe) = std::env::current_exe() {
                let cmd = format!("\"{}\"", exe.display());
                let cmd_w = to_wide(&cmd);
                let bytes = std::slice::from_raw_parts(
                    cmd_w.as_ptr() as *const u8,
                    cmd_w.len() * 2,
                );
                RegSetValueExW(hkey, PCWSTR(val_w.as_ptr()), 0, REG_SZ, Some(bytes)).is_ok()
            } else {
                false
            }
        } else {
            RegDeleteValueW(hkey, PCWSTR(val_w.as_ptr())).is_ok()
        };

        let _ = RegCloseKey(hkey);
        ok
    }
}
