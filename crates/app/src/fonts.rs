//! Fonts: where they come from, and the list a user can choose from.
//!
//! One typeface carries the whole app (IDENTITY.md §3), for the passage, the numerals and
//! every control alike. Choosing a theme sets it to the one the theme names (Sometype Mono on
//! the default theme); the user can pick another afterwards.
//!
//! No font file ships with the app. A family is either already there (Rune's own Inter, or
//! one installed on the system) or fetched from the web ([`url`], Fontsource's copies of the
//! open-licensed Google Fonts). On the desktop a fetched font is kept in the data folder's
//! `fonts/` so it works offline afterwards, and only while something still names it: a theme
//! (built in or the user's own) or the font setting. Removing the last theme that names a
//! font deletes its file ([`Downloads::want`]). In a browser the active font is fetched and
//! the browser's cache keeps it.
//!
//! Until a font arrives, text sets in the stack's fallbacks ([`stack`]), and it swaps in on
//! the next frame after. Choosing a font swaps what is behind both of Rune's font slots
//! (`Tx::set_font_families`), so every screen changes together. Nothing in the typing view
//! assumes a fixed advance: the caret is placed from measured glyph positions, so
//! proportional fonts work too.

use std::collections::{BTreeSet, HashMap};

pub const DEFAULT_FAMILY: &str = typhra_core::config::DEFAULT_FONT;
/// Rune's own embedded sans: always there, never fetched.
pub const SANS_FAMILY: &str = "Inter";

/// A font the picker offers by name, fetched from the web the first time it is needed.
pub struct Online {
    /// The family name inside the file, which is what a family list asks for.
    pub name: &'static str,
    pub mono: bool,
    /// Where to fetch it, when Fontsource's copy won't do ([`url`]).
    pub from: Option<&'static str>,
}

/// The fonts the settings screen and the palette offer before the system's: the monospaces,
/// then the proportional faces. Every built-in theme names one of these (or Inter).
pub const ONLINE: [Online; 8] = [
    Online { name: DEFAULT_FAMILY, mono: true, from: None },
    // The monospace from before the redesign.
    Online { name: "JetBrains Mono", mono: true, from: None },
    Online { name: "IBM Plex Mono", mono: true, from: None },
    Online { name: "Space Mono", mono: true, from: None },
    // A typewriter's face.
    Online { name: "Courier Prime", mono: true, from: None },
    // A terminal's bitmap face.
    Online { name: "VT323", mono: true, from: None },
    // The interface's face before one font carried the whole app.
    // Fontsource's regular Archivo calls itself "Archivo SemiBold"; Google's own is right.
    Online {
        name: "Archivo",
        mono: false,
        from: Some("https://fonts.gstatic.com/s/archivo/v25/k3k6o8UDI-1M0wlSV9XAw6lQkqWY8Q82sJaRE-NWIDdgffTTNDNp8A.ttf"),
    },
    // A book serif.
    Online { name: "Crimson Text", mono: false, from: None },
];

/// Whether `family` is one of the [`ONLINE`] fonts (any case).
pub fn is_online(family: &str) -> bool {
    ONLINE.iter().any(|f| f.name.eq_ignore_ascii_case(family))
}

/// Whether `family` is Rune's embedded sans, which needs nothing fetched.
pub fn is_builtin(family: &str) -> bool {
    family.trim().eq_ignore_ascii_case(SANS_FAMILY)
}

/// The family list behind both slots at launch: the default face (once it has arrived), the
/// system's monospace while it hasn't, and Inter for glyphs neither has (the shortcut line's
/// key symbols).
const LAUNCH_STACK: &str = "Sometype Mono, ui-monospace, Inter";

/// The slots the app launches with. Both hold the same list: the interface and the passage
/// are always in one font.
pub const LAUNCH_FAMILIES: (&str, &str) = (LAUNCH_STACK, LAUNCH_STACK);

