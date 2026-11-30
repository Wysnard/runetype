//! Themes as data. A theme is a small JSON file in Rune's theme format (`rune::Theme`): a
//! palette section for one appearance, plus the *material* choices from CONCEPT.md §4: what
//! ignition, errors and the surface look like. The same format loads the built-in themes and
//! the ones a user imports.

use rune::Color;
use rune_kit::{Kit, PaletteSeed};
use serde_json::Value;

/// What a correctly typed letter does beyond changing colour.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Ignition {
    /// The letter brightens to full contrast. Nothing else.
    #[default]
    Plain,
    /// The letter also glows, and typed text lights the page around it (at `Full` and above).
    Glow,
}

/// What a mistake does beyond turning red.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ErrorFx {
    /// A small spring shake of the word.
    #[default]
    Shake,
    /// A shake plus a red flare under the letter (at `Full` and above).
    Flare,
}

/// What is behind the text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Surface {
    #[default]
    Flat,
    /// A soft vignette, like light falling off across stone or paper.
    Grain,
    /// A slow two-colour wash from the accent.
    Gradient,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    /// Stable identifier stored in settings (`slate`, `paper`, or a slug of an imported name).
    pub id: String,
    pub name: String,
    pub vibe: String,
    pub dark: bool,
    pub bg: Color,
    /// Typed text, and the UI's primary text.
    pub text: Color,
    /// Untyped text and secondary UI: quiet but readable.
    pub sub: Color,
    /// The caret, the live numbers, selected controls.
    pub accent: Color,
    pub error: Color,
    /// Extra characters typed past a word: a dimmer error.
    pub error_extra: Color,
    pub ignition: Ignition,
    pub error_fx: ErrorFx,
    pub surface: Surface,
    /// The key sound that suits it, used when the sound setting is "theme".
    pub sound: typhra_core::SoundPack,
    /// Whether the user imported it (and so can remove it).
    pub custom: bool,
}

const BUILTIN: [&str; 8] = [
    include_str!("../../../assets/themes/navy.json"),
    include_str!("../../../assets/themes/slate.json"),
    include_str!("../../../assets/themes/paper.json"),
    include_str!("../../../assets/themes/rune.json"),
    include_str!("../../../assets/themes/neon.json"),
    include_str!("../../../assets/themes/glass.json"),
    include_str!("../../../assets/themes/chrome.json"),
    include_str!("../../../assets/themes/terminal.json"),
];

fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.trim().chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    out.trim_end_matches('-').to_owned()
}

impl Theme {
    /// Parses a theme. It needs a `dark` or a `light` section holding at least `bg`, `text`
    /// and `accent`; the other colours are derived when missing, so a three-colour theme is
    /// a complete theme.
    pub fn from_json(src: &str) -> Result<Theme, String> {
        let v: Value = serde_json::from_str(src).map_err(|e| format!("not valid JSON: {e}"))?;
        Theme::from_value(&v)
    }

    pub fn from_value(v: &Value) -> Result<Theme, String> {
        let has = |section: &str| v.get(section).is_some_and(Value::is_object);
        let dark = match v.get("appearance").and_then(Value::as_str) {
            Some("light") => false,
            Some("dark") => true,
            Some(other) => return Err(format!("appearance must be \"dark\" or \"light\", not {other:?}")),
            None if has("dark") => true,
            None if has("light") => false,
            None => return Err("a theme needs a \"dark\" or a \"light\" section".to_owned()),
        };
        let t = rune::Theme::from_value(v, dark)?;
        let need = |name: &str| {
            t.authored(name).ok_or_else(|| format!("the {} section needs a {name:?} colour", if dark { "dark" } else { "light" }))
        };
        let (bg, text, accent) = (need("bg")?, need("text")?, need("accent")?);
        let error = t.authored("error").unwrap_or(if dark { rune::oklch(0.68, 0.19, 27.0) } else { rune::oklch(0.55, 0.2, 27.0) });
        let effects = v.get("effects");
        let effect = |name: &str| effects.and_then(|e| e.get(name)).and_then(Value::as_str).unwrap_or("");
        let name = t.name.clone();
        let id = v.get("id").and_then(Value::as_str).map_or_else(|| slug(&name), slug);
        if id.is_empty() {
            return Err("a theme needs a name".to_owned());
        }
        Ok(Theme {
            id,
            name,
            vibe: v.get("vibe").and_then(Value::as_str).unwrap_or("").to_owned(),
            dark,
            bg,
            text,
            accent,
            sub: t.authored("sub").unwrap_or_else(|| bg.mix(text, 0.38)),
            error,
            error_extra: t.authored("error-extra").unwrap_or_else(|| bg.mix(error, 0.55)),
            ignition: if effect("ignition") == "glow" { Ignition::Glow } else { Ignition::Plain },
            error_fx: if effect("error") == "flare" { ErrorFx::Flare } else { ErrorFx::Shake },
            surface: match effect("surface") {
                "grain" => Surface::Grain,
                "gradient" => Surface::Gradient,
                _ => Surface::Flat,
            },
            sound: typhra_core::SoundPack::named(v.get("sound").and_then(Value::as_str).unwrap_or("")),
            custom: false,
        })
    }

    /// The themes that ship with the app. Navy, the default, comes first.
    pub fn builtin() -> Vec<Theme> {
        BUILTIN.iter().map(|src| Theme::from_json(src).expect("the bundled themes are valid")).collect()
    }

    /// The default theme.
    pub fn default_theme() -> Theme {
        Theme::from_json(BUILTIN[0]).expect("the bundled themes are valid")
    }

