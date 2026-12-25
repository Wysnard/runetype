//! Themes as data. A theme is a small JSON file in Rune's theme format (`rune::Theme`): a
//! palette section for one appearance, plus a handful of *look* settings (CONCEPT.md §4): the
//! background, what typed letters and mistakes look like, the caret's glow, the keycaps and
//! how big a personal best is celebrated. Every one is a plain named choice the settings
//! screen shows and lets you change, so a theme can be read and audited, not just picked.
//! The same format loads the built-in themes and the ones a user imports or edits.

use rune::Color;
use rune_kit::{Kit, PaletteSeed};
use serde_json::{Value, json};
use typhra_core::IconStyle;

/// A theme setting with a fixed set of named choices, stored in a theme's `"effects"` object.
macro_rules! choice {
    ($(#[$doc:meta])* $name:ident, $key:literal, { $($(#[$vdoc:meta])* $variant:ident = $label:literal $(| $alias:literal)*),+ $(,)? }) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
        pub enum $name {
            #[default]
            $($(#[$vdoc])* $variant),+
        }

        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$variant),+];
            /// The key in a theme's `"effects"` object.
            pub const KEY: &'static str = $key;

            pub fn label(self) -> &'static str {
                match self {
                    $($name::$variant => $label),+
                }
            }

            /// The choice a theme file names; anything unknown is the first (the plain one).
            pub fn named(name: &str) -> $name {
                match name {
                    $($label $(| $alias)* => $name::$variant,)+
                    _ => $name::default(),
                }
            }
        }
    };
}

choice!(
    /// What is behind the text. It never moves while you type.
    Surface, "surface", {
        Flat = "flat",
        /// Fine film grain, like stone or paper.
        Grain = "grain",
        /// A soft mesh gradient from the theme's colours.
        Gradient = "gradient",
    }
);

choice!(
    /// What a correctly typed letter does beyond brightening.
    Ignition, "ignition", {
        Plain = "plain",
        /// A soft light behind the typed part of the line, never past the caret.
        Glow = "glow",
    }
);

choice!(
    /// What a mistake looks like beyond red ink and an underline.
    ErrorFx, "error", {
        Underline = "underline" | "shake",
        /// A faint ember under the wrong letter until it is fixed.
        Ember = "ember" | "flare",
    }
);

choice!(
    /// Whether the caret glows. The glow is small and the same at every speed.
    CaretGlow, "caret", {
        Plain = "plain",
        Glow = "glow",
    }
);

choice!(
    /// The on-screen keyboard's keycaps.
    Keycaps, "keycaps", {
        Flat = "flat",
        /// Moulded plastic, glossy at rest and matte while pressed.
        Plastic = "plastic",
    }
);

choice!(
    /// How a new personal best is marked on the results screen.
    Celebration, "celebration", {
        /// An accent line under the number.
        Small = "small",
        /// Sparks that fly out from the number.
        Big = "big",
    }
);

/// The key of the icon set in a theme's `"effects"`. The set itself is `typhra_core::IconStyle`,
/// since the icon drawings are keyed by it.
const ICONS_KEY: &str = "icons";

/// One of a theme's colours the user can change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorSlot {
    Bg,
    Text,
    Sub,
    Accent,
    Error,
}

impl ColorSlot {
    pub const ALL: [ColorSlot; 5] = [ColorSlot::Bg, ColorSlot::Text, ColorSlot::Sub, ColorSlot::Accent, ColorSlot::Error];

    pub fn label(self) -> &'static str {
        match self {
            ColorSlot::Bg => "background",
            ColorSlot::Text => "text",
            ColorSlot::Sub => "untyped",
            ColorSlot::Accent => "accent",
            ColorSlot::Error => "error",
        }
    }

    pub fn get(self, t: &Theme) -> Color {
        match self {
            ColorSlot::Bg => t.bg,
            ColorSlot::Text => t.text,
            ColorSlot::Sub => t.sub,
            ColorSlot::Accent => t.accent,
            ColorSlot::Error => t.error,
        }
    }
}

/// One change to a theme's look, from the settings screen or the command palette.
#[derive(Clone, Debug, PartialEq)]
pub enum Tweak {
    Color(ColorSlot, Color),
    Surface(Surface),
    Ignition(Ignition),
    Mistakes(ErrorFx),
    Caret(CaretGlow),
    Keycaps(Keycaps),
    Celebration(Celebration),
    Icons(IconStyle),
    /// The typeface, by family name: a theme carries its font, so choosing another is an edit.
    Font(String),
}