/// The family list for a chosen font, used for both slots: the choice first, then the
/// default face and the system's monospace, so a font that hasn't arrived yet (or isn't
/// installed: settings synced from another machine) degrades to something sensible.
pub fn stack(family: &str) -> String {
    let family = family.trim();
    if family.is_empty() || family.eq_ignore_ascii_case(DEFAULT_FAMILY) {
        return LAUNCH_STACK.to_owned();
    }
    // A CSS family list: quote the name so a comma or a keyword in it can't split the list.
    format!("\"{}\", {LAUNCH_STACK}", family.replace('"', ""))
}

/// The font family the app will launch in, given the saved settings and themes: the saved
/// choice, or the active theme's font when an older settings file still says `"theme"`.
pub fn startup_family<'a>(settings: &'a typhra_core::Settings, themes: &'a crate::theme_library::ThemeLibrary) -> &'a str {
    if settings.font_family.eq_ignore_ascii_case(typhra_core::config::LEGACY_THEME_FONT) {
        &themes.active(&settings.theme).font
    } else {
        &settings.font_family
    }
}

/// The URL to fetch before the first frame on the web, or `None` when the launch font is
/// Rune's embedded sans or has no fetchable name.
pub fn startup_url(family: &str) -> Option<String> {
    let family = family.trim();
    if family.is_empty() || is_builtin(family) || id(family).is_empty() {
        return None;
    }
    Some(url(family))
}

/// Fontsource's id for a family: lower case, words joined by hyphens ("IBM Plex Mono" is
/// `ibm-plex-mono`). Also the name of its file in the desktop cache, so it never holds a path
/// separator. Empty for a name with no letters or digits.
pub fn id(family: &str) -> String {
    let mut out = String::new();
    for c in family.trim().chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_end_matches('-').to_owned()
}

/// Where a family's regular Latin face is fetched from: Fontsource's TTF on jsDelivr, which
/// any page may fetch (CORS) and Rune can read (no WOFF2), unless [`ONLINE`] names another.
pub fn url(family: &str) -> String {
    if let Some(from) = ONLINE.iter().find(|f| f.name.eq_ignore_ascii_case(family.trim())).and_then(|f| f.from) {
        return from.to_owned();
    }
    format!("https://cdn.jsdelivr.net/fontsource/fonts/{}@latest/latin-400-normal.ttf", id(family))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// Inter, inside Rune.
    Builtin,
    /// Fetched when needed ([`ONLINE`]).
    Online,
    /// Installed on this computer.
    System,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FontChoice {
    pub name: String,
    pub mono: bool,
    pub source: Source,
}

/// Every font the picker offers: the online ones and Inter first, then installed monospace
/// families, then the rest of the system's. The web has only the first group.
pub fn choices() -> Vec<FontChoice> {
    let online = ONLINE.iter().map(|f| FontChoice { name: f.name.to_owned(), mono: f.mono, source: Source::Online });
    let mut out: Vec<FontChoice> = online.collect();
    // Inter leads the proportional faces, as it did among the bundled ones.
    let first_sans = out.iter().position(|c| !c.mono).unwrap_or(out.len());
    out.insert(first_sans, FontChoice { name: SANS_FAMILY.to_owned(), mono: false, source: Source::Builtin });
    let installed = rune::text::installed_families();
    for want_mono in [true, false] {
        for family in installed.iter().filter(|f| f.monospace() == want_mono) {
            let name = family.name();
            if !out.iter().any(|c| c.name.eq_ignore_ascii_case(name)) {
                out.push(FontChoice { name: name.to_owned(), mono: want_mono, source: Source::System });
            }
        }
    }
    out
}

/// Where a family stands this run.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Status {
    /// Asked for; the fetch hasn't answered.
    Loading,
    /// Registered with Rune.
    Ready,
    /// Not fetched: not online under that name (a system font a custom theme names, say), or
    /// the network failed. Asked again next launch, not on every frame. (A browser reports
    /// its own failures.)
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    Failed,
}

/// Fetches that have finished, by [`id`]: the font, or `None` when it didn't come.
#[cfg(not(target_arch = "wasm32"))]
type Arrived = std::sync::Arc<std::sync::Mutex<Vec<(String, Option<Vec<u8>>)>>>;

