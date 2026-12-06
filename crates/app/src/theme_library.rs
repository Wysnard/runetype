//! The themes on offer, built-in and the user's own, and the stored documents behind the
//! user's own. Everything here is plain data work over a [`Store`]: what to say about it, which
//! theme to switch to and what the UI does next is up to [`crate::State`].

use serde_json::Value;
use typhra_storage::Store;

use crate::theme::{Theme, Tweak};

/// Every theme on offer: the built-in ones first, in their fixed order, then the user's own.
/// A built-in theme is never changed here; changing one makes the user's own copy instead.
#[derive(Clone, Debug)]
pub struct ThemeLibrary {
    themes: Vec<Theme>,
}

/// A theme added from pasted JSON.
#[derive(Debug)]
pub struct Imported {
    pub id: String,
    pub name: String,
    /// The name of the user's own theme it replaced, when the pasted theme had the same id:
    /// pasting a theme back in is how an edited copy comes over from another device.
    pub replaced: Option<String>,
    /// Whether its document reached storage; the theme is in use either way.
    pub saved: Result<(), String>,
}

/// A change made to a theme's look by [`ThemeLibrary::tweak`].
#[derive(Debug)]
pub struct Tweaked {
    /// The theme that now has the change: the one tweaked when it was the user's own, otherwise
    /// a new copy of it.
    pub id: String,
    pub name: String,
    /// Whether its document reached storage; the change is in use either way.
    pub saved: Result<(), String>,
}

impl ThemeLibrary {
    /// The built-in themes and the user's own as stored.
    pub fn load(store: &Store) -> ThemeLibrary {
        let mut themes = Theme::builtin();
        if let Some(json) = store.custom_themes() {
            let custom = Theme::custom_from_json(&json, &themes);
            themes.extend(custom);
        }
        ThemeLibrary { themes }
    }

