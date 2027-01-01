//! Persisted likes and play history: JSON in the XDG data dir, no daemon.
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::state::Track;

/// The user's persisted music library: liked tracks and play history.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct Library {
    #[serde(default)]
    pub likes: Vec<Track>,
    #[serde(default)]
    pub history: Vec<Track>,
}

impl Library {
    /// Loads from `path`; a missing or corrupt file is an empty library.
    pub fn load(path: &Path) -> Library {
        std::fs::read(path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    /// Saves atomically enough for a small file: write then replace.
    pub fn save(&self, path: &Path) {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let tmp = path.with_extension("json.tmp");
        if let Ok(json) = serde_json::to_vec_pretty(self) {
            if std::fs::write(&tmp, json).is_ok() {
                let _ = std::fs::rename(&tmp, path);
            }
        }
    }

    /// Toggles a like; returns the new state (`true` = liked).
    pub fn toggle_like(&mut self, t: &Track) -> bool {
        if let Some(i) = self.likes.iter().position(|x| x.id == t.id) {
            self.likes.remove(i);
            false
        } else {
            self.likes.insert(0, t.clone());
            true
        }
    }

    pub fn is_liked(&self, id: &str) -> bool {
        self.likes.iter().any(|x| x.id == id)
    }

    /// Most-recent-first history, deduped by id, capped.
    pub fn push_history(&mut self, t: &Track) {
        self.history.retain(|x| x.id != t.id);
        self.history.insert(0, t.clone());
        self.history.truncate(200);
    }
}

/// `$XDG_DATA_HOME/senqua` or `$HOME/.local/share/senqua`.
pub fn data_dir() -> Option<PathBuf> {
    if let Ok(x) = std::env::var("XDG_DATA_HOME") {
        if !x.trim().is_empty() {
            return Some(PathBuf::from(x).join("senqua"));
        }
    }
    let home = std::env::var("HOME").ok()?;
    if home.trim().is_empty() {
        return None;
    }
    Some(PathBuf::from(home).join(".local/share/senqua"))
}

/// The library file path, when a data dir can be determined.
pub fn library_path() -> Option<PathBuf> {
    data_dir().map(|d| d.join("library.json"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tr(id: &str) -> Track {
        Track {
            id: id.to_string(),
            title: format!("t{id}"),
            uploader: "u".to_string(),
            seconds: 10,
        }
    }

    #[test]
    fn toggle_like_round_trip() {
        let mut lib = Library::default();
        assert!(lib.toggle_like(&tr("a")));
        assert!(lib.is_liked("a"));
        assert!(!lib.toggle_like(&tr("a")));
        assert!(!lib.is_liked("a"));
    }

    #[test]
    fn history_dedupes_and_caps() {
        let mut lib = Library::default();
        for i in 0..250 {
            lib.push_history(&tr(&format!("v{i}")));
        }
        lib.push_history(&tr("v7"));
        assert_eq!(lib.history.len(), 200);
        assert_eq!(lib.history[0].id, "v7");
    }

    #[test]
    fn saves_and_loads() {
        let path = std::env::temp_dir().join(format!(
            "senqua-lib-test-{}.json",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&path);
        let mut lib = Library::default();
        lib.toggle_like(&tr("b"));
        lib.push_history(&tr("c"));
        lib.save(&path);
        let loaded = Library::load(&path);
        assert_eq!(loaded.likes.len(), 1);
        assert_eq!(loaded.likes[0].id, "b");
        assert_eq!(loaded.history.len(), 1);
        assert_eq!(loaded.history[0].id, "c");
        let _ = std::fs::remove_file(&path);
        // A corrupt file loads as empty.
        std::fs::write(&path, b"{oops").unwrap();
        assert!(Library::load(&path).likes.is_empty());
        let _ = std::fs::remove_file(&path);
    }
}
