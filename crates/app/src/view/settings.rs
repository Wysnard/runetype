//! The settings screen: every option as a row of choices. Changes apply and save at once.

use rune::{Cx, El, ScrollSpec, col, el, row, text};
use typhra_core::config::FONT_SIZE_RANGE;
use typhra_core::{CaretStyle, EffectsLevel, Funbox, IconStyle, KeyboardLayout, Settings, SoundPack, StopOnError, WordList};

use crate::state::State;
use crate::ui::Look;
use crate::{fonts, palette};

/// The width of the left column, where the section names sit.
const NAMES: f32 = 200.0;

/// A section: a strong rule across the page with the section's name under it in the left
/// column. It takes no height of its own beyond the rule, so the first setting sits beside
/// the name.
fn section(look: &Look, title: &str) -> El {
    el().w_full().h(2.0).mt(22.0).fill(look.t.text).child(text(title).font(look.ui_strong(14.0)).color(look.t.text).absolute(0.0, 14.0))
}

/// A setting: its name and what it does on the left, its control on the right, in the
/// right-hand column with a thin rule above.
fn setting(look: &Look, key: &str, title: &str, help: &str, control: El) -> El {
    row().key(format!("set-{key}")).w_full().pl(NAMES).child(
        row()
            .grow(1.0)
            .min_h(56.0)
            .py(9.0)
            .gap(24.0)
            .items_center()
            .border_sides([1.0, 0.0, 0.0, 0.0], look.rule_color())
            .child(
                col()
                    .grow(1.0)
                    .shrink()
                    .gap(2.0)
                    .child(text(title).font(look.ui(16.0)).color(look.t.text))
                    .child(text(help).font(look.ui(13.0)).color(look.t.sub).wrap()),
            )
            .child(control),
    )
}

/// A row of chips, one per option, the current one selected.
fn choices<T: Copy + PartialEq + 'static>(look: &Look, key: &str, options: &[(T, &str)], current: T, set: fn(&mut Settings, T)) -> El {
    let mut group = look.pill().role("radiogroup");
    for (value, label) in options.iter().copied() {
        group = group.child(
            look.toggle_chip(format!("{key}-{label}"), label, value == current)
                .role("radio")
                .checked(value == current)
                .on_press(move |s: &mut State| s.update_settings(|x| set(x, value))),
        );
    }
    group
}

fn switch(look: &Look, key: &str, on: bool, set: fn(&mut Settings, bool)) -> El {
    choices(look, key, &[(false, "off"), (true, "on")], on, set)
}

fn theme_swatch(look: &Look, theme: &crate::theme::Theme, current: bool) -> El {
    let id = theme.id.clone();
    let mut swatch = look
        .tab_stop(row())
        .key(format!("theme-{}", theme.id))
        .role("radio")
        .label(format!("{} theme: {}", theme.name, theme.vibe))
        .checked(current)
        .h(34.0)
        .px(10.0)
        .gap(8.0)
        .center_y()
        .radius(8.0)
        .fill(theme.bg)
        .border(1.0, look.rule_color())
        .cursor(rune::Cursor::Pointer)
        .on_press(move |s: &mut State| {
            let id = id.clone();
            s.update_settings(|x| x.theme = id);
        })
        .child(el().size(10.0, 10.0).radius(5.0).fill(theme.accent))
        .child(text(theme.name.to_lowercase()).font(look.ui(14.0)).color(theme.text));
    if current {
        swatch = swatch.outline(2.0, 2.0, look.t.text);
    }
    if theme.custom {
        let id = theme.id.clone();
        swatch = swatch.child(
            text("×")
                .key(format!("theme-remove-{}", theme.id))
                .role("button")
                .label(format!("Remove the {} theme", theme.name))
                .font(look.mono(14.0))
                .color(theme.sub)
                .on_press(move |s: &mut State| s.remove_theme(&id)),
        );
    }
    swatch
}

fn themes(s: &State, look: &Look) -> El {
    let mut grid = row().key("themes").role("radiogroup").flex_wrap().gaps(10.0, 10.0).w(520.0).justify_end();
    for theme in &s.themes {
        grid = grid.child(theme_swatch(look, theme, theme.id == s.theme().id));
    }
    grid.child(look.chip("theme-import", "import…", false).on_press_tx(crate::view::dialogs::open_theme_import))
}

