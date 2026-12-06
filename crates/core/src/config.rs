//! The settings model: one versioned serde document, so it can be stored as a file, in
//! `localStorage`, or synced later without the engine knowing which.

use serde::{Deserialize, Serialize};

use crate::engine::{Mode, QuoteLen, SessionOptions};
use crate::words::GenOptions;

/// Bumped when a field changes meaning. New fields only need a `#[serde(default)]`.
pub const SETTINGS_VERSION: u32 = 3;

/// How things move: the springs behind the caret, screen changes, shakes and reveals. What
/// the app *looks* like (glow, backgrounds, keycaps) belongs to the theme, not to this.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Motion {
    /// Nothing moves: every change lands at once.
    Off,
    /// Quick and firm, no overshoot.
    Snappy,
    /// The calm default.
    #[default]
    Smooth,
    /// Slower, with a little overshoot.
    Bouncy,
}

impl Motion {
    pub const ALL: [Motion; 4] = [Motion::Off, Motion::Snappy, Motion::Smooth, Motion::Bouncy];

    pub fn label(self) -> &'static str {
        match self {
            Motion::Off => "off",
            Motion::Snappy => "snappy",
            Motion::Smooth => "smooth",
            Motion::Bouncy => "bouncy",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CaretStyle {
    #[default]
    Line,
    Block,
    Underline,
}

impl CaretStyle {
    pub const ALL: [CaretStyle; 3] = [CaretStyle::Line, CaretStyle::Block, CaretStyle::Underline];

    pub fn label(self) -> &'static str {
        match self {
            CaretStyle::Line => "line",
            CaretStyle::Block => "block",
            CaretStyle::Underline => "underline",
        }
    }
}

/// Where the countdown sits while you type, and how big it is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Counter {
    /// One very large number in the accent colour, bottom right and cut by the page's edge,
    /// with what it counts written beside it.
    #[default]
    Poster,
    /// A large number bottom right, whole, with what it counts beside it.
    Corner,
    /// A small number in the accent colour just above the passage, in the passage's font.
    /// Files from before it was added say `top`, the small number top left it replaced.
    #[serde(alias = "top")]
    Above,
}

impl Counter {
    pub const ALL: [Counter; 3] = [Counter::Poster, Counter::Corner, Counter::Above];

    pub fn label(self) -> &'static str {
        match self {
            Counter::Poster => "poster",
            Counter::Corner => "corner",
            Counter::Above => "above",
        }
    }
}

/// How the app's icons are drawn. Both sets hold the same icons. Part of a theme's look (its
/// `"effects"`), not a setting of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IconStyle {
    /// Square-ended lines with sharp corners and no curves.
    #[default]
    Cut,
    /// Rounded lines, with circles and curves.
    Round,
}

impl IconStyle {
    pub const ALL: [IconStyle; 2] = [IconStyle::Cut, IconStyle::Round];

    pub fn label(self) -> &'static str {
        match self {
            IconStyle::Cut => "cut",
            IconStyle::Round => "round",
        }
    }

    /// The set a theme file names; anything unknown is cut.
    pub fn named(name: &str) -> IconStyle {
        match name {
            "round" => IconStyle::Round,
            _ => IconStyle::Cut,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum KeyboardLayout {
    #[default]
    Qwerty,
    Azerty,
    Dvorak,
    Colemak,
}

impl KeyboardLayout {
    pub const ALL: [KeyboardLayout; 4] = [KeyboardLayout::Qwerty, KeyboardLayout::Azerty, KeyboardLayout::Dvorak, KeyboardLayout::Colemak];

    pub fn label(self) -> &'static str {
        match self {
            KeyboardLayout::Qwerty => "qwerty",
            KeyboardLayout::Azerty => "azerty",
            KeyboardLayout::Dvorak => "dvorak",
            KeyboardLayout::Colemak => "colemak",
        }
    }

    /// The letter rows of the layout, top to bottom, as the unshifted characters.
    pub fn rows(self) -> [&'static str; 3] {
        match self {
            KeyboardLayout::Qwerty => ["qwertyuiop", "asdfghjkl;", "zxcvbnm,./"],
            KeyboardLayout::Azerty => ["azertyuiop", "qsdfghjklm", "wxcvbn,;:!"],
            KeyboardLayout::Dvorak => ["',.pyfgcrl", "aoeuidhtns", ";qjkxbmwvz"],
            KeyboardLayout::Colemak => ["qwfpgjluy;", "arstdhneio", "zxcvbkm,./"],
        }
    }
}

/// Whether a wrong key blocks progress.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StopOnError {
    #[default]
    Off,
    /// A wrong character is not accepted; the cursor waits for the right one.
    Letter,
    /// Space does not advance until the word is right.
    Word,
}

