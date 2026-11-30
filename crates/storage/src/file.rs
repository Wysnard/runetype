//! Desktop storage: one JSON file per document in the user's data directory.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::{Storage, StorageError};

/// Where Typhra's files live. `TYPHRA_DATA_DIR` overrides it (for tests and portable
/// installs); otherwise it follows each platform's convention:
///
/// - macOS: `~/Library/Application Support/typhra`
/// - Windows: `%APPDATA%\typhra`
/// - elsewhere: `$XDG_DATA_HOME/typhra`, or `~/.local/share/typhra`
pub fn data_dir() -> Option<PathBuf> {
    let env = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    if let Some(dir) = env("TYPHRA_DATA_DIR") {
        return Some(dir);
    }
    let base = if cfg!(target_os = "macos") {
        env("HOME")?.join("Library").join("Application Support")
    } else if cfg!(windows) {
        env("APPDATA")?
    } else {
        env("XDG_DATA_HOME").or_else(|| env("HOME").map(|home| home.join(".local").join("share")))?
    };
    let dir = base.join("typhra");
    // The app was called runetype before: carry its folder over the first time.
    let old = base.join("runetype");
    if !dir.exists() && old.is_dir() {
        let _ = fs::rename(&old, &dir);
    }
    Some(dir)
}

/// Documents as `<dir>/<key>.json`.
pub struct FileStorage {
    dir: PathBuf,
}

impl FileStorage {
    /// Stores documents under `dir`, creating it on the first write.
    pub fn new(dir: impl Into<PathBuf>) -> FileStorage {
        FileStorage { dir: dir.into() }
    }

    /// Stores documents in [`data_dir`], if the platform says where that is.
    pub fn in_data_dir() -> Option<FileStorage> {
        data_dir().map(FileStorage::new)
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn path(&self, key: &str) -> PathBuf {
        // Keys are the store's own constants, but never let one walk out of the directory.
        let safe: String = key.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
        self.dir.join(format!("{safe}.json"))
    }
}

fn io(context: &str, path: &Path, error: std::io::Error) -> StorageError {
    StorageError(format!("{context} {}: {error}", path.display()))
}

impl Storage for FileStorage {
    fn load(&self, key: &str) -> Option<String> {
        fs::read_to_string(self.path(key)).ok()
    }

    /// Writes to a temporary file and renames it over the document, so a crash or a full
    /// disk mid-write leaves the previous version intact rather than half a file.
    fn save(&self, key: &str, value: &str) -> Result<(), StorageError> {
        fs::create_dir_all(&self.dir).map_err(|e| io("could not create", &self.dir, e))?;
        let path = self.path(key);
        let tmp = path.with_extension("json.tmp");
        let written = (|| {
            let mut file = fs::File::create(&tmp)?;
            file.write_all(value.as_bytes())?;
            file.sync_all()
        })();
        if let Err(e) = written {
            let _ = fs::remove_file(&tmp);
            return Err(io("could not write", &tmp, e));
        }
        fs::rename(&tmp, &path).map_err(|e| {
            let _ = fs::remove_file(&tmp);
            io("could not replace", &path, e)
        })
    }

    fn remove(&self, key: &str) -> Result<(), StorageError> {
        let path = self.path(key);
        match fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(io("could not delete", &path, e)),
        }
    }

    fn describe(&self) -> String {
        self.dir.display().to_string()
    }

