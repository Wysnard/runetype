//! The settings screen: every option as a row of choices. Changes apply and save at once.

use rune::{Cx, El, ScrollSpec, col, el, row, spacer, text};
use runetype_core::config::FONT_SIZE_RANGE;
use runetype_core::{CaretStyle, EffectsLevel, Funbox, KeyboardLayout, Settings, SoundPack, StopOnError, WordList};

use crate::state::State;
use crate::ui::Look;
use crate::{fonts, palette};

const WIDTH: f32 = 860.0;

fn section(look: &Look, title: &str) -> El {
    col()
        .w_full()
        .pt(22.0)
        .pb(6.0)
        .child(text(title).font(look.mono_bold(13.0)).color(look.t.accent))
        .child(el().w_full().h(1.0).fill(look.t.line()).mt(8.0))
}

/// A setting: its name and what it does on the left, its control on the right.
fn setting(look: &Look, key: &str, title: &str, help: &str, control: El) -> El {
    row()
        .key(format!("set-{key}"))
        .w_full()
        .py(10.0)
        .gap(24.0)
        .items_center()
        .child(
            col()
                .grow(1.0)
                .shrink()
                .gap(3.0)
                .child(text(title).font(look.mono(14.0)).color(look.t.text))
                .child(text(help).font(look.mono(12.0)).color(look.t.sub).wrap()),
        )
        .child(control)
}