impl StopOnError {
    pub const ALL: [StopOnError; 3] = [StopOnError::Off, StopOnError::Letter, StopOnError::Word];

    pub fn label(self) -> &'static str {
        match self {
            StopOnError::Off => "off",
            StopOnError::Letter => "letter",
            StopOnError::Word => "word",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SoundPack {
    #[default]
    Off,
    /// Whatever suits the theme in use (its `"sound"`): stone on Rune, synth on Neon, and so on.
    Theme,
    Click,
    Typewriter,
    /// A deep, soft keypress.
    Thock,
    /// A short tap of stone on stone.
    Stone,
    /// A clean electronic blip.
    Synth,
}

impl SoundPack {
    pub const ALL: [SoundPack; 7] =
        [SoundPack::Off, SoundPack::Theme, SoundPack::Click, SoundPack::Typewriter, SoundPack::Thock, SoundPack::Stone, SoundPack::Synth];

    pub fn label(self) -> &'static str {
        match self {
            SoundPack::Off => "off",
            SoundPack::Theme => "theme",
            SoundPack::Click => "click",
            SoundPack::Typewriter => "typewriter",
            SoundPack::Thock => "thock",
            SoundPack::Stone => "stone",
            SoundPack::Synth => "synth",
        }
    }

    /// The pack a name in a theme file selects; anything unknown is a plain click.
    pub fn named(name: &str) -> SoundPack {
        match name {
            "typewriter" => SoundPack::Typewriter,
            "thock" => SoundPack::Thock,
            "stone" => SoundPack::Stone,
            "synth" => SoundPack::Synth,
            _ => SoundPack::Click,
        }
    }
}

/// Opt-in toys that change how the words are shown (never how they are scored).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Funbox {
    #[default]
    Off,
    /// The text is turned upside down.
    #[serde(rename = "upside-down", alias = "mirror")]
    UpsideDown,
    /// Words vanish once typed, and upcoming words stay hidden until you reach their line.
    Hidden,
}

impl Funbox {
    pub const ALL: [Funbox; 3] = [Funbox::Off, Funbox::UpsideDown, Funbox::Hidden];

    pub fn label(self) -> &'static str {
        match self {
            Funbox::Off => "off",
            Funbox::UpsideDown => "upside down",
            Funbox::Hidden => "hidden",
        }
    }
}

pub const FONT_SIZE_RANGE: (f32, f32) = (16.0, 48.0);
/// The shortest and longest time test, in seconds.
pub const TIME_RANGE: (u32, u32) = (1, 3600);
/// The fewest and most words in a words test.
pub const WORDS_RANGE: (u32, u32) = (1, 5000);
pub const DEFAULT_FONT: &str = "Sometype Mono";
/// What `font_family` said when the font followed whichever theme was in use. The font is now
/// set by choosing a theme, and the app turns this into the active theme's font by name.
pub const LEGACY_THEME_FONT: &str = "theme";
pub const DEFAULT_THEME: &str = "navy";
pub const DEFAULT_WORD_LIST: &str = "english_200";