/// The fonts that ship with the app, each with a chip of its own.
const BUNDLED_FONTS: [&str; 4] = [fonts::DEFAULT_FAMILY, fonts::CLASSIC_MONO, fonts::SANS_FAMILY, fonts::GROTESQUE];

fn font_control(s: &State, look: &Look) -> El {
    let current = &s.settings.font_family;
    let mut group = look.pill();
    for bundled in BUNDLED_FONTS {
        group = group.child(
            look.toggle_chip(format!("font-{bundled}"), &bundled.to_lowercase(), current.eq_ignore_ascii_case(bundled))
                .on_press(move |s: &mut State| s.update_settings(|x| x.font_family = bundled.to_owned())),
        );
    }
    let other = !BUNDLED_FONTS.iter().any(|b| current.eq_ignore_ascii_case(b));
    let label = if other { format!("{}…", current.to_lowercase()) } else { "system fonts…".to_owned() };
    group.child(look.toggle_chip("font-more", &label, other).on_press_tx(|s: &mut State, tx| palette::open_with(s, tx, "font ")))
}

fn font_size(s: &State, look: &Look) -> El {
    let size = s.settings.font_size;
    look.pill()
        .child(
            look.chip("font-smaller", "−", false)
                .label("Smaller text")
                .disabled(size <= FONT_SIZE_RANGE.0)
                .on_press(|s: &mut State| s.update_settings(|x| x.font_size -= 2.0)),
        )
        .child(text(format!("{size:.0}")).key("font-size").font(look.ui(14.0)).color(look.t.text).w(30.0).align(rune::Align::Center))
        .child(
            look.chip("font-larger", "+", false)
                .label("Larger text")
                .disabled(size >= FONT_SIZE_RANGE.1)
                .on_press(|s: &mut State| s.update_settings(|x| x.font_size += 2.0)),
        )
}

