//! Emoji + text-shortcut search (port of getEmojisForSearchString in main.js).

use crate::settings::TextShortcut;
use serde_json::{json, Value};
use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};

const EMOJIS_JSON: &str = include_str!("../../../windowsNlinux/src/emojis.json");

/// Lowercase and strip accents so "corazon" matches "corazón".
pub fn fold(s: &str) -> String {
    s.to_lowercase().nfd().filter(|c| !is_combining_mark(*c)).collect()
}

struct Entry {
    item: Value,
    ch: String,
    no: i64,
    folded: String,
}

pub struct EmojiIndex {
    entries: Vec<Entry>,
}

impl EmojiIndex {
    pub fn load() -> Self {
        let items: Vec<Value> = serde_json::from_str(EMOJIS_JSON).expect("emojis.json is valid");
        let entries = items
            .into_iter()
            .map(|item| {
                let field = |k: &str| item.get(k).and_then(Value::as_str).unwrap_or("").to_string();
                let folded = fold(
                    &["keywords", "name", "keywords_es", "name_es", "alias"]
                        .iter()
                        .map(|k| field(k))
                        .filter(|s| !s.is_empty())
                        .collect::<Vec<_>>()
                        .join("\n"),
                );
                Entry {
                    ch: field("char"),
                    no: item.get("no").and_then(Value::as_i64).unwrap_or(i64::MAX),
                    folded,
                    item,
                }
            })
            .collect();
        Self { entries }
    }

    /// Matching text shortcuts first (exact trigger first, then by trigger),
    /// then matching emojis: recently used (newest first), then by Unicode order.
    pub fn search(&self, query: &str, recents: &[String], shortcuts: &[TextShortcut]) -> Vec<Value> {
        let q = fold(query.trim());

        let mut matched_shortcuts: Vec<&TextShortcut> = if q.is_empty() {
            Vec::new()
        } else {
            shortcuts
                .iter()
                .filter(|s| fold(&s.trigger).contains(&q) || fold(&s.value).contains(&q))
                .collect()
        };
        matched_shortcuts.sort_by_key(|s| {
            let t = fold(&s.trigger);
            (t != q, t)
        });

        // Rank: newest recent = 0, next = 1, ..., not recent = usize::MAX
        let rank = |ch: &str| recents.iter().rev().position(|r| r == ch).unwrap_or(usize::MAX);
        let mut matched: Vec<(usize, i64, &Value)> = self
            .entries
            .iter()
            .filter(|e| e.folded.contains(&q))
            .map(|e| (rank(&e.ch), e.no, &e.item))
            .collect();
        matched.sort_by_key(|(r, no, _)| (*r, *no));

        matched_shortcuts
            .into_iter()
            .map(|s| {
                json!({
                    "kind": "shortcut",
                    "no": -1,
                    "codes": "",
                    "char": s.value,
                    "name": s.trigger,
                    "name_es": s.trigger,
                    "keywords": s.trigger,
                    "keywords_es": s.trigger,
                })
            })
            .chain(matched.into_iter().map(|(_, _, item)| item.clone()))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folds_accents() {
        assert_eq!(fold("Corazón ÑANDÚ"), "corazon nandu");
    }

    #[test]
    fn spanish_search_without_accents() {
        let index = EmojiIndex::load();
        let results = index.search("corazon", &[], &[]);
        assert!(results.iter().any(|r| r["name_es"].as_str().unwrap_or("").contains("corazón")));
    }

    #[test]
    fn recents_first_newest_first() {
        let index = EmojiIndex::load();
        let recents = vec!["😃".to_string(), "😄".to_string()];
        let results = index.search("grinning", &recents, &[]);
        assert_eq!(results[0]["char"], "😄");
        assert_eq!(results[1]["char"], "😃");
        assert_eq!(results[2]["char"], "😀");
    }

    #[test]
    fn shortcuts_come_first() {
        let index = EmojiIndex::load();
        let shortcuts = vec![TextShortcut { trigger: "shrug".into(), value: "¯\\_(ツ)_/¯".into() }];
        let results = index.search("shrug", &[], &shortcuts);
        assert_eq!(results[0]["kind"], "shortcut");
        assert!(results.len() > 1);
    }
}
