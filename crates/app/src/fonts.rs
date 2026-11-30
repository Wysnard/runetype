//! Fonts: the bundled faces, and the list a user can choose from.
//!
//! Two typefaces carry the look (IDENTITY.md §3): Archivo for the interface and the numerals,
//! Sometype Mono for the passage.
//!
//! The test text is drawn in Rune's *mono slot*, and choosing a font swaps what is behind
//! that slot (`Tx::set_font_families`). Nothing in the typing view assumes a fixed advance:
//! the caret is placed from measured glyph positions, so proportional fonts work too.

use std::sync::Once;

/// JetBrains Mono Regular (SIL Open Font License 1.1, `assets/fonts/JetBrainsMono-LICENSE.txt`).
const JETBRAINS_MONO: &[u8] = include_bytes!("../../../assets/fonts/JetBrainsMono-Regular.ttf");

/// Sometype Mono and Archivo (SIL Open Font License 1.1; the licences sit beside the files).
const BUNDLED: [&[u8]; 5] = [
    include_bytes!("../../../assets/fonts/SometypeMono-Regular.ttf"),
    include_bytes!("../../../assets/fonts/SometypeMono-Medium.ttf"),
    include_bytes!("../../../assets/fonts/Archivo-Regular.ttf"),
    include_bytes!("../../../assets/fonts/Archivo-SemiBold.ttf"),
    include_bytes!("../../../assets/fonts/Archivo-ExtraBold.ttf"),
];

pub const DEFAULT_FAMILY: &str = typhra_core::config::DEFAULT_FONT;
/// The bundled monospace from before the redesign, still offered as a choice.
pub const CLASSIC_MONO: &str = "JetBrains Mono";
/// Rune's own embedded sans, offered as the bundled proportional choice.
pub const SANS_FAMILY: &str = "Inter";
/// The interface's family list: Archivo, then Inter for glyphs it lacks.
pub const UI_FAMILIES: &str = "Archivo, Inter";

/// The slots the app launches with: Archivo for the interface, the bundled mono for the
/// passage and the mode bar. The older mono and `ui-monospace` follow as fallbacks for
/// glyphs Sometype Mono lacks.
pub const LAUNCH_FAMILIES: (&str, &str) = (UI_FAMILIES, "Sometype Mono, JetBrains Mono, ui-monospace");

/// Registers the bundled faces with Rune's process-wide font collection. Safe to call from
/// every entry point (window, headless run, tests); it does the work once.
pub fn register() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        rune::text::add_font(JETBRAINS_MONO);
        for font in BUNDLED {
            rune::text::add_font(font);
        }
    });
}

/// The mono-slot family list for a chosen font: the choice first, then the bundled face and
/// the system's monospace, so a font that isn't installed (settings synced from another
/// machine) degrades to something sensible instead of the sans slot.
pub fn mono_stack(family: &str) -> String {
    let family = family.trim();
    if family.is_empty() || family.eq_ignore_ascii_case(DEFAULT_FAMILY) {
        return LAUNCH_FAMILIES.1.to_owned();
    }
    // A CSS family list: quote the name so a comma or a keyword in it can't split the list.
    format!("\"{}\", {}", family.replace('"', ""), LAUNCH_FAMILIES.1)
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
    let mut out = vec![
        FontChoice { name: DEFAULT_FAMILY.to_owned(), mono: true, bundled: true },
        FontChoice { name: CLASSIC_MONO.to_owned(), mono: true, bundled: true },
        FontChoice { name: SANS_FAMILY.to_owned(), mono: false, bundled: true },
    ];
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
    fn the_default_font_uses_the_launch_stack() {
        assert_eq!(mono_stack("Sometype Mono"), LAUNCH_FAMILIES.1);
        assert_eq!(mono_stack("  "), LAUNCH_FAMILIES.1);
    }

    #[test]
    fn a_chosen_font_comes_first_with_fallbacks_behind_it() {
        assert_eq!(mono_stack("Fira Code"), "\"Fira Code\", Sometype Mono, JetBrains Mono, ui-monospace");
        assert_eq!(mono_stack("Odd\"Name"), "\"OddName\", Sometype Mono, JetBrains Mono, ui-monospace");
    }

    #[test]
    fn the_bundled_fonts_lead_the_list_without_duplicates() {
        let choices = choices();
        assert_eq!(choices[0].name, "Sometype Mono");
        assert!(choices[0].bundled && choices[0].mono);
        assert_eq!(choices[1].name, "JetBrains Mono");
        assert_eq!(choices[2].name, "Inter");
        let mut names: Vec<String> = choices.iter().map(|c| c.name.to_lowercase()).collect();
        let total = names.len();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), total);
    }
}
