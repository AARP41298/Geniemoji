//! Persistent settings (replaces electron-store). Saved as JSON in the app config dir.
//! On first run, settings are imported from the Electron app's electron-store file.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

pub const MAX_RECENTS: usize = 10;
pub const EMOJI_STYLES: [&str; 3] = ["system", "twemoji", "openmoji"];

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct TextShortcut {
    pub trigger: String,
    pub value: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub language: String,
    pub view_style: String,
    pub emoji_style: String,
    pub text_shortcuts: Vec<TextShortcut>,
    pub pause_in_fullscreen: bool,
    /// Recently used emojis, oldest first (same order as lru_map's toJSON()).
    pub recents: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: "en".into(),
            view_style: "list".into(),
            emoji_style: "system".into(),
            text_shortcuts: Vec::new(),
            pause_in_fullscreen: true,
            recents: Vec::new(),
        }
    }
}

impl Settings {
    pub fn load(path: &Path) -> Self {
        let mut settings = fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str::<Settings>(&text).ok())
            .or_else(import_from_electron)
            .unwrap_or_default();
        settings.normalize();
        settings
    }

    pub fn save(&self, path: &Path) {
        if let Some(dir) = path.parent() {
            let _ = fs::create_dir_all(dir);
        }
        match serde_json::to_string_pretty(self) {
            Ok(text) => {
                if let Err(err) = fs::write(path, text) {
                    eprintln!("Could not save settings: {err}");
                }
            }
            Err(err) => eprintln!("Could not serialize settings: {err}"),
        }
    }

    fn normalize(&mut self) {
        if self.language != "es" {
            self.language = "en".into();
        }
        if self.view_style != "grid" {
            self.view_style = "list".into();
        }
        if !EMOJI_STYLES.contains(&self.emoji_style.as_str()) {
            self.emoji_style = "system".into();
        }
        self.text_shortcuts = normalize_text_shortcuts(std::mem::take(&mut self.text_shortcuts));
        let skip = self.recents.len().saturating_sub(MAX_RECENTS);
        self.recents.drain(..skip);
    }

    /// Mark an emoji as most recently used (lru_map.set semantics).
    pub fn touch_recent(&mut self, emoji: &str) {
        self.recents.retain(|e| e != emoji);
        self.recents.push(emoji.to_string());
        let skip = self.recents.len().saturating_sub(MAX_RECENTS);
        self.recents.drain(..skip);
    }
}

/// Trim triggers, drop empty/duplicate (case-insensitive) entries, sort by trigger.
pub fn normalize_text_shortcuts(list: Vec<TextShortcut>) -> Vec<TextShortcut> {
    let mut seen = std::collections::HashSet::new();
    let mut out: Vec<TextShortcut> = list
        .into_iter()
        .filter_map(|item| {
            let trigger = item.trigger.trim().to_string();
            if trigger.is_empty() || item.value.trim().is_empty() {
                return None;
            }
            seen.insert(trigger.to_lowercase())
                .then_some(TextShortcut { trigger, value: item.value })
        })
        .collect();
    out.sort_by_key(|s| crate::search::fold(&s.trigger));
    out
}

/// electron-store keeps its data in <userData>/config.json, where userData is
/// %APPDATA%/geniemoji on Windows (named after package.json "name").
fn electron_store_path() -> Option<PathBuf> {
    #[cfg(windows)]
    let base = std::env::var_os("APPDATA").map(PathBuf::from);
    #[cfg(target_os = "macos")]
    let base = std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Application Support"));
    #[cfg(all(unix, not(target_os = "macos")))]
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")));
    base.map(|b| b.join("geniemoji").join("config.json"))
}

fn import_from_electron() -> Option<Settings> {
    let text = fs::read_to_string(electron_store_path()?).ok()?;
    let old: Value = serde_json::from_str(&text).ok()?;
    let mut settings = Settings::default();
    let str_of = |key: &str| old.get(key).and_then(Value::as_str).map(String::from);
    if let Some(v) = str_of("language") {
        settings.language = v;
    }
    if let Some(v) = str_of("viewStyle") {
        settings.view_style = v;
    }
    if let Some(v) = str_of("emojiStyle") {
        settings.emoji_style = v;
    }
    if let Some(v) = old.get("pauseInFullscreen").and_then(Value::as_bool) {
        settings.pause_in_fullscreen = v;
    }
    if let Some(list) = old.get("textShortcuts") {
        settings.text_shortcuts = serde_json::from_value(list.clone()).unwrap_or_default();
    }
    // lru_map's toJSON(): [{ key, value }] from oldest to newest
    if let Some(entries) = old.get("lruMap").and_then(Value::as_array) {
        settings.recents = entries
            .iter()
            .filter_map(|e| e.get("key").and_then(Value::as_str).map(String::from))
            .collect();
    }
    eprintln!("Imported settings from the Electron version of Geniemoji");
    Some(settings)
}