    fn folder(&self, folder: &str) -> Vec<(String, String)> {
        let Ok(entries) = fs::read_dir(self.dir.join(folder)) else { return Vec::new() };
        let mut docs: Vec<(String, String)> = entries
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("json")))
            .filter_map(|path| {
                let name = path.file_stem()?.to_string_lossy().into_owned();
                // A word list is kilobytes; anything huge is not one, and is not read.
                let small = fs::metadata(&path).is_ok_and(|meta| meta.len() <= 8 * 1024 * 1024);
                small.then(|| fs::read_to_string(&path).ok()).flatten().map(|text| (name, text))
            })
            .collect();
        docs.sort();
        docs
    }

    fn folder_location(&self, folder: &str) -> Option<String> {
        Some(self.dir.join(folder).display().to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fresh directory under the system temp dir, removed when dropped.
    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> TempDir {
            let dir = std::env::temp_dir().join(format!("typhra-test-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            TempDir(dir)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn documents_round_trip_through_files() {
        let tmp = TempDir::new("roundtrip");
        let storage = FileStorage::new(tmp.0.join("nested").join("dir"));
        assert_eq!(storage.load("settings"), None);
        storage.save("settings", r#"{"theme":"paper"}"#).unwrap();
        assert_eq!(storage.load("settings").as_deref(), Some(r#"{"theme":"paper"}"#));
        storage.save("settings", "{}").unwrap();
        assert_eq!(storage.load("settings").as_deref(), Some("{}"));
        assert!(storage.dir().join("settings.json").is_file());
        assert!(!storage.dir().join("settings.json.tmp").exists(), "no temporary file is left behind");
    }

    #[test]
    fn removing_is_idempotent() {
        let tmp = TempDir::new("remove");
        let storage = FileStorage::new(&tmp.0);
        storage.remove("history").unwrap();
        storage.save("history", "{}").unwrap();
        storage.remove("history").unwrap();
        storage.remove("history").unwrap();
        assert_eq!(storage.load("history"), None);
    }

    #[test]
    fn a_key_cannot_escape_the_directory() {
        let tmp = TempDir::new("escape");
        let storage = FileStorage::new(tmp.0.join("inner"));
        storage.save("../outside", "x").unwrap();
        assert!(!tmp.0.join("outside.json").exists());
        assert_eq!(storage.load("../outside").as_deref(), Some("x"));
    }

    #[test]
    fn an_unwritable_location_is_an_error_not_a_panic() {
        let tmp = TempDir::new("unwritable");
        fs::create_dir_all(&tmp.0).unwrap();
        let blocker = tmp.0.join("file");
        fs::write(&blocker, "not a directory").unwrap();
        let storage = FileStorage::new(blocker.join("child"));
        let error = storage.save("settings", "{}").unwrap_err();
        assert!(error.to_string().contains("could not create"), "{error}");
        assert_eq!(storage.load("settings"), None);
    }

    #[test]
    fn word_lists_load_from_the_words_folder() {
        let tmp = TempDir::new("words");
        let words = tmp.0.join("words");
        fs::create_dir_all(&words).unwrap();
        fs::write(words.join("b_french.json"), r#"{"name":"french_50","language":"french","words":["le","de","un","être"]}"#).unwrap();
        fs::write(words.join("a_unnamed.json"), r#"{"name":"","words":["uno","dos","tres"]}"#).unwrap();
        fs::write(words.join("broken.json"), "{ nope").unwrap();
        fs::write(words.join("shadow.json"), r#"{"name":"english_200","words":["a","b"]}"#).unwrap();
        fs::write(words.join("notes.txt"), "not a list").unwrap();
        let store = crate::Store::new(Box::new(FileStorage::new(&tmp.0)));
        let lists = store.word_lists();
        let names: Vec<&str> = lists.iter().map(|l| l.name.as_str()).collect();
        assert_eq!(names, ["a_unnamed", "french_50"], "sorted by file; broken, shadowing and non-JSON files are skipped");
        assert_eq!(lists[1].words, ["le", "de", "un", "être"]);
        assert_eq!(store.word_lists_location().unwrap(), words.display().to_string());
        // No folder at all is simply no extra lists.
        assert!(crate::Store::new(Box::new(FileStorage::new(tmp.0.join("elsewhere")))).word_lists().is_empty());
    }

    #[test]
    fn the_store_persists_across_instances() {
        use typhra_core::{Mode, Settings};
        let tmp = TempDir::new("store");
        let mut settings = Settings::default();
        settings.set_mode(Mode::Time(120));
        crate::Store::new(Box::new(FileStorage::new(&tmp.0))).save_settings(&settings).unwrap();
        let reopened = crate::Store::new(Box::new(FileStorage::new(&tmp.0)));
        assert_eq!(reopened.settings(), settings);
        assert_eq!(reopened.describe(), tmp.0.display().to_string());
    }
}