/// Everything the user can change. Unknown fields are ignored and missing ones take their
/// default, so an older or newer build can always read the file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub version: u32,
    pub mode: Mode,
    /// The last value picked for each mode family, restored when switching back to it.
    pub time: u32,
    pub words: u32,
    pub quote_len: QuoteLen,
    /// Which word list feeds time and words tests (`english_200`, `english_1k`, …).
    pub word_list: String,
    pub punctuation: bool,
    /// Capital letters in generated words. Files from before it was its own choice take
    /// punctuation's value, which brought capitals with it then.
    pub capitals: bool,
    pub numbers: bool,
    pub custom_text: String,
    pub theme: String,
    /// A family name. Choosing a theme sets it to the font the theme names.
    pub font_family: String,
    /// Size of the test text in points.
    pub font_size: f32,
    pub motion: Motion,
    pub caret: CaretStyle,
    /// Where the countdown sits while you type.
    pub counter: Counter,
    pub show_keyboard: bool,
    pub keyboard_layout: KeyboardLayout,
    pub show_live_wpm: bool,
    /// The thin line along the top edge that fills as a test runs.
    pub show_progress_bar: bool,
    pub allow_skip: bool,
    /// Mistakes are not coloured while typing.
    pub blind: bool,
    pub stop_on_error: StopOnError,
    /// Confidence mode: backspace is disabled.
    pub confidence: bool,
    pub sound: SoundPack,
    pub funbox: Funbox,
    /// Draw words biased toward the keys the heatmap says are weakest.
    pub weak_keys: bool,
    /// Show a second, translucent caret moving at your personal-best pace for this test.
    pub pace_ghost: bool,
    /// The icon set an older file chose, from before icons were part of the theme. Read so
    /// the app can turn the choice into a theme of the user's own; never written back.
    #[serde(rename = "icons", skip_serializing)]
    pub legacy_icons: Option<IconStyle>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            version: SETTINGS_VERSION,
            mode: Mode::Time(30),
            time: 30,
            words: 25,
            quote_len: QuoteLen::Medium,
            word_list: DEFAULT_WORD_LIST.to_owned(),
            punctuation: false,
            capitals: false,
            numbers: false,
            custom_text: String::new(),
            theme: DEFAULT_THEME.to_owned(),
            font_family: DEFAULT_FONT.to_owned(),
            font_size: 28.0,
            motion: Motion::Smooth,
            caret: CaretStyle::Line,
            counter: Counter::Poster,
            show_keyboard: false,
            keyboard_layout: KeyboardLayout::Qwerty,
            show_live_wpm: true,
            show_progress_bar: false,
            allow_skip: false,
            blind: false,
            stop_on_error: StopOnError::Off,
            confidence: false,
            sound: SoundPack::Off,
            funbox: Funbox::Off,
            weak_keys: false,
            pace_ghost: false,
            legacy_icons: None,
        }
    }
}

impl Settings {
    /// Parses a stored document. Anything unreadable gives the defaults, and out-of-range
    /// values are brought back into range, so a hand-edited file can't break the app.
    pub fn from_json(json: &str) -> Settings {
        let Ok(value) = serde_json::from_str::<serde_json::Value>(json) else { return Settings::default() };
        let mut settings = serde_json::from_value::<Settings>(value.clone()).unwrap_or_default();
        // Before motion had its own setting, `"effects": "off"` was how to stop everything moving.
        if value.get("motion").is_none() && value.get("effects").and_then(serde_json::Value::as_str) == Some("off") {
            settings.motion = Motion::Off;
        }
        let version = value.get("version").and_then(serde_json::Value::as_u64);
        // Version 2 turned live speed on by default; files from before kept it off.
        if version.is_some_and(|v| v < 2) {
            settings.show_live_wpm = true;
        }
        // Version 3: before themes named a font, the default was Sometype Mono by name. A file
        // that still says so, or an older version's file that names no font at all, never chose
        // one, so it takes the theme's font (the app resolves this).
        let old_font = value.get("font_family").and_then(serde_json::Value::as_str);
        let never_chosen = match old_font {
            Some(font) => font == DEFAULT_FONT,
            None => version.is_some(),
        };
        if version.unwrap_or(0) < 3 && never_chosen {
            settings.font_family = LEGACY_THEME_FONT.to_owned();
        }
        if value.get("capitals").is_none() {
            settings.capitals = settings.punctuation;
        }
        settings.sanitized()
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("settings are plain data")
    }

    pub fn sanitized(mut self) -> Settings {
        self.version = SETTINGS_VERSION;
        self.font_size = if self.font_size.is_finite() {
            self.font_size.clamp(FONT_SIZE_RANGE.0, FONT_SIZE_RANGE.1)
        } else {
            Settings::default().font_size
        };
        self.time = self.time.clamp(TIME_RANGE.0, TIME_RANGE.1);
        self.words = self.words.clamp(WORDS_RANGE.0, WORDS_RANGE.1);
        self.mode = match self.mode {
            Mode::Time(s) => Mode::Time(s.clamp(TIME_RANGE.0, TIME_RANGE.1)),
            Mode::Words(n) => Mode::Words(n.clamp(WORDS_RANGE.0, WORDS_RANGE.1)),
            other => other,
        };
        if self.font_family.trim().is_empty() {
            self.font_family = DEFAULT_FONT.to_owned();
        }
        if self.theme.trim().is_empty() {
            self.theme = DEFAULT_THEME.to_owned();
        }
        if self.word_list.trim().is_empty() {
            self.word_list = DEFAULT_WORD_LIST.to_owned();
        }
        self
    }

    /// Switches mode, remembering the parameter picked for its family.
    pub fn set_mode(&mut self, mode: Mode) {
        match mode {
            Mode::Time(s) => self.time = s,
            Mode::Words(n) => self.words = n,
            Mode::Quote(len) => self.quote_len = len,
            Mode::Zen | Mode::Custom => {}
        }
        self.mode = mode;
    }

