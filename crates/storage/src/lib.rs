//! Where typhra keeps settings and results.
//!
//! Everything goes through the small [`Storage`] trait (named string documents), so the
//! engine and the UI never know whether they are writing JSON files on a desktop,
//! `localStorage` in a browser, or (later) a sync backend. [`Store`] adds the typed layer:
//! settings, history and custom themes as versioned serde documents.

#![forbid(unsafe_code)]

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fmt;

use typhra_core::{History, Settings};

#[cfg(not(target_arch = "wasm32"))]
mod file;
#[cfg(target_arch = "wasm32")]
mod web;

#[cfg(not(target_arch = "wasm32"))]
pub use file::{FileStorage, data_dir};
#[cfg(target_arch = "wasm32")]
pub use web::WebStorage;

/// Why a write failed. Reads never fail: a missing or unreadable document is just absent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StorageError(pub String);

impl fmt::Display for StorageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for StorageError {}

/// A place to keep named text documents. Keys are short ASCII names (`settings`, `history`).
pub trait Storage {
    /// The document, if there is one.
    fn load(&self, key: &str) -> Option<String>;
    /// Replaces the document.
    fn save(&self, key: &str, value: &str) -> Result<(), StorageError>;
    /// Deletes the document; deleting one that isn't there is fine.
    fn remove(&self, key: &str) -> Result<(), StorageError>;
    /// A short description for the settings screen ("~/Library/…/typhra", "this browser").
    fn describe(&self) -> String;
    /// Every document in a folder beside the store's own, as `(name, contents)` sorted by
    /// name: where users drop extra data files (word lists). Backends without folders have none.
    fn folder(&self, _folder: &str) -> Vec<(String, String)> {
        Vec::new()
    }
    /// Where [`Storage::folder`] reads from, to show the user; `None` without folders.
    fn folder_location(&self, _folder: &str) -> Option<String> {
        None
    }
    /// How many recent results keep their full keystroke log. A file can hold them all; the
    /// browser's few megabytes of `localStorage` cannot.
    fn log_budget(&self) -> usize {
        usize::MAX
    }
}

/// Keeps documents in memory: for tests, headless runs, and as the fallback when the real
/// store can't be opened (so the app still works, it just forgets on exit).
#[derive(Default)]
pub struct MemoryStorage {
    docs: RefCell<BTreeMap<String, String>>,
}

impl MemoryStorage {
    pub fn new() -> Self {
        Self::default()
    }
}

impl Storage for MemoryStorage {
    fn load(&self, key: &str) -> Option<String> {
        self.docs.borrow().get(key).cloned()
    }

    fn save(&self, key: &str, value: &str) -> Result<(), StorageError> {
        self.docs.borrow_mut().insert(key.to_owned(), value.to_owned());
        Ok(())
    }

    fn remove(&self, key: &str) -> Result<(), StorageError> {
        self.docs.borrow_mut().remove(key);
        Ok(())
    }

    fn describe(&self) -> String {
        "memory only (not saved)".to_owned()
    }
}

/// The platform's persistent store: JSON files in the user's data directory on desktop,
/// `localStorage` on the web. Falls back to memory if neither can be opened.
pub fn default_storage() -> Box<dyn Storage> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        match FileStorage::in_data_dir() {
            Some(storage) => Box::new(storage),
            None => Box::new(MemoryStorage::new()),
        }
    }
    #[cfg(target_arch = "wasm32")]
    {
        match WebStorage::open() {
            Some(storage) => Box::new(storage),
            None => Box::new(MemoryStorage::new()),
        }
    }
}

const SETTINGS: &str = "settings";
const HISTORY: &str = "history";
const THEMES: &str = "themes";
const WORDS: &str = "words";

/// Typed access to what the app stores.
pub struct Store {
    backend: Box<dyn Storage>,
}

impl Store {
    pub fn new(backend: Box<dyn Storage>) -> Store {
        Store { backend }
    }

    /// The platform's persistent store.
    pub fn open() -> Store {
        Store::new(default_storage())
    }

    /// A store that forgets everything when dropped.
    pub fn in_memory() -> Store {
        Store::new(Box::new(MemoryStorage::new()))
    }

    pub fn describe(&self) -> String {
        self.backend.describe()
    }

    /// The saved settings, or the defaults.
    pub fn settings(&self) -> Settings {
        self.backend.load(SETTINGS).map_or_else(Settings::default, |json| Settings::from_json(&json))
    }

    pub fn save_settings(&self, settings: &Settings) -> Result<(), StorageError> {
        self.backend.save(SETTINGS, &settings.to_json())
    }

    /// The saved history, or an empty one.
    pub fn history(&self) -> History {
        self.backend.load(HISTORY).map_or_else(History::new, |json| History::from_json(&json))
    }