impl Tweak {
    pub fn apply(self, t: &mut Theme) {
        match self {
            Tweak::Color(slot, c) => match slot {
                ColorSlot::Bg => t.bg = c,
                ColorSlot::Text => t.text = c,
                ColorSlot::Sub => t.sub = c,
                ColorSlot::Accent => t.accent = c,
                ColorSlot::Error => {
                    t.error = c;
                    // The dimmer red for extra letters follows, as it does in a theme that
                    // doesn't name one.
                    t.error_extra = t.bg.mix(c, 0.55);
                }
            },
            Tweak::Surface(v) => t.surface = v,
            Tweak::Ignition(v) => t.ignition = v,
            Tweak::Mistakes(v) => t.error_fx = v,
            Tweak::Caret(v) => t.caret = v,
            Tweak::Keycaps(v) => t.keycaps = v,
            Tweak::Celebration(v) => t.celebration = v,
            Tweak::Icons(v) => t.icons = v,
            Tweak::Font(family) => t.font = family,
        }
    }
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
    pub caret: CaretGlow,
    pub keycaps: Keycaps,
    pub celebration: Celebration,
    /// The key sound that suits it, used when the sound setting is "theme".
    pub sound: typhra_core::SoundPack,
    /// The typeface that suits it, which choosing the theme sets as the font; choosing another
    /// font edits the theme (a copy, for a built-in one). Built-in themes
    /// name one of the fonts fetched online, so they look the same everywhere, the web too;
    /// a custom theme may name any online or installed family.
    pub font: String,
    /// How the app's icons are drawn.
    pub icons: IconStyle,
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
        // Rune reads themes with its own JSON type, so the document crosses over as text.
        let document = rune::rune_json::parse_owned(&v.to_string()).map_err(|e| format!("not valid JSON: {e}"))?;
        let t = rune::Theme::from_value(&document, dark)?;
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
            ignition: Ignition::named(effect(Ignition::KEY)),
            error_fx: ErrorFx::named(effect(ErrorFx::KEY)),
            surface: Surface::named(effect(Surface::KEY)),
            caret: CaretGlow::named(effect(CaretGlow::KEY)),
            keycaps: Keycaps::named(effect(Keycaps::KEY)),
            celebration: Celebration::named(effect(Celebration::KEY)),
            sound: typhra_core::SoundPack::named(v.get("sound").and_then(Value::as_str).unwrap_or("")),
            font: v
                .get("font")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|f| !f.is_empty() && !f.eq_ignore_ascii_case(typhra_core::config::LEGACY_THEME_FONT))
                .unwrap_or(crate::fonts::DEFAULT_FAMILY)
                .to_owned(),
            icons: IconStyle::named(effect(ICONS_KEY)),
            custom: false,
        })
    }

    /// The theme as a JSON document in the format [`Theme::from_value`] reads, every colour
    /// and look setting written out.
    pub fn to_value(&self) -> Value {
        let palette = json!({
            "bg": self.bg.hex(),
            "text": self.text.hex(),
            "sub": self.sub.hex(),
            "accent": self.accent.hex(),
            "error": self.error.hex(),
            "error-extra": self.error_extra.hex(),
        });
        let mut v = json!({
            "name": self.name,
            "id": self.id,
            "appearance": if self.dark { "dark" } else { "light" },
            "vibe": self.vibe,
            "effects": {
                "surface": self.surface.label(),
                "ignition": self.ignition.label(),
                "error": self.error_fx.label(),
                "caret": self.caret.label(),
                "keycaps": self.keycaps.label(),
                "celebration": self.celebration.label(),
                (ICONS_KEY): self.icons.label(),
            },
            "sound": self.sound.label(),
            "font": self.font,
        });
        v[if self.dark { "dark" } else { "light" }] = palette;
        v
    }

    /// An edited copy of this theme, with a name and id not in `taken`: "Rune (edited)",
    /// then "Rune (edited 2)" and so on.
    pub fn copy_for_editing(&self, taken: &[Theme]) -> Theme {
        let mut copy = self.clone();
        for n in 1.. {
            let name = if n == 1 { format!("{} (edited)", self.name) } else { format!("{} (edited {n})", self.name) };
            let id = slug(&name);
            if !taken.iter().any(|t| t.id == id) {
                copy.name = name;
                copy.id = id;
                break;
            }
        }
        copy.custom = true;
        copy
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

    /// The WCAG contrast ratio between two colours, from 1 to 21.
    pub fn contrast(a: Color, b: Color) -> f32 {
        let (a, b) = (a.luminance(), b.luminance());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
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
        assert_eq!(themes[3].error_fx, ErrorFx::Ember);
    }

    #[test]
    fn every_bundled_theme_keeps_its_text_readable() {
        let contrast = Theme::contrast;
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
    fn each_bundled_theme_names_an_online_font() {
        use crate::fonts;
        for src in BUILTIN {
            let v: Value = serde_json::from_str(src).unwrap();
            let font = v["font"].as_str().unwrap_or_else(|| panic!("{} names no font", v["id"]));
            assert!(
                fonts::is_online(font) || fonts::is_builtin(font),
                "{}: {font} is neither fetched online nor built in, so the web would not have it",
                v["id"]
            );
        }
        let font = |id: &str| Theme::builtin().into_iter().find(|t| t.id == id).unwrap().font;
        assert_eq!(font("navy"), fonts::DEFAULT_FAMILY, "the default theme keeps the app's own face");
        assert_eq!(font("terminal"), "VT323");
        // A theme that names none gets the app's own face.
        let plain = Theme::from_json(r##"{"name":"x","dark":{"bg":"#000000","text":"#ffffff","accent":"#ff0000"}}"##).unwrap();
        assert_eq!(plain.font, fonts::DEFAULT_FAMILY);
    }

    #[test]
    fn each_bundled_theme_names_its_icons() {
        for src in BUILTIN {
            let v: Value = serde_json::from_str(src).unwrap();
            let named = v["effects"][ICONS_KEY].as_str().unwrap_or_default();
            assert_eq!(IconStyle::named(named).label(), named, "{}: unknown icons {named:?}", v["id"]);
        }
        let icons = |id: &str| Theme::builtin().into_iter().find(|t| t.id == id).unwrap().icons;
        assert_eq!(icons("navy"), IconStyle::Cut, "the default theme keeps the app's own icons");
        assert_eq!(icons("glass"), IconStyle::Round);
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
    fn a_theme_round_trips_through_its_json() {
        for t in Theme::builtin() {
            let back = Theme::from_value(&t.to_value()).unwrap();
            assert_eq!(back.id, t.id);
            assert_eq!(
                (
                    back.surface,
                    back.ignition,
                    back.error_fx,
                    back.caret,
                    back.keycaps,
                    back.celebration,
                    back.sound,
                    back.dark,
                    &back.font,
                    back.icons
                ),
                (t.surface, t.ignition, t.error_fx, t.caret, t.keycaps, t.celebration, t.sound, t.dark, &t.font, t.icons),
                "{}",
                t.id
            );
            for slot in ColorSlot::ALL {
                assert_eq!(slot.get(&back).hex(), slot.get(&t).hex(), "{}: {slot:?}", t.id);
            }
        }
    }

    #[test]
    fn every_bundled_theme_names_every_look_setting() {
        // Built-in themes are presets: each says what it does, so nothing rests on a default.
        for src in BUILTIN {
            let v: Value = serde_json::from_str(src).unwrap();
            for key in [Surface::KEY, Ignition::KEY, ErrorFx::KEY, CaretGlow::KEY, Keycaps::KEY, Celebration::KEY, ICONS_KEY] {
                let named = v["effects"][key].as_str();
                assert!(named.is_some(), "{} does not name its {key:?}", v["id"]);
            }
        }
    }

    #[test]
    fn older_effect_names_still_load() {
        let t =
            Theme::from_json(r##"{"name":"x","dark":{"bg":"#000000","text":"#ffffff","accent":"#ff0000"},"effects":{"error":"flare"}}"##)
                .unwrap();
        assert_eq!(t.error_fx, ErrorFx::Ember);
        assert_eq!(t.caret, CaretGlow::Plain);
    }

    #[test]
    fn an_edited_copy_gets_a_name_of_its_own() {
        let mut themes = Theme::builtin();
        let rune = themes.iter().find(|t| t.id == "rune").unwrap().clone();
        let first = rune.copy_for_editing(&themes);
        assert_eq!((first.name.as_str(), first.id.as_str(), first.custom), ("Rune (edited)", "rune-edited", true));
        themes.push(first);
        let second = rune.copy_for_editing(&themes);
        assert_eq!(second.id, "rune-edited-2");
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