/// A row of chips, one per option, the current one selected.
fn choices<T: Copy + PartialEq + 'static>(look: &Look, key: &str, options: &[(T, &str)], current: T, set: fn(&mut Settings, T)) -> El {
    let mut group = look.pill().role("radiogroup");
    for (value, label) in options.iter().copied() {
        group = group.child(
            look.chip(format!("{key}-{label}"), label, value == current)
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
    let mut swatch = row()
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
        .border(if current { 2.0 } else { 1.0 }, if current { look.t.accent } else { look.t.line() })
        .cursor(rune::Cursor::Pointer)
        .on_press(move |s: &mut State| {
            let id = id.clone();
            s.update_settings(|x| x.theme = id);
        })
        .child(el().size(10.0, 10.0).radius(5.0).fill(theme.accent))
        .child(text(theme.name.to_lowercase()).font(look.mono(13.0)).color(theme.text));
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
    let mut grid = row().key("themes").role("radiogroup").flex_wrap().gaps(8.0, 8.0).w(460.0).justify_end();
    for theme in &s.themes {
        grid = grid.child(theme_swatch(look, theme, theme.id == s.theme().id));
    }
    grid.child(look.chip("theme-import", "import…", false).on_press_tx(crate::view::dialogs::open_theme_import))
}

fn font_control(s: &State, look: &Look) -> El {
    let current = &s.settings.font_family;
    let mut group = look.pill();
    for bundled in [fonts::DEFAULT_FAMILY, fonts::SANS_FAMILY] {
        group = group.child(
            look.chip(format!("font-{bundled}"), &bundled.to_lowercase(), current.eq_ignore_ascii_case(bundled))
                .on_press(move |s: &mut State| s.update_settings(|x| x.font_family = bundled.to_owned())),
        );
    }
    let other = ![fonts::DEFAULT_FAMILY, fonts::SANS_FAMILY].iter().any(|b| current.eq_ignore_ascii_case(b));
    let label = if other { format!("{}…", current.to_lowercase()) } else { "system fonts…".to_owned() };
    group.child(look.chip("font-more", &label, other).on_press_tx(|s: &mut State, tx| palette::open_with(s, tx, "font ")))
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
        .child(text(format!("{size:.0}")).key("font-size").font(look.mono(13.0)).color(look.t.text).w(28.0).align(rune::Align::Center))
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
            look.chip(format!("list-{name}"), &label, x.word_list == name)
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
        .w(WIDTH)
        .pb(32.0)
        .child(section(look, "test"))
        .child(setting(look, "word-list", "word list", &lists_help, word_lists))
        .child(setting(
            look,
            "stop-on-error",
            "stop on error",
            "Letter: a wrong key is not accepted. Word: space waits until the word is right.",
            choices(look, "stop", &StopOnError::ALL.map(|v| (v, v.label())), x.stop_on_error, |x, v| x.stop_on_error = v),
        ))
        .child(setting(
            look,
            "confidence",
            "confidence mode",
            "Backspace is disabled: commit to every key.",
            switch(look, "confidence", x.confidence, |x, v| x.confidence = v),
        ))
        .child(setting(
            look,
            "blind",
            "blind mode",
            "Mistakes are not highlighted while you type.",
            switch(look, "blind", x.blind, |x, v| x.blind = v),
        ))
        .child(setting(
            look,
            "allow-skip",
            "allow skipping words",
            "Space on a word with nothing typed moves past it.",
            switch(look, "skip", x.allow_skip, |x, v| x.allow_skip = v),
        ))
        .child(setting(
            look,
            "weak-keys",
            "weak keys practice",
            "Favour words with the keys you miss most or type slowest, from your history.",
            switch(look, "weak", x.weak_keys, |x, v| x.weak_keys = v),
        ))
        .child(section(look, "appearance"))
        .child(setting(look, "theme", "theme", "A palette and a material: how typing, mistakes and the page look.", themes(s, look)))
        .child(setting(
            look,
            "effects",
            "effects",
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
            "caret",
            "The shape of the caret.",
            choices(look, "caret", &CaretStyle::ALL.map(|v| (v, v.label())), x.caret, |x, v| x.caret = v),
        ))
        .child(setting(look, "font", "font", "The typeface of the test text. Any installed font works.", font_control(s, look)))
        .child(setting(look, "font-size", "font size", "The size of the test text, in points.", font_size(s, look)))
        .child(setting(
            look,
            "live-wpm",
            "live speed",
            "Show words per minute while you type.",
            switch(look, "livewpm", x.show_live_wpm, |x, v| x.show_live_wpm = v),
        ))
        .child(setting(
            look,
            "ghost",
            "pace ghost",
            "A faint second caret moving at your best speed for the test on screen. Race yourself.",
            switch(look, "ghost", x.pace_ghost, |x, v| x.pace_ghost = v),
        ))
        .child(setting(
            look,
            "funbox",
            "funbox",
            "Toys. Upside down turns the text over; hidden hides words you have typed and lines you have not reached.",
            choices(look, "funbox", &Funbox::ALL.map(|v| (v, v.label())), x.funbox, |x, v| x.funbox = v),
        ))
        .child(section(look, "keyboard and sound"))
        .child(setting(
            look,
            "keyboard",
            "on-screen keyboard",
            "Shows the key you pressed and hints the next one. It pulls your eyes down, so it is off by default.",
            switch(look, "keyboard", x.show_keyboard, |x, v| x.show_keyboard = v),
        ))
        .child(setting(
            look,
            "layout",
            "keyboard layout",
            "The layout the on-screen keyboard and the heatmap draw.",
            choices(look, "layout", &KeyboardLayout::ALL.map(|v| (v, v.label())), x.keyboard_layout, |x, v| x.keyboard_layout = v),
        ))
        .child(setting(
            look,
            "sound",
            "key sounds",
            if s.sound.unavailable() {
                "A sound on every key. No audio output could be opened, so this is silent for now."
            } else {
                "A sound on every key, pitched a little higher as you heat up. \"theme\" picks the one that suits the theme."
            },
            choices(look, "sound", &SoundPack::ALL.map(|v| (v, v.label())), x.sound, |x, v| x.sound = v),
        ))
        .child(section(look, "data"))
        .child(setting(
            look,
            "storage",
            "saved in",
            &s.store.describe(),
            look.chip("clear-history", "clear history", false)
                .disabled(s.history.results.is_empty())
                .on_press(|s: &mut State| s.clear_history()),
        ))
        .child(setting(
            look,
            "reset",
            "reset settings",
            "Put every setting back to its default.",
            look.chip("reset-settings", "reset", false).on_press(|s: &mut State| s.update_settings(|x| *x = Settings::default())),
        ));

    col().key("stage").w_full().grow(1.0).min_h(0.0).child(
        col()
            .key("settings")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec { stick_bottom: false })
            .scroll_edge_fade(16.0)
            .child(row().w_full().child(spacer()).child(body).child(spacer())),
    )
}