    /// Saves the history, dropping old keystroke logs first where the backend is small.
    pub fn save_history(&self, history: &History) -> Result<(), StorageError> {
        let budget = self.backend.log_budget();
        if budget >= history.results.len() {
            return self.backend.save(HISTORY, &history.to_json());
        }
        let mut trimmed = history.clone();
        trimmed.trim_logs(budget);
        self.backend.save(HISTORY, &trimmed.to_json())
    }

    pub fn clear_history(&self) -> Result<(), StorageError> {
        self.backend.remove(HISTORY)
    }

    /// Extra word lists the user has added: every readable `words/*.json` beside the saved
    /// data (on desktop), each `{"name": "...", "language": "...", "words": [...]}`. A file
    /// that isn't a valid list is skipped, and a list without a name takes its file's.
    pub fn word_lists(&self) -> Vec<typhra_core::WordList> {
        let mut lists: Vec<typhra_core::WordList> = Vec::new();
        for (file, json) in self.backend.folder(WORDS) {
            let Ok(mut list) = typhra_core::WordList::from_json(&json) else { continue };
            if list.name.trim().is_empty() {
                list.name = file;
            }
            if !typhra_core::WordList::BUILTIN.contains(&list.name.as_str()) && !lists.iter().any(|l| l.name == list.name) {
                lists.push(list);
            }
        }
        lists
    }

    /// Where extra word lists go, for the settings screen to say; `None` where there is no folder.
    pub fn word_lists_location(&self) -> Option<String> {
        self.backend.folder_location(WORDS)
    }

    /// The user's imported themes, as the JSON array they were saved as.
    pub fn custom_themes(&self) -> Option<String> {
        self.backend.load(THEMES)
    }

    pub fn save_custom_themes(&self, json: &str) -> Result<(), StorageError> {
        self.backend.save(THEMES, json)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use typhra_core::{Mode, Record, Rng, SessionOptions, TestSession};

    fn record(at: u64, rng: &mut Rng) -> Record {
        let mut s = TestSession::text(Mode::Custom, "ab cd", SessionOptions::default());
        for (i, c) in "ab cd".chars().enumerate() {
            s.on_char(c, i as f64 * 0.2);
        }
        let mut result = s.result().unwrap();
        result.mode = Mode::Time(30);
        Record::new(result, at, "english_200", typhra_core::GenOptions::default(), rng)
    }

    #[test]
    fn an_empty_store_gives_defaults() {
        let store = Store::in_memory();
        assert_eq!(store.settings(), Settings::default());
        assert!(store.history().results.is_empty());
        assert!(store.custom_themes().is_none());
    }

    #[test]
    fn settings_and_history_round_trip() {
        let store = Store::in_memory();
        let mut settings = Settings::default();
        settings.set_mode(Mode::Words(50));
        settings.theme = "paper".into();
        store.save_settings(&settings).unwrap();
        assert_eq!(store.settings(), settings);

        let mut rng = Rng::new(1);
        let mut history = History::new();
        history.add(record(1, &mut rng));
        history.add(record(2, &mut rng));
        store.save_history(&history).unwrap();
        assert_eq!(store.history(), history);

        store.clear_history().unwrap();
        assert!(store.history().results.is_empty());
    }

    /// A backend with room for only one keystroke log, as a stand-in for `localStorage`.
    struct Small(MemoryStorage);

    impl Storage for Small {
        fn load(&self, key: &str) -> Option<String> {
            self.0.load(key)
        }
        fn save(&self, key: &str, value: &str) -> Result<(), StorageError> {
            self.0.save(key, value)
        }
        fn remove(&self, key: &str) -> Result<(), StorageError> {
            self.0.remove(key)
        }
        fn describe(&self) -> String {
            "small".into()
        }
        fn log_budget(&self) -> usize {
            1
        }
    }

    #[test]
    fn a_small_backend_keeps_only_recent_keystroke_logs() {
        let store = Store::new(Box::new(Small(MemoryStorage::new())));
        let mut rng = Rng::new(2);
        let mut history = History::new();
        for at in 0..3 {
            history.add(record(at, &mut rng));
        }
        store.save_history(&history).unwrap();
        let loaded = store.history();
        assert_eq!(loaded.results.len(), 3);
        assert!(loaded.results[0].result.keystrokes.is_empty());
        assert!(loaded.results[1].result.keystrokes.is_empty());
        assert!(!loaded.results[2].result.keystrokes.is_empty());
        assert_eq!(loaded.results[0].result.wpm, history.results[0].result.wpm);
        // What is in memory keeps its logs: only the stored copy is trimmed.
        assert!(!history.results[0].result.keystrokes.is_empty());
    }

    #[test]
    fn corrupt_documents_read_as_defaults() {
        let backend = MemoryStorage::new();
        backend.save("settings", "{ not json").unwrap();
        backend.save("history", "[1,2,3]").unwrap();
        let store = Store::new(Box::new(backend));
        assert_eq!(store.settings(), Settings::default());
        assert!(store.history().results.is_empty());
    }
}