/// The fonts this run has fetched or is fetching, and on the desktop the folder that keeps
/// them. A disabled one (tests and headless runs) fetches nothing and deletes nothing.
#[derive(Default)]
pub struct Downloads {
    enabled: bool,
    /// May fetch from the network; without it only what is already cached loads.
    network: bool,
    /// By [`id`].
    status: HashMap<String, Status>,
    /// Installed families, lower case, listed the first time a font not in [`ONLINE`] is asked for.
    installed: Option<BTreeSet<String>>,
    #[cfg(not(target_arch = "wasm32"))]
    dir: Option<std::path::PathBuf>,
    #[cfg(not(target_arch = "wasm32"))]
    arrived: Arrived,
}

impl Downloads {
    /// Fetches and keeps fonts: the app's normal mode.
    pub fn open() -> Downloads {
        Downloads {
            enabled: true,
            network: true,
            #[cfg(not(target_arch = "wasm32"))]
            dir: typhra_storage::data_dir().map(|d| d.join("fonts")),
            ..Downloads::default()
        }
    }

    /// Loads what the desktop cache already holds, never fetching or deleting: for the
    /// headless copy that renders a replay, which should look like the app it came from.
    pub fn cached_only() -> Downloads {
        Downloads { network: false, ..Downloads::open() }
    }

    /// Ensures the launch font is ready before the first frame, so the home screen does not
    /// flash a fallback typeface. On the desktop this reads the cache or fetches the active
    /// font with a short timeout; on the web `App::font_url` has already fetched it before
    /// `init` ran, so this only records that it is ready.
    pub fn preload_now(&mut self, family: &str) -> bool {
        if !self.enabled {
            return false;
        }
        let family = family.trim();
        let key = id(family);
        if key.is_empty() || self.status.contains_key(&key) || !self.needs_fetch(family) {
            return false;
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            if let Some(bytes) = self.dir.as_ref().and_then(|dir| std::fs::read(dir.join(format!("{key}.ttf"))).ok())
                && !rune::text::add_font(bytes).is_empty()
            {
                self.status.insert(key, Status::Ready);
                return true;
            }
            if !self.network {
                self.status.insert(key, Status::Failed);
                return false;
            }
            let bytes = fetch(&url(family), Some(std::time::Duration::from_secs(2)));
            if let (Some(bytes), Some(dir)) = (&bytes, &self.dir)
                && let Err(e) = keep(dir, &key, bytes)
            {
                eprintln!("typhra: {key} was not kept for next time: {e}");
            }
            let ok = bytes.is_some_and(|bytes| !rune::text::add_font(bytes).is_empty());
            self.status.insert(key, if ok { Status::Ready } else { Status::Failed });
            ok
        }
        #[cfg(target_arch = "wasm32")]
        {
            self.status.insert(key, Status::Ready);
            false
        }
    }

    /// Makes sure every family in `wanted` is (or is becoming) available, `active` first, and
    /// on the desktop deletes every cached font no longer in `wanted`. The desktop fetches all
    /// of them, so a theme looks right offline the first time it is picked; a browser only
    /// fetches `active` (its cache keeps the rest). Returns whether a font was registered now,
    /// so the slots should be set again.
    pub fn want(&mut self, wanted: &[String], active: &str) -> bool {
        if !self.enabled {
            return false;
        }
        let mut registered = self.ensure(active);
        if cfg!(not(target_arch = "wasm32")) {
            for family in wanted {
                registered |= self.ensure(family);
            }
            if self.network {
                self.prune(wanted);
            }
        }
        registered
    }

    /// Whether a fetch is still out, so the frame loop should keep looking for it.
    pub fn pending(&self) -> bool {
        self.status.values().any(|s| *s == Status::Loading)
    }

    /// Whether `family` needs fetching at all: not Inter, not installed on this computer.
    fn needs_fetch(&mut self, family: &str) -> bool {
        if family.is_empty() || is_builtin(family) {
            return false;
        }
        if is_online(family) {
            return true;
        }
        let installed =
            self.installed.get_or_insert_with(|| rune::text::installed_families().iter().map(|f| f.name().to_lowercase()).collect());
        !installed.contains(&family.to_lowercase())
    }

