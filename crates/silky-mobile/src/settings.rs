//! The app's settings, in `settings.json` in its folder.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use silky_runtime::Language;

/// Where the in-game buttons are.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Side {
    Left,
    #[default]
    Right,
    Hidden,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AppLanguage {
    #[default]
    System,
    English,
    Chinese,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub side: Side,
    pub two_finger: bool,
    pub swipe: bool,
    /// A file of `fonts/`; `None` is the usual choice of fonts.
    pub font: Option<String>,
    pub language: AppLanguage,
    /// The game last played.
    pub last: Option<String>,
    /// When each game was last played, in seconds since 1970.
    pub played: BTreeMap<String, u64>,
    /// The text language chosen for each game.
    pub text: BTreeMap<String, String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            side: Side::default(),
            two_finger: true,
            swipe: true,
            font: None,
            language: AppLanguage::default(),
            last: None,
            played: BTreeMap::new(),
            text: BTreeMap::new(),
        }
    }
}

const FILE: &str = "settings.json";

fn code(l: Language) -> &'static str {
    match l {
        Language::English => "en",
        Language::SimplifiedChinese => "zh-Hans",
        Language::TraditionalChinese => "zh-Hant",
        Language::Japanese => "ja",
    }
}

impl Settings {
    /// The saved settings; the defaults without a file that can be read.
    pub fn load(data: &Path) -> Self {
        std::fs::read(data.join(FILE))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    /// Writes through a temporary file, so a crash never leaves half.
    pub fn store(&self, data: &Path) {
        let tmp = data.join(".settings.tmp");
        let r = serde_json::to_vec_pretty(self)
            .map_err(std::io::Error::other)
            .and_then(|b| std::fs::write(&tmp, b))
            .and_then(|_| std::fs::rename(&tmp, data.join(FILE)));
        if let Err(e) = r {
            eprintln!("settings: {e}");
        }
    }

    /// The text language for a game that has these.
    pub fn text_language(&self, game: &str, has: &[Language]) -> Language {
        let chosen = self.text.get(game);
        has.iter()
            .copied()
            .find(|&l| Some(code(l)) == chosen.map(String::as_str))
            .or_else(|| has.first().copied())
            .unwrap_or(Language::Japanese)
    }

    pub fn set_text_language(&mut self, game: &str, l: Language) {
        self.text.insert(game.to_string(), code(l).to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_and_unknown_fields_are_defaults() {
        let s: Settings = serde_json::from_str(r#"{"side":"Left","later":1}"#).unwrap();
        assert_eq!(s.side, Side::Left);
        assert!(s.two_finger && s.swipe);
        assert_eq!(s.font, None);
    }
}
