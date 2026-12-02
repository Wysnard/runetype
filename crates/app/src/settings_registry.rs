//! The settings that are a plain on/off switch or a pick from an enum, described once so the
//! command palette and the settings page are both built from the same description.
//!
//! Each [`SettingDef`] carries a setting's settings-page key, title, help and search words, its
//! command-palette label, and how to read and write it in [`Settings`]. The palette turns an
//! entry into one command (a toggle) or one command per option (a choice), and running one goes
//! through [`SettingDef::toggle`] or [`SettingDef::choose`]. The settings page turns it into a row
//! of chips.
//!
//! # Adding a setting
//!
//! 1. Add the field and its default to `Settings` in `crates/core/src/config.rs` (for a choice,
//!    an enum with `ALL` and `label()` like the others there).
//! 2. Add a `static` here, built with [`toggle!`] or [`choice!`], and list it in [`ALL`] (the
//!    tests only know about entries listed there).
//! 3. Place it: `.def(x, &reg::X)` where it belongs on the settings page (`view/settings.rs`),
//!    and `c.setting(&reg::X)` where it belongs in the palette's `commands()` (`palette.rs`).
//!    The two lists keep their own order, which is why neither is generated in table order. A
//!    setting with `on_settings_page: false` goes in the palette only.
//!
//! A test fails if an entry in [`ALL`] is missing from the palette or the settings page, or if
//! the palette offers one that [`ALL`] does not list, so a forgotten placement cannot slip
//! through. Settings whose control is bespoke (the theme
//! swatches, colours, fonts, font size, word lists and the theme's look) stay outside this table
//! and are built by hand in both places.

use typhra_core::{CaretStyle, Counter, Funbox, KeyboardLayout, Motion, Settings, SoundPack, StopOnError};

/// One on/off or one-of-several setting.
pub struct SettingDef {
    /// The settings-page row is keyed `set-{key}`.
    pub key: &'static str,
    /// The prefix of each chip's key on the settings page (`{control}-on`, `{control}-smooth`).
    /// Some differ from `key` for older reasons; the keys are what tests and links find.
    pub control: &'static str,
    pub title: &'static str,
    pub help: &'static str,
    /// Extra words the settings search finds the row by. A choice's option labels are added
    /// after these, so they need not be repeated.
    pub search: &'static str,
    /// The command's label (a toggle) or the part before `: option` (a choice).
    pub palette_label: &'static str,
    /// False for a setting that lives elsewhere (punctuation, capitals and numbers are on the mode bar
    /// over the test), so it is only in the palette.
    pub on_settings_page: bool,
    pub kind: Kind,
}

/// How a setting is read and written. Plain functions, so the table can be `static`.
pub enum Kind {
    Toggle {
        get: fn(&Settings) -> bool,
        set: fn(&mut Settings, bool),
    },
    /// Options by index into the enum's `ALL`, so one shape serves every enum.
    Choice {
        len: usize,
        label: fn(usize) -> &'static str,
        /// The current option, or `None` if the value is somehow none of them.
        get: fn(&Settings) -> Option<usize>,
        set: fn(&mut Settings, usize),
    },
}

impl SettingDef {
    /// The labels of a choice's options, in order; nothing for a toggle.
    pub fn options(&self) -> Vec<&'static str> {
        match self.kind {
            Kind::Toggle { .. } => Vec::new(),
            Kind::Choice { len, label, .. } => (0..len).map(label).collect(),
        }
    }

    /// Flips a toggle; does nothing to a choice.
    pub fn toggle(&self, x: &mut Settings) {
        if let Kind::Toggle { get, set } = self.kind {
            set(x, !get(x));
        }
    }

    /// Picks a choice's option by index; does nothing to a toggle.
    pub fn choose(&self, x: &mut Settings, index: usize) {
        if let Kind::Choice { len, set, .. } = self.kind
            && index < len
        {
            set(x, index);
        }
    }
}

// Entries are compared and printed by key: the functions inside them say nothing useful, and
// comparing function pointers is unreliable.
impl PartialEq for SettingDef {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
    }
}

impl std::fmt::Debug for SettingDef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "SettingDef({})", self.key)
    }
}

/// A [`Kind::Toggle`] for a `bool` field of [`Settings`].
macro_rules! toggle {
    ($field:ident) => {
        Kind::Toggle { get: |x| x.$field, set: |x, on| x.$field = on }
    };
}

/// A [`Kind::Choice`] for a field of [`Settings`] whose enum has `ALL` and `label()`.
macro_rules! choice {
    ($ty:ident, $field:ident) => {
        Kind::Choice {
            len: $ty::ALL.len(),
            label: |i| $ty::ALL[i].label(),
            get: |x| $ty::ALL.iter().position(|v| *v == x.$field),
            set: |x, i| x.$field = $ty::ALL[i],
        }
    };
}

