//! Keep the original JSON keys so switching versions preserves local preferences.
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, env, fs, io, path::PathBuf};

#[derive(Debug, Deserialize, Serialize)]
#[serde(default)]
pub(super) struct Settings {
    pub theme_mode: String,
    pub speaker_name: String,
    #[serde(flatten)]
    extra: BTreeMap<String, serde_json::Value>,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            theme_mode: "dark".into(),
            speaker_name: "OpenPulse5".into(),
            extra: BTreeMap::new(),
        }
    }
}
fn config_base() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        env::var_os("APPDATA").map(Into::into)
    }
    #[cfg(target_os = "macos")]
    {
        env::var_os("HOME").map(|p| PathBuf::from(p).join("Library/Application Support"))
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| env::var_os("HOME").map(|p| PathBuf::from(p).join(".config")))
    }
}
impl Settings {
    pub fn load() -> Self {
        let Some(base) = config_base() else {
            return Self::default();
        };
        ["openpulse5", "jbl-pulse5"]
            .iter()
            .find_map(|dir| {
                let buf = fs::read(base.join(dir).join("config.json")).ok()?;
                serde_json::from_slice(&buf).ok()
            })
            .unwrap_or_default()
    }
    pub fn save(&self) -> io::Result<()> {
        let dir = config_base()
            .ok_or_else(|| io::Error::other("Config path unavailable"))?
            .join("openpulse5");
        fs::create_dir_all(&dir)?;
        let tmp = dir.join(format!("config-{}.tmp", std::process::id()));
        fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        fs::rename(tmp, dir.join("config.json"))
    }
}