    /// The mode a family name selects, with the parameter last used for it.
    pub fn mode_for_family(&self, family: &str) -> Mode {
        match family {
            "words" => Mode::Words(self.words),
            "quote" => Mode::Quote(self.quote_len),
            "zen" => Mode::Zen,
            "custom" => Mode::Custom,
            _ => Mode::Time(self.time),
        }
    }

    /// What the generator adds to the words of time and words tests.
    pub fn decorations(&self) -> GenOptions {
        GenOptions { punctuation: self.punctuation, capitals: self.capitals, numbers: self.numbers }
    }

    /// The engine rules these settings ask for.
    pub fn session_options(&self) -> SessionOptions {
        SessionOptions { allow_skip: self.allow_skip, stop_on_error: self.stop_on_error, no_backspace: self.confidence }
    }
}

/// Reads a custom time limit as people write one: seconds (`45`), minutes and seconds with
/// units (`2m`, `1m 30s`, `1h`) or with a colon (`1:30`). `None` for anything else, or a length
/// outside [`TIME_RANGE`].
pub fn parse_seconds(text: &str) -> Option<u32> {
    let text: String = text.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_lowercase();
    let seconds = if let Some((minutes, seconds)) = text.split_once(':') {
        let seconds: u64 = seconds.parse().ok().filter(|s| *s < 60)?;
        minutes.parse::<u64>().ok()?.checked_mul(60)?.checked_add(seconds)?
    } else if text.chars().all(|c| c.is_ascii_digit()) {
        text.parse().ok()?
    } else {
        // Each number is followed by its unit, larger units first.
        let mut total: u64 = 0;
        let mut number = String::new();
        let mut last_unit = u64::MAX;
        for c in text.chars() {
            if c.is_ascii_digit() {
                number.push(c);
                continue;
            }
            let unit = match c {
                'h' => 3600,
                'm' => 60,
                's' => 1,
                _ => return None,
            };
            if number.is_empty() || unit >= last_unit {
                return None;
            }
            total = total.checked_add(number.parse::<u64>().ok()?.checked_mul(unit)?)?;
            number.clear();
            last_unit = unit;
        }
        if !number.is_empty() {
            return None;
        }
        total
    };
    u32::try_from(seconds).ok().filter(|s| (TIME_RANGE.0..=TIME_RANGE.1).contains(s))
}