pub fn view(s: &State, _cx: &mut Cx<State>, look: &Look) -> El {
    let x = &s.settings;
    let mut word_lists = look.pill().role("radiogroup");
    for name in s.word_list_names() {
        let label = WordList::display_name(&name);
        let chosen = name.clone();
        word_lists = word_lists.child(
            look.toggle_chip(format!("list-{name}"), &label, x.word_list == name)
                .on_press(move |s: &mut State| s.update_settings(|x| x.word_list = chosen.clone())),
        );
    }
    let lists_help = match s.store.word_lists_location() {
        Some(folder) => {
            format!("Where time and words tests draw their words from. Add your own lists (any language) as JSON files in {folder}")
        }
        None => "Where time and words tests draw their words from.".to_owned(),
    };

    let body = col()
        .key("settings-body")
        .w_full()
        .pb(32.0)
        .child(section(look, "Test"))
        .child(setting(look, "word-list", "Word list", &lists_help, word_lists))
        .child(setting(
            look,
            "stop-on-error",
            "Stop on error",
            "Letter: a wrong key is not accepted. Word: space waits until the word is right.",
            choices(look, "stop", &StopOnError::ALL.map(|v| (v, v.label())), x.stop_on_error, |x, v| x.stop_on_error = v),
        ))
        .child(setting(
            look,
            "confidence",
            "Confidence mode",
            "Backspace is disabled: commit to every key.",
            switch(look, "confidence", x.confidence, |x, v| x.confidence = v),
        ))
        .child(setting(
            look,
            "blind",
            "Blind mode",
            "Mistakes are not highlighted while you type.",
            switch(look, "blind", x.blind, |x, v| x.blind = v),
        ))
        .child(setting(
            look,
            "allow-skip",
            "Allow skipping words",
            "Space on a word with nothing typed moves past it.",
            switch(look, "skip", x.allow_skip, |x, v| x.allow_skip = v),
        ))
        .child(setting(
            look,
            "weak-keys",
            "Weak keys practice",
            "Favour words with the keys you miss most or type slowest, from your history.",
            switch(look, "weak", x.weak_keys, |x, v| x.weak_keys = v),
        ))
        .child(section(look, "Appearance"))
        .child(setting(
            look,
            "theme",
            "Theme",
            "The colours of the page, and how typing and mistakes look. It does not follow your system.",
            themes(s, look),
        ))
        .child(setting(
            look,
            "effects",
            "Effects",
            if s.effects_cap.is_some() {
                "How much motion and light. Lowered to subtle for now because frames were dropping: choose a level to undo."
            } else {
                "How much motion and light. Off moves nothing; subtle is the calm default."
            },
            choices(look, "effects", &EffectsLevel::ALL.map(|v| (v, v.label())), x.effects, |x, v| x.effects = v),
        ))
        .child(setting(
            look,
            "caret",
            "Caret",
            "The shape of the caret.",
            choices(look, "caret", &CaretStyle::ALL.map(|v| (v, v.label())), x.caret, |x, v| x.caret = v),
        ))
        .child(setting(
            look,
            "icons",
            "Icons",
            "How the icons are drawn: cut has square ends and sharp corners, round has curves.",
            choices(look, "icons", &IconStyle::ALL.map(|v| (v, v.label())), x.icons, |x, v| x.icons = v),
        ))
        .child(setting(
            look,
            "font",
            "Font",
            "The typeface of the whole app: the passage, the numbers and the controls. Any installed font works.",
            font_control(s, look),
        ))
        .child(setting(look, "font-size", "Passage size", "The size of the text you type, in points.", font_size(s, look)))
        .child(setting(
            look,
            "live-wpm",
            "Live speed",
            "Show words a minute while you type.",
            switch(look, "livewpm", x.show_live_wpm, |x, v| x.show_live_wpm = v),
        ))
        .child(setting(
            look,
            "progress-bar",
            "Progress bar",
            "A thin line along the top that fills as the test runs.",
            switch(look, "progressbar", x.show_progress_bar, |x, v| x.show_progress_bar = v),
        ))
        .child(setting(
            look,
            "ghost",
            "Pace ghost",
            "A faint second caret moving at your best speed for the test on screen. Race yourself.",
            switch(look, "ghost", x.pace_ghost, |x, v| x.pace_ghost = v),
        ))
        .child(setting(
            look,
            "funbox",
            "Funbox",
            "Toys. Upside down turns the text over; hidden hides words you have typed and lines you have not reached.",
            choices(look, "funbox", &Funbox::ALL.map(|v| (v, v.label())), x.funbox, |x, v| x.funbox = v),
        ))
        .child(section(look, "Keyboard and sound"))
        .child(setting(
            look,
            "keyboard",
            "On-screen keyboard",
            "Shows the key you pressed and hints the next one. It pulls your eyes down, so it is off by default.",
            switch(look, "keyboard", x.show_keyboard, |x, v| x.show_keyboard = v),
        ))
        .child(setting(
            look,
            "layout",
            "Keyboard layout",
            "The layout the on-screen keyboard and the heatmap draw.",
            choices(look, "layout", &KeyboardLayout::ALL.map(|v| (v, v.label())), x.keyboard_layout, |x, v| x.keyboard_layout = v),
        ))
        .child(setting(
            look,
            "sound",
            "Key sounds",
            if s.sound.unavailable() {
                "A sound on every key. No audio output could be opened, so this is silent for now."
            } else {
                "A sound on every key, pitched a little higher as you heat up. \"theme\" picks the one that suits the theme."
            },
            choices(look, "sound", &SoundPack::ALL.map(|v| (v, v.label())), x.sound, |x, v| x.sound = v),
        ))
        .child(section(look, "Data"))
        .child(setting(
            look,
            "storage",
            "Saved in",
            &s.store.describe(),
            look.pill().child(
                look.chip("clear-history", "clear history", false)
                    .disabled(s.history.results.is_empty())
                    .on_press(|s: &mut State| s.clear_history()),
            ),
        ))
        .child(setting(
            look,
            "reset",
            "Reset settings",
            "Put every setting back to its default.",
            look.pill().child(
                look.chip("reset-settings", "reset", false).on_press(|s: &mut State| s.update_settings(|x| *x = Settings::default())),
            ),
        ));

    col().key("stage").w_full().grow(1.0).min_h(0.0).child(
        look.screen(col())
            .key("settings")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec { stick_bottom: false })
            .scroll_edge_fade(16.0)
            .child(row().w_full().px(look.gutter).child(body)),
    )
}
