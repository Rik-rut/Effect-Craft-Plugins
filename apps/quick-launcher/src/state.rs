use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

pub const MAX_RECENT: usize = 12;
pub const MAX_ALIAS_LEN: usize = 24;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum HotkeyPreset {
    CtrlSpace,
    CtrlAltSpace,
    AltSpace,
}

impl HotkeyPreset {
    pub fn label(&self) -> &'static str {
        match self {
            Self::CtrlSpace => "Ctrl + Space",
            Self::CtrlAltSpace => "Ctrl + Alt + Space",
            Self::AltSpace => "Alt + Space",
        }
    }

    pub fn all() -> &'static [HotkeyPreset] {
        &[Self::CtrlSpace, Self::CtrlAltSpace, Self::AltSpace]
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub version: u32,
    pub favorites: Vec<String>,
    pub aliases: BTreeMap<String, String>,
    pub recent: Vec<String>,
    pub user_presets_dir: String,
    pub hotkey: HotkeyPreset,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            version: 1,
            favorites: Vec::new(),
            aliases: BTreeMap::new(),
            recent: Vec::new(),
            user_presets_dir: default_ec_user_presets_dir()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_default(),
            hotkey: HotkeyPreset::CtrlSpace,
        }
    }
}

pub fn config_dir() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        return PathBuf::from(appdata).join("EffectCraft Quick Launcher");
    }
    PathBuf::from(".").join(".quick-launcher-config")
}

pub fn config_path() -> PathBuf {
    config_dir().join("config.json")
}

pub fn effectcraft_config_dir() -> PathBuf {
    if let Ok(override_dir) = std::env::var("EFFECTCRAFT_CONFIG_DIR")
        && !override_dir.trim().is_empty()
    {
        return PathBuf::from(override_dir);
    }
    if let Ok(appdata) = std::env::var("APPDATA") {
        return PathBuf::from(appdata).join("EffectCraft");
    }
    PathBuf::from(".").join("EffectCraft")
}

pub fn default_ec_user_presets_dir() -> Option<PathBuf> {
    if let Ok(dir) = std::env::var("EC_PRESETS_DIR")
        && !dir.trim().is_empty()
    {
        return Some(PathBuf::from(dir));
    }
    let home = std::env::var("USERPROFILE").ok()?;
    let p = PathBuf::from(home).join("Documents").join("EffectCraft").join("User Presets");
    Some(p)
}

pub fn clean_alias(raw: &str) -> String {
    let s = raw.trim().to_ascii_lowercase();
    if s.is_empty() || s.len() > MAX_ALIAS_LEN {
        String::new()
    } else {
        s
    }
}

impl AppConfig {
    pub fn load() -> Self {
        Self::load_from(&config_path())
    }

    pub fn load_from(path: &Path) -> Self {
        let Ok(bytes) = fs::read(path) else {
            return Self::default();
        };
        serde_json::from_slice::<Self>(&bytes).unwrap_or_default()
    }

    pub fn save(&self) -> Result<(), String> {
        self.save_to(&config_path())
    }

    pub fn save_to(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("Failed creating config dir: {e}"))?;
        }
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        fs::write(path, text).map_err(|e| format!("Failed saving config: {e}"))
    }

    pub fn is_favorite(&self, key: &str) -> bool {
        self.favorites.iter().any(|k| k == key)
    }

    pub fn toggle_favorite(&mut self, key: &str) -> bool {
        if let Some(idx) = self.favorites.iter().position(|k| k == key) {
            self.favorites.remove(idx);
            false
        } else {
            self.favorites.insert(0, key.to_string());
            true
        }
    }

    pub fn record_recent(&mut self, key: &str) {
        self.recent.retain(|k| k != key);
        self.recent.insert(0, key.to_string());
        self.recent.truncate(MAX_RECENT);
    }

    /// Sets or clears an alias for `key`. Returns `Some(replaced_key)` if another item lost the alias.
    pub fn set_alias(&mut self, key: &str, raw: &str) -> Option<String> {
        let alias = clean_alias(raw);
        if alias.is_empty() {
            self.aliases.remove(key);
            return None;
        }
        let mut replaced = None;
        let conflict_keys: Vec<String> = self
            .aliases
            .iter()
            .filter(|(k, v)| k.as_str() != key && v.as_str() == alias.as_str())
            .map(|(k, _)| k.clone())
            .collect();
        for ck in conflict_keys {
            self.aliases.remove(&ck);
            replaced = Some(ck);
        }
        self.aliases.insert(key.to_string(), alias);
        replaced
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_round_trip_and_alias_dedup() {
        let mut cfg = AppConfig::default();
        assert!(cfg.toggle_favorite("fx:ec.blur.gaussian"));
        assert!(cfg.is_favorite("fx:ec.blur.gaussian"));
        assert_eq!(cfg.set_alias("fx:ec.blur.gaussian", " CC "), None);
        assert_eq!(cfg.aliases.get("fx:ec.blur.gaussian").map(String::as_str), Some("cc"));

        let replaced = cfg.set_alias("fx:ec.color.curves", "cc");
        assert_eq!(replaced.as_deref(), Some("fx:ec.blur.gaussian"));
        assert!(!cfg.aliases.contains_key("fx:ec.blur.gaussian"));
        assert_eq!(cfg.aliases.get("fx:ec.color.curves").map(String::as_str), Some("cc"));

        let tmp = std::env::temp_dir().join("ql-test-config-roundtrip.json");
        cfg.save_to(&tmp).unwrap();
        let loaded = AppConfig::load_from(&tmp);
        let _ = fs::remove_file(&tmp);
        assert!(loaded.is_favorite("fx:ec.blur.gaussian"));
        assert_eq!(loaded.aliases.get("fx:ec.color.curves").map(String::as_str), Some("cc"));
    }
}