    /// Starts making `family` available unless it already is (or is on its way). Returns
    /// whether it was registered right now (from the cache).
    fn ensure(&mut self, family: &str) -> bool {
        let family = family.trim();
        let key = id(family);
        if key.is_empty() || self.status.contains_key(&key) || !self.needs_fetch(family) {
            return false;
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            if let Some(bytes) = self.dir.as_ref().and_then(|dir| std::fs::read(dir.join(format!("{key}.ttf"))).ok())
                && !rune::text::add_font(bytes).is_empty()
            {
                self.status.insert(key, Status::Ready);
                return true;
            }
            if !self.network {
                self.status.insert(key, Status::Failed);
                return false;
            }
            self.status.insert(key.clone(), Status::Loading);
            let (url, dir, arrived) = (url(family), self.dir.clone(), self.arrived.clone());
            let spawned = std::thread::Builder::new().name(format!("font {key}")).spawn(move || {
                let bytes = fetch(&url, None);
                if let (Some(bytes), Some(dir)) = (&bytes, dir)
                    && let Err(e) = keep(&dir, &key, bytes)
                {
                    eprintln!("typhra: {key} was not kept for next time: {e}");
                }
                if let Ok(mut arrived) = arrived.lock() {
                    arrived.push((key, bytes));
                }
            });
            if spawned.is_err() {
                self.status.insert(id(family), Status::Failed);
            }
            false
        }
        #[cfg(target_arch = "wasm32")]
        {
            // Rune fetches it, registers it and redraws; a failure is reported in the console.
            rune::web::font_url_now(&url(family));
            self.status.insert(key, Status::Ready);
            false
        }
    }

