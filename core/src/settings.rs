use crate::util::Res;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Settings {
    pub openrouter_key: String,
    pub model: String,
    pub base_url: String,
    pub last_project: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            openrouter_key: String::new(),
            model: "anthropic/claude-sonnet-4.5".into(),
            base_url: "https://openrouter.ai/api/v1".into(),
            last_project: String::new(),
        }
    }
}

fn path(data_dir: &Path) -> PathBuf {
    data_dir.join("settings.json")
}

pub fn load(data_dir: &Path) -> Settings {
    std::fs::read_to_string(path(data_dir)).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

pub fn save(data_dir: &Path, s: &Settings) -> Res<()> {
    std::fs::create_dir_all(data_dir).map_err(|e| e.to_string())?;
    let j = serde_json::to_string_pretty(s).map_err(|e| e.to_string())?;
    std::fs::write(path(data_dir), j).map_err(|e| e.to_string())
}