/// The search words every switch is found by.
const ON_OFF: &str = "on off toggle";

// Punctuation, capitals and numbers are chips on the mode bar (`view/typing.rs`), so their title, help and
// search words are not shown anywhere yet; they are filled in so a settings row is one flag away.
pub static PUNCTUATION: SettingDef = SettingDef {
    key: "punctuation",
    control: "punctuation",
    title: "Punctuation",
    help: "Commas, full stops and other marks in time and words tests.",
    search: ON_OFF,
    palette_label: "punctuation",
    on_settings_page: false,
    kind: toggle!(punctuation),
};

pub static CAPITALS: SettingDef = SettingDef {
    key: "capitals",
    control: "capitals",
    title: "Capitals",
    help: "Capital letters in time and words tests: at the start of each sentence with punctuation, on about one word in four without.",
    search: "uppercase shift case",
    palette_label: "capitals",
    on_settings_page: false,
    kind: toggle!(capitals),
};

pub static NUMBERS: SettingDef = SettingDef {
    key: "numbers",
    control: "numbers",
    title: "Numbers",
    help: "Numbers among the words in time and words tests.",
    search: ON_OFF,
    palette_label: "numbers",
    on_settings_page: false,
    kind: toggle!(numbers),
};

pub static STOP_ON_ERROR: SettingDef = SettingDef {
    key: "stop-on-error",
    control: "stop",
    title: "Stop on error",
    help: "Letter: a wrong key is not accepted. Word: space waits until the word is right.",
    search: "",
    palette_label: "stop on error",
    on_settings_page: true,
    kind: choice!(StopOnError, stop_on_error),
};

pub static CONFIDENCE: SettingDef = SettingDef {
    key: "confidence",
    control: "confidence",
    title: "Confidence mode",
    help: "Backspace is disabled: commit to every key.",
    search: ON_OFF,
    palette_label: "confidence mode",
    on_settings_page: true,
    kind: toggle!(confidence),
};

pub static BLIND: SettingDef = SettingDef {
    key: "blind",
    control: "blind",
    title: "Blind mode",
    help: "Mistakes are not highlighted while you type.",
    search: ON_OFF,
    palette_label: "blind mode",
    on_settings_page: true,
    kind: toggle!(blind),
};

pub static ALLOW_SKIP: SettingDef = SettingDef {
    key: "allow-skip",
    control: "skip",
    title: "Allow skipping words",
    help: "Space on a word with nothing typed moves past it.",
    search: ON_OFF,
    palette_label: "allow skipping words",
    on_settings_page: true,
    kind: toggle!(allow_skip),
};

pub static WEAK_KEYS: SettingDef = SettingDef {
    key: "weak-keys",
    control: "weak",
    title: "Weak keys practice",
    help: "Favour words with the keys you miss most or type slowest, from your history.",
    search: ON_OFF,
    palette_label: "weak keys practice",
    on_settings_page: true,
    kind: toggle!(weak_keys),
};

pub static MOTION: SettingDef = SettingDef {
    key: "motion",
    control: "motion",
    title: "Motion",
    help: "How things move: the caret, screen changes, shakes and reveals. Off moves nothing.",
    search: "animation reduce",
    palette_label: "motion",
    on_settings_page: true,
    kind: choice!(Motion, motion),
};

pub static CARET: SettingDef = SettingDef {
    key: "caret",
    control: "caret",
    title: "Caret shape",
    help: "A line, a block or an underline.",
    search: "cursor",
    palette_label: "caret",
    on_settings_page: true,
    kind: choice!(CaretStyle, caret),
};

pub static COUNTER: SettingDef = SettingDef {
    key: "counter",
    control: "counter",
    title: "Counter",
    help: "Where the countdown sits while you type. Poster is one huge number bottom right, cut by the edge; corner is smaller and whole; above is a small number just over the text.",
    search: "timer clock",
    palette_label: "counter",
    on_settings_page: true,
    kind: choice!(Counter, counter),
};

pub static LIVE_WPM: SettingDef = SettingDef {
    key: "live-wpm",
    control: "livewpm",
    title: "Live speed",
    help: "Show words a minute while you type.",
    search: "wpm on off",
    palette_label: "live speed",
    on_settings_page: true,
    kind: toggle!(show_live_wpm),
};

pub static PROGRESS_BAR: SettingDef = SettingDef {
    key: "progress-bar",
    control: "progressbar",
    title: "Progress bar",
    help: "A thin line along the top that fills as the test runs.",
    search: ON_OFF,
    palette_label: "progress bar",
    on_settings_page: true,
    kind: toggle!(show_progress_bar),
};

