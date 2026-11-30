//! Fonts: the bundled monospace face, and the list a user can choose from.
//!
//! The test text is drawn in Rune's *mono slot*, and choosing a font swaps what is behind
//! that slot (`Tx::set_font_families`). Nothing in the typing view assumes a fixed advance:
//! the caret is placed from measured glyph positions, so proportional fonts work too.

use std::sync::Once;

/// JetBrains Mono Regular (SIL Open Font License 1.1, `assets/fonts/JetBrainsMono-LICENSE.txt`).
const JETBRAINS_MONO: &[u8] = include_bytes!("../../../assets/fonts/JetBrainsMono-Regular.ttf");

pub const DEFAULT_FAMILY: &str = runetype_core::config::DEFAULT_FONT;
/// Rune's own embedded sans, offered as the bundled proportional choice.
pub const SANS_FAMILY: &str = "Inter";

/// The slots the app launches with: Inter for the UI's prose, the bundled mono for everything
/// typed and tabular. `ui-monospace` follows as the fallback for glyphs JetBrains Mono lacks.
pub const LAUNCH_FAMILIES: (&str, &str) = (SANS_FAMILY, "JetBrains Mono, ui-monospace");

/// Registers the bundled faces with Rune's process-wide font collection. Safe to call from
/// every entry point (window, headless run, tests); it does the work once.
pub fn register() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        rune::text::add_font(JETBRAINS_MONO);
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
        assert_eq!(mono_stack("JetBrains Mono"), LAUNCH_FAMILIES.1);
        assert_eq!(mono_stack("  "), LAUNCH_FAMILIES.1);
    }

    #[test]
    fn a_chosen_font_comes_first_with_fallbacks_behind_it() {
        assert_eq!(mono_stack("Fira Code"), "\"Fira Code\", JetBrains Mono, ui-monospace");
        assert_eq!(mono_stack("Odd\"Name"), "\"OddName\", JetBrains Mono, ui-monospace");
    }

    #[test]
    fn the_bundled_fonts_lead_the_list_without_duplicates() {
        let choices = choices();
        assert_eq!(choices[0].name, "JetBrains Mono");
        assert!(choices[0].bundled && choices[0].mono);
        assert_eq!(choices[1].name, "Inter");
        let mut names: Vec<String> = choices.iter().map(|c| c.name.to_lowercase()).collect();
        let total = names.len();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), total);
    }
}