    pub fn iter(&self) -> std::slice::Iter<'_, Theme> {
        self.themes.iter()
    }

    pub fn as_slice(&self) -> &[Theme] {
        &self.themes
    }

    pub fn get(&self, id: &str) -> Option<&Theme> {
        self.themes.iter().find(|t| t.id == id)
    }

    /// The theme with `id`; an unknown id (a removed custom theme) falls back to the default.
    pub fn active(&self, id: &str) -> &Theme {
        self.get(id).unwrap_or(&self.themes[0])
    }

    /// Adds `theme` as a new theme of the user's own and stores it.
    pub fn add(&mut self, store: &Store, theme: Theme) -> Result<(), String> {
        let saved = save_doc(store, &theme.id, Some(theme.to_value()));
        self.themes.push(theme);
        saved
    }

    /// Adds a theme from pasted JSON, replacing one of the user's own with the same id (and
    /// saying which). A theme may not take a built-in theme's id or name, nor the name of
    /// another theme of the user's: two swatches with one name couldn't be told apart.
    pub fn import(&mut self, store: &Store, json: &str) -> Result<Imported, String> {
        let mut theme = Theme::from_json(json)?;
        let same_name = |t: &Theme| t.name.trim().eq_ignore_ascii_case(theme.name.trim());
        if self.themes.iter().any(|t| !t.custom && (t.id == theme.id || same_name(t))) {
            return Err(format!("\"{}\" is the name of a built-in theme; give yours another name", theme.name));
        }
        if self.themes.iter().any(|t| t.id != theme.id && same_name(t)) {
            return Err(format!("Another theme is already called \"{}\"; give yours another name", theme.name));
        }
        let replaced = self.get(&theme.id).map(|t| t.name.clone());
        // Keep the document as pasted, so a theme round-trips exactly and can carry fields
        // this version doesn't read. `from_json` has already read the same text, so this holds.
        let doc = serde_json::from_str(json).map_err(|e| e.to_string())?;
        theme.custom = true;
        let id = theme.id.clone();
        let name = theme.name.clone();
        self.themes.retain(|t| t.id != id);
        self.themes.push(theme);
        let saved = save_doc(store, &id, Some(doc));
        Ok(Imported { id, name, replaced, saved })
    }

    /// Changes one thing about the look of `current`. A built-in theme is never changed: the
    /// change goes into a new copy of it ("Rune (edited)"), so the preset is always there to go
    /// back to. Returns `None` when the tweak changes nothing, and then no copy is made.
    pub fn tweak(&mut self, store: &Store, current: &Theme, tweak: Tweak) -> Option<Tweaked> {
        let mut probe = current.clone();
        tweak.clone().apply(&mut probe);
        if probe == *current {
            return None;
        }
        let mut edited = if current.custom { current.clone() } else { current.copy_for_editing(&self.themes) };
        tweak.apply(&mut edited);
        let id = edited.id.clone();
        match self.themes.iter_mut().find(|t| t.id == id) {
            Some(theme) => *theme = edited.clone(),
            None => self.themes.push(edited.clone()),
        }
        // Write the look over the stored document, keeping any fields this version doesn't read.
        let mut doc = stored_doc(store, &id).unwrap_or_default();
        if !doc.is_object() {
            doc = serde_json::json!({});
        }
        let fresh = edited.to_value();
        for (key, value) in fresh.as_object().into_iter().flatten() {
            match (doc.get_mut(key), value) {
                (Some(Value::Object(old)), Value::Object(new)) => old.extend(new.clone()),
                _ => doc[key] = value.clone(),
            }
        }
        let saved = save_doc(store, &id, Some(doc));
        Some(Tweaked { id, name: edited.name, saved })
    }

    /// Renames the theme `id`, which must be the user's own. Its id stays as it is, so the
    /// settings that point at it and the saved document still match. The error says why a name
    /// can't be used.
    pub fn rename(&mut self, store: &Store, id: &str, name: &str) -> Result<(), String> {
        let name = name.trim();
        let current = self.active(id).clone();
        if !current.custom {
            return Err(format!("{} is built in and keeps its name", current.name));
        }
        if name.is_empty() {
            return Err("A theme needs a name.".to_owned());
        }
        if self.themes.iter().any(|t| t.id != current.id && t.name.eq_ignore_ascii_case(name)) {
            return Err(format!("Another theme is already called \"{name}\"."));
        }
        if name == current.name {
            return Ok(());
        }
        let mut renamed = current;
        renamed.name = name.to_owned();
        if let Some(theme) = self.themes.iter_mut().find(|t| t.id == renamed.id) {
            theme.name = renamed.name.clone();
        }
        let id = renamed.id.clone();
        let mut doc = stored_doc(store, &id).unwrap_or_default();
        if !doc.is_object() {
            doc = renamed.to_value();
        }
        doc["name"] = name.into();
        // Pinned: without it the id would follow the new name the next time the theme loads.
        doc["id"] = id.clone().into();
        save_doc(store, &id, Some(doc))
    }

    /// Removes one of the user's own themes and its stored document. Returns `None` when there
    /// is no such theme (a built-in one is never removed), else whether storage let it go.
    pub fn remove(&mut self, store: &Store, id: &str) -> Option<Result<(), String>> {
        if !self.themes.iter().any(|t| t.id == id && t.custom) {
            return None;
        }
        self.themes.retain(|t| t.id != id);
        Some(save_doc(store, id, None))
    }

    /// `theme` as JSON, as it would be imported: for the user's own themes the saved document
    /// (with any fields this version doesn't read), otherwise every colour and look setting
    /// written out.
    pub fn json(store: &Store, theme: &Theme) -> String {
        let stored = theme.custom.then(|| stored_doc(store, &theme.id));
        let doc = stored.flatten().unwrap_or_else(|| theme.to_value());
        serde_json::to_string_pretty(&doc).unwrap_or_default()
    }
}

impl<'a> IntoIterator for &'a ThemeLibrary {
    type Item = &'a Theme;
    type IntoIter = std::slice::Iter<'a, Theme>;

    fn into_iter(self) -> Self::IntoIter {
        self.themes.iter()
    }
}