    /// Registers fonts whose fetch has finished since the last call. Returns whether any did,
    /// so the slots should be set again.
    pub fn collect(&mut self, tx: &mut rune::Tx) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let done = match self.arrived.lock() {
                Ok(mut arrived) => std::mem::take(&mut *arrived),
                Err(_) => return false,
            };
            let mut registered = false;
            for (key, bytes) in done {
                let ok = bytes.is_some_and(|bytes| !tx.add_font(bytes).is_empty());
                self.status.insert(key, if ok { Status::Ready } else { Status::Failed });
                registered |= ok;
            }
            registered
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = tx;
            false
        }
    }

    /// Deletes the cached fonts nothing names any more. Only `.ttf` files directly in the
    /// cache folder are touched.
    #[cfg(not(target_arch = "wasm32"))]
    fn prune(&self, wanted: &[String]) {
        let Some(dir) = &self.dir else { return };
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        let keep: BTreeSet<String> = wanted.iter().map(|f| id(f)).collect();
        for entry in entries.flatten() {
            let path = entry.path();
            let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or_default();
            if path.extension().is_some_and(|e| e == "ttf")
                && !keep.contains(stem)
                && let Err(e) = std::fs::remove_file(&path)
            {
                eprintln!("typhra: {} was not deleted: {e}", path.display());
            }
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn prune(&self, _wanted: &[String]) {}
}

/// The font at `url`, or `None` when it isn't there or the network failed.
#[cfg(not(target_arch = "wasm32"))]
fn fetch(url: &str, timeout: Option<std::time::Duration>) -> Option<Vec<u8>> {
    let response = ureq::get(url).config().timeout_global(timeout).build().call();
    match response {
        Ok(mut response) => match response.body_mut().with_config().limit(16 << 20).read_to_vec() {
            Ok(bytes) => Some(bytes),
            Err(e) => {
                eprintln!("typhra: {url} did not download: {e}");
                None
            }
        },
        // A 404 is a font that isn't online under that name: nothing to say.
        Err(ureq::Error::StatusCode(404)) => None,
        Err(e) => {
            eprintln!("typhra: {url} did not download: {e}");
            None
        }
    }
}

/// Writes a fetched font into the cache, through a temporary file so a crash never leaves
/// half a font to load next launch.
#[cfg(not(target_arch = "wasm32"))]
fn keep(dir: &std::path::Path, key: &str, bytes: &[u8]) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let tmp = dir.join(format!("{key}.ttf.tmp"));
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, dir.join(format!("{key}.ttf")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_font_uses_the_launch_stack() {
        assert_eq!(stack("Sometype Mono"), LAUNCH_FAMILIES.0);
        assert_eq!(stack("  "), LAUNCH_FAMILIES.1);
    }

    #[test]
    fn a_chosen_font_comes_first_with_fallbacks_behind_it() {
        assert_eq!(stack("Fira Code"), "\"Fira Code\", Sometype Mono, ui-monospace, Inter");
        assert_eq!(stack("Odd\"Name"), "\"OddName\", Sometype Mono, ui-monospace, Inter");
    }

    #[test]
    fn a_family_maps_to_its_fontsource_id_and_url() {
        assert_eq!(id("IBM Plex Mono"), "ibm-plex-mono");
        assert_eq!(id("VT323"), "vt323");
        assert_eq!(id("  ../Odd  Name!  "), "odd-name");
        assert_eq!(id("///"), "");
        assert_eq!(url("Crimson Text"), "https://cdn.jsdelivr.net/fontsource/fonts/crimson-text@latest/latin-400-normal.ttf");
    }

    #[test]
    fn the_online_fonts_lead_the_list_without_duplicates() {
        let choices = choices();
        assert_eq!(choices[0].name, "Sometype Mono");
        assert!(choices[0].mono && choices[0].source == Source::Online);
        assert!(choices.iter().any(|c| c.name == SANS_FAMILY && c.source == Source::Builtin));
        for online in &ONLINE {
            assert!(choices.iter().any(|c| c.name == online.name && c.source == Source::Online), "{}", online.name);
        }
        let mut names: Vec<String> = choices.iter().map(|c| c.name.to_lowercase()).collect();
        let total = names.len();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), total);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn a_cached_font_nothing_names_is_deleted_and_the_rest_kept() {
        let dir = std::env::temp_dir().join(format!("typhra-fonts-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for name in ["vt323.ttf", "crimson-text.ttf", "notes.txt"] {
            std::fs::write(dir.join(name), b"not really a font").unwrap();
        }
        let downloads = Downloads { enabled: true, network: true, dir: Some(dir.clone()), ..Downloads::default() };
        downloads.prune(&["VT323".to_owned()]);
        assert!(dir.join("vt323.ttf").exists(), "still named by a theme");
        assert!(!dir.join("crimson-text.ttf").exists(), "named by nothing");
        assert!(dir.join("notes.txt").exists(), "not a font file: left alone");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Needs the network: `cargo test -p typhra fonts -- --ignored`.
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    #[ignore]
    fn each_online_font_downloads_under_the_family_name_it_is_listed_under() {
        // A family list finds a face by the name inside the file: a mismatch here would quietly
        // fall back to the system's monospace.
        for online in &ONLINE {
            let bytes = fetch(&url(online.name), None).unwrap_or_else(|| panic!("{} did not download", online.name));
            let families = rune::text::add_font(bytes);
            assert!(families.iter().any(|f| f == online.name), "{}: the file says {families:?}", online.name);
        }
        assert_eq!(fetch(&url("No Such Font Anywhere"), None), None);
    }

    #[test]
    fn startup_family_and_url_resolve_the_launch_font() {
        let themes = crate::theme_library::ThemeLibrary::load(&typhra_storage::Store::in_memory());
        let mut settings = typhra_core::Settings::default();
        assert_eq!(startup_family(&settings, &themes), DEFAULT_FAMILY);
        assert_eq!(startup_url(DEFAULT_FAMILY), Some(url(DEFAULT_FAMILY)));

        // Legacy "theme" font resolves to the active theme's font.
        settings.theme = "paper".into();
        settings.font_family = typhra_core::config::LEGACY_THEME_FONT.into();
        let paper_font = themes.active("paper").font.clone();
        assert_eq!(startup_family(&settings, &themes), paper_font);

        // Built-in Inter needs no network fetch.
        assert_eq!(startup_url(SANS_FAMILY), None);
        assert_eq!(startup_url("inter"), None);
        assert_eq!(startup_url("  "), None);
        assert_eq!(startup_url("///"), None);
    }

    #[test]
    fn a_disabled_downloader_does_nothing() {
        let mut downloads = Downloads::default();
        assert!(!downloads.preload_now("VT323"));
        assert!(!downloads.want(&["VT323".to_owned()], "VT323"));
        assert!(!downloads.pending());
    }
}
