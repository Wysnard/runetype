//! Web storage: the browser's `localStorage`, one entry per document.

use crate::{Storage, StorageError};

/// Entries are namespaced so they don't collide with anything else on the origin.
const PREFIX: &str = "typhra.";
/// The prefix from when the app was called runetype: read when the new entry is missing, so
/// settings and results carry over.
const OLD_PREFIX: &str = "runetype.";

/// Documents as `localStorage["typhra.<key>"]`.
pub struct WebStorage {
    storage: web_sys::Storage,
}

impl WebStorage {
    /// `None` when the page has no `localStorage` (a sandboxed frame, or storage blocked in
    /// the browser's privacy settings); the app then runs from memory.
    pub fn open() -> Option<WebStorage> {
        let storage = web_sys::window()?.local_storage().ok()??;
        Some(WebStorage { storage })
    }
}

impl Storage for WebStorage {
    fn load(&self, key: &str) -> Option<String> {
        let current = self.storage.get_item(&format!("{PREFIX}{key}")).ok()?;
        current.or_else(|| self.storage.get_item(&format!("{OLD_PREFIX}{key}")).ok()?)
    }

    fn save(&self, key: &str, value: &str) -> Result<(), StorageError> {
        // The usual failure is the quota (about 5 MB an origin).
        self.storage
            .set_item(&format!("{PREFIX}{key}"), value)
            .map_err(|_| StorageError(format!("the browser refused to store `{key}` (storage full or blocked)")))
    }

    fn remove(&self, key: &str) -> Result<(), StorageError> {
        let _ = self.storage.remove_item(&format!("{OLD_PREFIX}{key}"));
        self.storage.remove_item(&format!("{PREFIX}{key}")).map_err(|_| StorageError(format!("the browser refused to delete `{key}`")))
    }

    fn describe(&self) -> String {
        "this browser (localStorage)".to_owned()
    }

    /// A keystroke log is a few kilobytes; fifty of them leave most of the quota for the
    /// history's numbers, which are kept for every result.
    fn log_budget(&self) -> usize {
        50
    }
}