/// Reads a custom word count: a whole number within [`WORDS_RANGE`].
pub fn parse_word_count(text: &str) -> Option<u32> {
    text.trim().parse().ok().filter(|n| (WORDS_RANGE.0..=WORDS_RANGE.1).contains(n))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_follow_the_plan() {
        let s = Settings::default();
        assert_eq!(s.mode, Mode::Time(30));
        assert_eq!(s.motion, Motion::Smooth);
        assert_eq!(s.theme, "navy");
        assert!(!s.show_keyboard, "the on-screen keyboard is off by default");
        assert_eq!(s.sound, SoundPack::Off);
    }

    #[test]
    fn a_round_trip_keeps_everything() {
        let mut s = Settings::default();
        s.set_mode(Mode::Words(50));
        s.motion = Motion::Bouncy;
        s.font_family = "Menlo".into();
        s.keyboard_layout = KeyboardLayout::Colemak;
        assert_eq!(Settings::from_json(&s.to_json()), s);
    }

    #[test]
    fn missing_and_unknown_fields_are_tolerated() {
        let s = Settings::from_json(r#"{"theme":"paper","some_future_field":[1,2,3]}"#);
        assert_eq!(s.theme, "paper");
        assert_eq!(s.mode, Mode::Time(30));
        assert_eq!(s.counter, Counter::Poster, "a file from before the counter setting takes the default");
        assert_eq!(Settings::from_json(r#"{"counter":"above"}"#).counter, Counter::Above);
        assert_eq!(Settings::from_json(r#"{"counter":"top"}"#).counter, Counter::Above, "the old top counter becomes above");
    }

    #[test]
    fn effects_off_from_an_older_build_becomes_motion_off() {
        assert_eq!(Settings::from_json(r#"{"effects":"off"}"#).motion, Motion::Off);
        // The louder levels are now the theme's business: motion stays at its default.
        assert_eq!(Settings::from_json(r#"{"effects":"unhinged"}"#).motion, Motion::Smooth);
        assert_eq!(Settings::from_json(r#"{"effects":"off","motion":"snappy"}"#).motion, Motion::Snappy);
    }

    #[test]
    fn live_speed_comes_on_for_files_from_before_it_was_the_default() {
        assert!(Settings::default().show_live_wpm);
        assert!(Settings::from_json(r#"{"version":1,"show_live_wpm":false}"#).show_live_wpm);
        assert!(!Settings::from_json(r#"{"version":2,"show_live_wpm":false}"#).show_live_wpm, "turning it off sticks");
    }

    #[test]
    fn punctuation_from_before_capitals_were_separate_keeps_them() {
        let read = |json: &str| {
            let s = Settings::from_json(json);
            (s.punctuation, s.capitals)
        };
        assert_eq!(read(r#"{"punctuation":true}"#), (true, true));
        assert_eq!(read(r#"{"punctuation":false}"#), (false, false));
        assert_eq!(read(r#"{"punctuation":true,"capitals":false}"#), (true, false), "a choice made since stays");
        let s = Settings { capitals: true, ..Settings::default() };
        assert_eq!(Settings::from_json(&s.to_json()), s);
    }

    #[test]
    fn custom_times_read_as_people_write_them() {
        for (text, secs) in
            [("45", 45), (" 90 ", 90), ("2m", 120), ("1m30s", 90), ("1m 30s", 90), ("1:30", 90), ("0:05", 5), ("1h", 3600), ("40S", 40)]
        {
            assert_eq!(parse_seconds(text), Some(secs), "{text:?}");
        }
        for text in ["", "0", "3601", "2h", "abc", "1:75", "30s1m", "m", "1m30", "1.5", "-5", "99999999999999999999"] {
            assert_eq!(parse_seconds(text), None, "{text:?}");
        }
    }

    #[test]
    fn custom_word_counts_are_whole_numbers_in_range() {
        assert_eq!(parse_word_count(" 75 "), Some(75));
        for text in ["", "0", "5001", "ten", "2.5"] {
            assert_eq!(parse_word_count(text), None, "{text:?}");
        }
    }

    #[test]
    fn garbage_gives_the_defaults() {
        assert_eq!(Settings::from_json("not json"), Settings::default());
        assert_eq!(Settings::from_json(r#"{"font_size":"huge"}"#), Settings::default());
    }

    #[test]
    fn out_of_range_values_are_clamped() {
        let s = Settings::from_json(r#"{"font_size":900,"mode":{"kind":"time","value":0},"font_family":"  "}"#);
        assert_eq!(s.font_size, FONT_SIZE_RANGE.1);
        assert_eq!(s.mode, Mode::Time(1));
        assert_eq!(s.font_family, DEFAULT_FONT);
    }

    #[test]
    fn an_older_icon_choice_is_read_but_never_written() {
        let s = Settings::from_json(r#"{"version":1,"icons":"round"}"#);
        assert_eq!(s.legacy_icons, Some(IconStyle::Round));
        assert!(!s.to_json().contains("icons"));
        assert_eq!(Settings::default().legacy_icons, None);
    }

    #[test]
    fn the_old_default_font_takes_the_themes_but_a_chosen_one_stays() {
        assert_eq!(Settings::default().font_family, DEFAULT_FONT);
        let old = |font: &str| Settings::from_json(&format!(r#"{{"version":2,"font_family":"{font}"}}"#)).font_family;
        assert_eq!(old(DEFAULT_FONT), LEGACY_THEME_FONT);
        assert_eq!(old("Inter"), "Inter");
        assert_eq!(Settings::from_json(r#"{"version":1}"#).font_family, LEGACY_THEME_FONT, "no font named: none chosen");
        // Picked by name after themes named fonts: kept.
        let s = Settings { font_family: DEFAULT_FONT.into(), ..Settings::default() };
        assert_eq!(Settings::from_json(&s.to_json()).font_family, DEFAULT_FONT);
    }

    #[test]
    fn switching_family_restores_its_last_parameter() {
        let mut s = Settings::default();
        s.set_mode(Mode::Time(120));
        s.set_mode(Mode::Words(10));
        assert_eq!(s.mode_for_family("time"), Mode::Time(120));
        assert_eq!(s.mode_for_family("words"), Mode::Words(10));
        assert_eq!(s.mode_for_family("zen"), Mode::Zen);
    }

    #[test]
    fn every_layout_has_three_rows_of_ten() {
        for layout in KeyboardLayout::ALL {
            for row in layout.rows() {
                assert_eq!(row.chars().count(), 10, "{layout:?} {row}");
            }
        }
    }
}