pub static PACE_GHOST: SettingDef = SettingDef {
    key: "ghost",
    control: "ghost",
    title: "Pace ghost",
    help: "A faint second caret moving at your best speed for the test on screen. Race yourself.",
    search: ON_OFF,
    palette_label: "pace ghost",
    on_settings_page: true,
    kind: toggle!(pace_ghost),
};

pub static FUNBOX: SettingDef = SettingDef {
    key: "funbox",
    control: "funbox",
    title: "Funbox",
    help: "Toys. Upside down turns the text over; hidden hides words you have typed and lines you have not reached.",
    search: "",
    palette_label: "funbox",
    on_settings_page: true,
    kind: choice!(Funbox, funbox),
};

pub static KEYBOARD: SettingDef = SettingDef {
    key: "keyboard",
    control: "keyboard",
    title: "On-screen keyboard",
    help: "Shows the key you pressed and hints the next one. It pulls your eyes down, so it is off by default.",
    search: ON_OFF,
    palette_label: "on-screen keyboard",
    on_settings_page: true,
    kind: toggle!(show_keyboard),
};

pub static LAYOUT: SettingDef = SettingDef {
    key: "layout",
    control: "layout",
    title: "Keyboard layout",
    help: "The layout the on-screen keyboard and the heatmap draw.",
    search: "",
    palette_label: "keyboard layout",
    on_settings_page: true,
    kind: choice!(KeyboardLayout, keyboard_layout),
};

pub static SOUND: SettingDef = SettingDef {
    key: "sound",
    control: "sound",
    title: "Key sounds",
    // The settings page swaps this for a warning when no audio output could be opened.
    help: "A sound on every key, pitched a little higher as you heat up. \"theme\" picks the one that suits the theme.",
    search: "audio volume mute",
    palette_label: "sound",
    on_settings_page: true,
    kind: choice!(SoundPack, sound),
};

/// Every entry, for the test that checks each one is placed in the palette and on the page.
pub static ALL: &[&SettingDef] = &[
    &PUNCTUATION,
    &CAPITALS,
    &NUMBERS,
    &STOP_ON_ERROR,
    &CONFIDENCE,
    &BLIND,
    &ALLOW_SKIP,
    &WEAK_KEYS,
    &MOTION,
    &CARET,
    &COUNTER,
    &LIVE_WPM,
    &PROGRESS_BAR,
    &PACE_GHOST,
    &FUNBOX,
    &KEYBOARD,
    &LAYOUT,
    &SOUND,
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::palette::{self, Action};
    use crate::state::{Screen, State};

    #[test]
    fn keys_are_unique() {
        for (i, a) in ALL.iter().enumerate() {
            assert!(ALL[i + 1..].iter().all(|b| a.key != b.key), "{} is listed twice", a.key);
        }
    }

    #[test]
    fn every_entry_is_in_the_palette() {
        let commands = palette::commands(&State::ephemeral(1));
        for def in ALL {
            let count = commands.iter().filter(|c| matches!(c.action, Action::Toggle(d) | Action::Choice(d, _) if d == *def)).count();
            let want = match def.kind {
                Kind::Toggle { .. } => 1,
                Kind::Choice { len, .. } => len,
            };
            assert_eq!(count, want, "{} has {count} palette commands, not {want}", def.key);
        }
        for c in &commands {
            if let Action::Toggle(def) | Action::Choice(def, _) = c.action {
                assert!(ALL.contains(&def), "{} is in the palette but not listed in ALL", def.key);
            }
        }
    }

    #[test]
    fn every_entry_is_on_the_settings_page() {
        let mut rt = crate::app()
            .init(|| {
                let mut s = State::ephemeral(1);
                s.go(Screen::Settings);
                s
            })
            .headless_runtime(crate::WINDOW, rune::Env::new(true, 1.0));
        rt.frame(0.0);
        let keys: Vec<String> = rt.elements().into_iter().filter_map(|e| e.key).collect();
        let has = |key: &str| keys.iter().any(|k| k == key);
        assert!(has(&crate::keys::setting("theme")), "the settings page did not render");
        for def in ALL {
            let row = crate::keys::setting(def.key);
            assert_eq!(has(&row), def.on_settings_page, "{row}");
            if def.on_settings_page {
                let options = match def.kind {
                    Kind::Toggle { .. } => vec!["off", "on"],
                    Kind::Choice { .. } => def.options(),
                };
                for option in options {
                    let chip = crate::keys::option(def.control, option);
                    assert!(has(&chip), "{} has no {chip} chip", def.key);
                }
            }
        }
    }
}