/// The user's theme documents as stored: none when nothing is stored yet. Stored themes that
/// can't be read are an error, not an empty list, so that saving never writes over them.
fn stored_docs(store: &Store) -> Result<Vec<Value>, String> {
    let Some(json) = store.custom_themes() else { return Ok(Vec::new()) };
    match serde_json::from_str(&json) {
        Ok(Value::Array(docs)) => Ok(docs),
        _ => Err("your saved themes could not be read, so they were left as they are".to_owned()),
    }
}

/// The stored document of the user's theme `id`, if there is one.
fn stored_doc(store: &Store, id: &str) -> Option<Value> {
    stored_docs(store).ok()?.into_iter().find(|v| Theme::from_value(v).is_ok_and(|t| t.id == id))
}

/// Saves the user's themes with `id`'s document replaced by `doc`, or removed. When the stored
/// themes can't be read it writes nothing: replacing them would lose every other theme in them.
fn save_doc(store: &Store, id: &str, doc: Option<Value>) -> Result<(), String> {
    let mut stored = stored_docs(store)?;
    stored.retain(|v| Theme::from_value(v).map_or(true, |t| t.id != id));
    stored.extend(doc);
    store.save_custom_themes(&Value::Array(stored).to_string()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use typhra_core::IconStyle;

    use super::*;

    /// A user's theme as JSON: the built-in "rune" under another name, with a field this
    /// version doesn't read.
    fn pasted(name: &str) -> String {
        let mut doc = Theme::builtin().into_iter().find(|t| t.id == "rune").unwrap().to_value();
        doc["name"] = name.into();
        doc.as_object_mut().unwrap().remove("id");
        doc["future"] = "kept".into();
        doc.to_string()
    }

    #[test]
    fn an_imported_theme_is_kept_as_pasted_and_comes_back_on_load() {
        let store = Store::in_memory();
        let mut library = ThemeLibrary::load(&store);
        let builtin = library.iter().count();
        let imported = library.import(&store, &pasted("Dusk")).unwrap();
        assert_eq!(imported.name, "Dusk");
        assert!(imported.saved.is_ok());
        assert!(library.get(&imported.id).is_some_and(|t| t.custom));

        let reloaded = ThemeLibrary::load(&store);
        assert_eq!(reloaded.iter().count(), builtin + 1);
        let json: Value = serde_json::from_str(&ThemeLibrary::json(&store, reloaded.get(&imported.id).unwrap())).unwrap();
        assert_eq!(json["future"], "kept", "fields this version doesn't read survive");

        assert_eq!(imported.replaced, None);

        // Importing it again replaces it rather than adding a second, and says so.
        let again = library.import(&store, &pasted("Dusk")).unwrap();
        assert_eq!(again.replaced.as_deref(), Some("Dusk"));
        assert_eq!(library.iter().count(), builtin + 1);
    }

    #[test]
    fn an_import_may_not_take_a_built_in_name() {
        let store = Store::in_memory();
        let mut library = ThemeLibrary::load(&store);
        let error = library.import(&store, &pasted("Rune")).unwrap_err();
        assert_eq!(error, "\"Rune\" is the name of a built-in theme; give yours another name");
        assert!(library.import(&store, "{").is_err());
        // An id of its own doesn't let it take the name either, in any case.
        let mut pinned: Value = serde_json::from_str(&pasted("rune ")).unwrap();
        pinned["id"] = "my-rune".into();
        let error = library.import(&store, &pinned.to_string()).unwrap_err();
        assert_eq!(error, "\"rune \" is the name of a built-in theme; give yours another name");
        assert_eq!(store.custom_themes(), None, "nothing was stored");
    }

    #[test]
    fn an_import_may_not_take_the_name_of_another_of_the_users_themes() {
        let store = Store::in_memory();
        let mut library = ThemeLibrary::load(&store);
        library.import(&store, &pasted("Dusk")).unwrap();
        let mut other: Value = serde_json::from_str(&pasted("DUSK")).unwrap();
        other["id"] = "another-dusk".into();
        let error = library.import(&store, &other.to_string()).unwrap_err();
        assert_eq!(error, "Another theme is already called \"DUSK\"; give yours another name");
        assert_eq!(library.iter().filter(|t| t.custom).count(), 1);
    }

    #[test]
    fn tweaking_a_built_in_theme_makes_a_copy_and_tweaking_the_copy_changes_it() {
        let store = Store::in_memory();
        let mut library = ThemeLibrary::load(&store);
        let rune = library.get("rune").unwrap().clone();
        let round = if rune.icons == IconStyle::Round { IconStyle::Cut } else { IconStyle::Round };

        let same = library.tweak(&store, &rune, Tweak::Icons(rune.icons));
        assert!(same.is_none(), "choosing what is already chosen makes no copy");

        let copy = library.tweak(&store, &rune, Tweak::Icons(round)).unwrap();
        assert_eq!(copy.name, "Rune (edited)");
        assert_ne!(copy.id, "rune");
        assert_eq!(library.get("rune").unwrap(), &rune, "the preset stays as it was");
        let edited = library.get(&copy.id).unwrap().clone();
        assert!(edited.custom);
        assert_eq!(edited.icons, round);

        let count = library.iter().count();
        let again = library.tweak(&store, &edited, Tweak::Icons(rune.icons)).unwrap();
        assert_eq!(again.id, copy.id, "the user's own theme is changed in place");
        assert_eq!(library.iter().count(), count);
        assert_eq!(ThemeLibrary::load(&store).get(&copy.id).unwrap().icons, rune.icons);
    }

    #[test]
    fn only_the_users_own_theme_takes_a_free_name() {
        let store = Store::in_memory();
        let mut library = ThemeLibrary::load(&store);
        assert_eq!(library.rename(&store, "rune", "Mine").unwrap_err(), "Rune is built in and keeps its name");

        let id = library.import(&store, &pasted("Dusk")).unwrap().id;
        assert_eq!(library.rename(&store, &id, "   ").unwrap_err(), "A theme needs a name.");
        assert_eq!(library.rename(&store, &id, "rune").unwrap_err(), "Another theme is already called \"rune\".");
        assert!(library.rename(&store, &id, "Dusk").is_ok(), "its own name is fine");
        library.rename(&store, &id, "  Night drive ").unwrap();
        assert_eq!(library.get(&id).unwrap().name, "Night drive");

        // The id is pinned, so the stored theme comes back under the same id with the new name.
        let reloaded = ThemeLibrary::load(&store);
        assert_eq!(reloaded.get(&id).unwrap().name, "Night drive");
    }

    #[test]
    fn removing_drops_the_users_theme_and_leaves_built_ins_alone() {
        let store = Store::in_memory();
        let mut library = ThemeLibrary::load(&store);
        assert!(library.remove(&store, "rune").is_none(), "a built-in theme is never removed");
        assert!(library.remove(&store, "nothing").is_none());

        let id = library.import(&store, &pasted("Dusk")).unwrap().id;
        assert!(library.remove(&store, &id).unwrap().is_ok());
        assert!(library.get(&id).is_none());
        assert!(library.get("rune").is_some());
        assert!(ThemeLibrary::load(&store).get(&id).is_none());
        assert_eq!(library.active(&id).id, library.as_slice()[0].id, "an unknown id falls back to the default");
    }

    #[test]
    fn saved_themes_that_cant_be_read_are_never_written_over() {
        for unreadable in ["{\"truncated\": [", "{\"not\": \"an array\"}"] {
            let store = Store::in_memory();
            store.save_custom_themes(unreadable).unwrap();
            let mut library = ThemeLibrary::load(&store);

            let imported = library.import(&store, &pasted("Dusk")).unwrap();
            assert!(imported.saved.is_err(), "the import says it was not saved");
            assert!(library.get(&imported.id).is_some(), "the theme is still in use for this session");
            let rune = library.get("rune").unwrap().clone();
            assert!(library.tweak(&store, &rune, Tweak::Icons(IconStyle::Round)).unwrap().saved.is_err());
            assert!(library.rename(&store, &imported.id, "Night").is_err());
            assert!(library.remove(&store, &imported.id).unwrap().is_err());
            assert_eq!(store.custom_themes().as_deref(), Some(unreadable), "the stored themes are as they were");
        }
    }
}