    /// The user's imported themes from their stored JSON array. Unreadable entries are
    /// skipped, as are ones that would shadow a built-in id.
    pub fn custom_from_json(json: &str, taken: &[Theme]) -> Vec<Theme> {
        let Ok(Value::Array(items)) = serde_json::from_str::<Value>(json) else { return Vec::new() };
        let mut out: Vec<Theme> = Vec::new();
        for item in &items {
            let Ok(mut theme) = Theme::from_value(item) else { continue };
            if taken.iter().chain(out.iter()).any(|t| t.id == theme.id) {
                continue;
            }
            theme.custom = true;
            out.push(theme);
        }
        out
    }

    /// The rune-kit tokens for this theme: every component colour derived from the three seeds.
    pub fn kit(&self) -> Kit {
        let mut kit = Kit::from_palette(PaletteSeed { bg: self.bg, fg: self.text, accent: self.accent });
        kit.c.border_focus = self.accent;
        kit
    }

    /// A slightly raised surface on this theme: panels, pills, keycaps.
    pub fn raised(&self) -> Color {
        // Mixed towards the muted colour, not the text: it keeps the background's hue (navy
        // stays navy) where a mix with cream would turn grey.
        self.bg.mix(self.sub, if self.dark { 0.2 } else { 0.14 })
    }

    /// A hairline that reads on this theme's background.
    pub fn line(&self) -> Color {
        self.text.alpha(if self.dark { 0.10 } else { 0.12 })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bundled_themes_load_with_navy_first_and_paper_light() {
        let themes = Theme::builtin();
        assert_eq!(
            themes.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(),
            ["navy", "slate", "paper", "rune", "neon", "glass", "chrome", "terminal"]
        );
        assert!(themes[0].dark && !themes[2].dark);
        assert_eq!(themes[0].ignition, Ignition::Plain, "the default theme is the quiet one");
        assert_eq!(themes[3].ignition, Ignition::Glow);
        assert_eq!(themes[3].error_fx, ErrorFx::Flare);
    }

    #[test]
    fn every_bundled_theme_keeps_its_text_readable() {
        let contrast = |a: Color, b: Color| {
            let (a, b) = (a.luminance(), b.luminance());
            (a.max(b) + 0.05) / (a.min(b) + 0.05)
        };
        for t in Theme::builtin() {
            assert!(contrast(t.text, t.bg) >= 7.0, "{}: typed text {:.1}", t.id, contrast(t.text, t.bg));
            // Untyped text is quiet but must stay legible: it is what you read next.
            assert!(contrast(t.sub, t.bg) >= 2.5, "{}: untyped text {:.1}", t.id, contrast(t.sub, t.bg));
            assert!(contrast(t.sub, t.bg) < contrast(t.text, t.bg), "{}: typing must brighten", t.id);
            assert!(contrast(t.error, t.bg) >= 3.0, "{}: errors {:.1}", t.id, contrast(t.error, t.bg));
        }
    }

    #[test]
    fn each_bundled_theme_names_a_sound() {
        use typhra_core::SoundPack;
        let sound = |id: &str| Theme::builtin().into_iter().find(|t| t.id == id).unwrap().sound;
        assert_eq!(sound("rune"), SoundPack::Stone);
        assert_eq!(sound("neon"), SoundPack::Synth);
        assert_eq!(sound("paper"), SoundPack::Typewriter);
        assert_eq!(sound("slate"), SoundPack::Thock);
        // A theme that names none, or one this build doesn't know, clicks.
        let plain =
            Theme::from_json(r##"{"name":"x","dark":{"bg":"#000000","text":"#ffffff","accent":"#ff0000"},"sound":"gong"}"##).unwrap();
        assert_eq!(plain.sound, SoundPack::Click);
    }

    #[test]
    fn three_colours_make_a_whole_theme() {
        let t = Theme::from_json(r##"{"name":"My Theme!","light":{"bg":"#ffffff","text":"#111111","accent":"#0066ff"}}"##).unwrap();
        assert_eq!(t.id, "my-theme");
        assert!(!t.dark);
        assert_ne!(t.sub, t.text);
        assert_eq!(t.surface, Surface::Flat);
    }

    #[test]
    fn broken_themes_say_what_is_wrong() {
        assert!(Theme::from_json("nope").unwrap_err().contains("not valid JSON"));
        assert!(Theme::from_json(r#"{"name":"x"}"#).unwrap_err().contains("section"));
        let missing = Theme::from_json(r##"{"name":"x","dark":{"bg":"#000000","text":"#ffffff"}}"##).unwrap_err();
        assert!(missing.contains("accent"), "{missing}");
        assert!(Theme::from_json(r##"{"name":"x","appearance":"sepia","dark":{}}"##).is_err());
    }

    #[test]
    fn imported_themes_cannot_shadow_bundled_ones() {
        let builtin = Theme::builtin();
        let json = r##"[
            {"name":"Slate","dark":{"bg":"#000000","text":"#ffffff","accent":"#ff0000"}},
            {"name":"Mine","dark":{"bg":"#000000","text":"#ffffff","accent":"#ff0000"}},
            {"name":"Mine","dark":{"bg":"#111111","text":"#ffffff","accent":"#ff0000"}},
            "junk"
        ]"##;
        let custom = Theme::custom_from_json(json, &builtin);
        assert_eq!(custom.len(), 1);
        assert_eq!(custom[0].id, "mine");
        assert!(custom[0].custom);
        assert!(Theme::custom_from_json("not an array", &builtin).is_empty());
    }
}
