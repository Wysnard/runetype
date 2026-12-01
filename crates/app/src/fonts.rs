//! Fonts: the bundled faces, and the list a user can choose from.
//!
//! One typeface carries the whole app (IDENTITY.md §3): the one the theme names (Sometype
//! Mono on the default theme) unless the user picks another, for the passage, the numerals
//! and every control alike.
//!
//! Choosing a font swaps what is behind both of Rune's font slots (`Tx::set_font_families`),
//! so every screen changes together. Nothing in the typing view assumes a fixed advance:
//! the caret is placed from measured glyph positions, so proportional fonts work too.

use std::sync::Once;

pub const DEFAULT_FAMILY: &str = typhra_core::config::DEFAULT_FONT;
/// Rune's own embedded sans: no file here, it is always there.
pub const SANS_FAMILY: &str = "Inter";

/// A font that ships with the app, so it looks the same everywhere and exists on the web.
/// Every one is under the SIL Open Font License 1.1; the licences sit beside the files.
pub struct Bundled {
    /// The family name inside the files, which is what a family list asks for.
    pub name: &'static str,
    pub mono: bool,
    pub files: &'static [&'static [u8]],
}

macro_rules! ttf {
    ($($file:literal),+) => { &[$(include_bytes!(concat!("../../../assets/fonts/", $file))),+] };
}

/// Every bundled font, in the order the settings screen and the palette offer them: the
/// monospaces, then the proportional faces. A theme may name any of these.
pub const BUNDLED: [Bundled; 9] = [
    Bundled {
        name: DEFAULT_FAMILY,
        mono: true,
        files: ttf!("SometypeMono-Regular.ttf", "SometypeMono-Medium.ttf", "SometypeMono-Bold.ttf"),
    },
    // The bundled monospace from before the redesign.
    Bundled { name: "JetBrains Mono", mono: true, files: ttf!("JetBrainsMono-Regular.ttf") },
    Bundled { name: "IBM Plex Mono", mono: true, files: ttf!("IBMPlexMono-Regular.ttf") },
    Bundled { name: "Space Mono", mono: true, files: ttf!("SpaceMono-Regular.ttf") },
    // A typewriter's face.
    Bundled { name: "Courier Prime", mono: true, files: ttf!("CourierPrime-Regular.ttf") },
    // A terminal's bitmap face.
    Bundled { name: "VT323", mono: true, files: ttf!("VT323-Regular.ttf") },
    Bundled { name: SANS_FAMILY, mono: false, files: &[] },
    // The interface's face before one font carried the whole app.
    Bundled { name: "Archivo", mono: false, files: ttf!("Archivo-Regular.ttf", "Archivo-SemiBold.ttf", "Archivo-ExtraBold.ttf") },
    // A book serif.
    Bundled { name: "Crimson Text", mono: false, files: ttf!("CrimsonText-Regular.ttf") },
];

/// Whether `family` is one of the [`BUNDLED`] fonts (any case).
pub fn is_bundled(family: &str) -> bool {
    BUNDLED.iter().any(|b| b.name.eq_ignore_ascii_case(family))
}

/// The family list behind both slots at launch: the bundled mono, then the older mono,
/// `ui-monospace` and Inter for glyphs Sometype Mono lacks (the shortcut line's key symbols).
const LAUNCH_STACK: &str = "Sometype Mono, JetBrains Mono, ui-monospace, Inter";

/// The slots the app launches with. Both hold the same list: the interface and the passage
/// are always in one font.
pub const LAUNCH_FAMILIES: (&str, &str) = (LAUNCH_STACK, LAUNCH_STACK);

/// Registers the bundled faces with Rune's process-wide font collection. Safe to call from
/// every entry point (window, headless run, tests); it does the work once.
pub fn register() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        for file in BUNDLED.iter().flat_map(|b| b.files) {
            rune::text::add_font(*file);
        }
    });
}

/// The family list for a chosen font, used for both slots: the choice first, then the
/// bundled face and the system's monospace, so a font that isn't installed (settings synced
/// from another machine) degrades to something sensible.
pub fn stack(family: &str) -> String {
    let family = family.trim();
    if family.is_empty() || family.eq_ignore_ascii_case(DEFAULT_FAMILY) {
        return LAUNCH_STACK.to_owned();
    }
    // A CSS family list: quote the name so a comma or a keyword in it can't split the list.
    format!("\"{}\", {LAUNCH_STACK}", family.replace('"', ""))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FontChoice {
    pub name: String,
    pub mono: bool,
    /// Ships with the app, so it looks the same everywhere (and exists on the web).
    pub bundled: bool,
}

/// Every font the picker offers: the bundled ones first, then installed monospace families,
/// then the rest of the system's. The web has only the bundled ones.
pub fn choices() -> Vec<FontChoice> {
    let mut out: Vec<FontChoice> = BUNDLED.iter().map(|b| FontChoice { name: b.name.to_owned(), mono: b.mono, bundled: true }).collect();
    let installed = rune::text::installed_families();
    for want_mono in [true, false] {
        for family in installed.iter().filter(|f| f.monospace() == want_mono) {
            let name = family.name();
            if !out.iter().any(|c| c.name.eq_ignore_ascii_case(name)) {
                out.push(FontChoice { name: name.to_owned(), mono: want_mono, bundled: false });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_bundled_file_carries_the_family_name_it_is_listed_under() {
        // A family list finds a face by the name inside the file: a typo here would quietly
        // fall back to Sometype Mono.
        for bundled in &BUNDLED {
            for file in bundled.files {
                let face = ttf_parser::Face::parse(file, 0).expect("a bundled font parses");
                let names: Vec<String> = face
                    .names()
                    .into_iter()
                    .filter(|n| n.name_id == ttf_parser::name_id::FAMILY || n.name_id == ttf_parser::name_id::TYPOGRAPHIC_FAMILY)
                    .filter_map(|n| n.to_string())
                    .collect();
                assert!(names.iter().any(|n| n == bundled.name), "{}: the file says {names:?}", bundled.name);
                assert_eq!(face.is_monospaced(), bundled.mono, "{}", bundled.name);
            }
        }
    }

    #[test]
    fn the_default_font_uses_the_launch_stack() {
        assert_eq!(stack("Sometype Mono"), LAUNCH_FAMILIES.0);
        assert_eq!(stack("  "), LAUNCH_FAMILIES.1);
    }

    #[test]
    fn a_chosen_font_comes_first_with_fallbacks_behind_it() {
        assert_eq!(stack("Fira Code"), "\"Fira Code\", Sometype Mono, JetBrains Mono, ui-monospace, Inter");
        assert_eq!(stack("Odd\"Name"), "\"OddName\", Sometype Mono, JetBrains Mono, ui-monospace, Inter");
    }

    #[test]
    fn the_bundled_fonts_lead_the_list_without_duplicates() {
        let choices = choices();
        assert_eq!(choices[0].name, "Sometype Mono");
        assert!(choices[0].bundled && choices[0].mono);
        for (choice, bundled) in choices.iter().zip(&BUNDLED) {
            assert_eq!(choice.name, bundled.name);
            assert!(choice.bundled);
        }
        let mut names: Vec<String> = choices.iter().map(|c| c.name.to_lowercase()).collect();
        let total = names.len();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), total);
    }
}
