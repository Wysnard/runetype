//! The settings screen: every option as a row of choices. Changes apply and save at once.

use rune::{Cx, El, ScrollSpec, TextEdit, col, el, row, text, text_input};
use rune_kit::{ColorPicker, Hsv};
use typhra_core::config::{FONT_SIZE_RANGE, THEME_FONT};
use typhra_core::{CaretStyle, Counter, Funbox, IconStyle, KeyboardLayout, Motion, Settings, SoundPack, StopOnError, WordList};

use crate::keys;
use crate::state::State;
use crate::theme::{CaretGlow, Celebration, ColorSlot, ErrorFx, Ignition, Keycaps, Surface, Theme, Tweak};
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
    row().key(keys::setting(key)).w_full().pl(NAMES).child(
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
            look.toggle_chip(keys::option(key, label), label, value == current)
                .role("radio")
                .checked(value == current)
                .on_press(move |s: &mut State| s.update_settings(|x| set(x, value))),
        );
    }
    group
}

/// A row of chips for one of the current theme's look settings. Choosing one changes the
/// theme (an edited copy, for a built-in one).
fn look_choices<T: Copy + PartialEq + 'static>(
    look: &Look,
    key: &str,
    options: &[T],
    label: fn(T) -> &'static str,
    current: T,
    tweak: fn(T) -> Tweak,
) -> El {
    let mut group = look.pill().role("radiogroup");
    for value in options.iter().copied() {
        group = group.child(
            look.toggle_chip(keys::option(key, label(value)), label(value), value == current)
                .role("radio")
                .checked(value == current)
                .on_press(move |s: &mut State| s.tweak_theme(tweak(value))),
        );
    }
    group
}

/// The theme's colours as swatches; pressing one opens the picker for it under the row.
fn colours(s: &State, look: &Look) -> El {
    let t = s.theme();
    let open = s.color_edit.map(|(slot, _)| slot);
    let mut group = row().key(keys::COLOURS).role("group").flex_wrap().gaps(8.0, 8.0).w(520.0).justify_end();
    for slot in ColorSlot::ALL {
        let color = slot.get(t);
        let mut chip = look
            .tab_stop(row())
            .key(keys::colour(slot.label()))
            .role("button")
            .label(format!("{} colour, {}", slot.label(), color.hex()))
            .checked(open == Some(slot))
            .h(30.0)
            .px(8.0)
            .gap(7.0)
            .center_y()
            .radius(7.0)
            .cursor(rune::Cursor::Pointer)
            .hover_fill(look.t.text.alpha(0.06))
            .on_press(move |s: &mut State| {
                if s.color_edit.is_some_and(|(open, _)| open == slot) {
                    s.color_edit = None;
                } else {
                    let hsv = Hsv::from_color(slot.get(s.theme()));
                    ColorPicker::sync_hex(&mut s.color_hex, hsv);
                    s.color_edit = Some((slot, hsv));
                }
            })
            .child(el().size(16.0, 16.0).radius(8.0).fill(color).border(1.0, look.t.text.alpha(0.25)))
            .child(text(slot.label()).font(look.ui(14.0)).color(look.t.sub));
        if open == Some(slot) {
            chip = chip.outline(2.0, 2.0, look.t.text);
        }
        group = group.child(chip);
    }
    group
}

/// The picker for the colour being edited.
fn colour_picker(s: &State, look: &Look, slot: ColorSlot, last: Hsv) -> El {
    let color = slot.get(s.theme());
    // The picker's own value keeps the hue through grays; anything else (another theme, an
    // edit from elsewhere) starts from the theme's colour.
    let hsv = if last.hex() == color.hex() { last } else { Hsv::from_color(color) };
    ColorPicker::new(hsv)
        .label(format!("{} colour", slot.label()))
        .size(260.0, 150.0)
        .on_change(move |s: &mut State, hsv, _| {
            s.color_edit = Some((slot, hsv));
            s.tweak_theme(Tweak::Color(slot, hsv.to_color()));
        })
        .hex_field(&s.color_hex, |s: &mut State| &mut s.color_hex)
        .build(&look.k)
        .key(keys::COLOR_PICKER)
}

/// A warning under the colours when the text they make is hard to read.
fn readability(t: &Theme) -> Option<&'static str> {
    if Theme::contrast(t.text, t.bg) < 4.5 {
        Some("Typed text is hard to read on this background.")
    } else if Theme::contrast(t.sub, t.bg) < 2.5 {
        Some("Untyped text is hard to read on this background.")
    } else if Theme::contrast(t.sub, t.bg) >= Theme::contrast(t.text, t.bg) {
        Some("Untyped text is as bright as typed text, so typing will not show.")
    } else {
        None
    }
}

fn switch(look: &Look, key: &str, on: bool, set: fn(&mut Settings, bool)) -> El {
    choices(look, key, &[(false, "off"), (true, "on")], on, set)
}

/// The name field that takes a swatch's label while the user's own theme is renamed. Enter
/// saves it, Escape leaves the name as it was, and clicking away saves it if it is a name that
/// can be used.
fn rename_field(s: &State, look: &Look) -> El {
    rune_kit::TextInput::new(&s.theme_name)
        .label("Theme name")
        .width(Some(170.0))
        .height(26.0)
        .on_edit(|s: &mut State| &mut s.theme_name)
        .on_submit(|s: &mut State, tx| {
            s.finish_rename(true);
            if !s.renaming_theme {
                tx.blur();
            }
        })
        .on_blur(|s: &mut State, _| s.finish_rename(false))
        .on_key(|s: &mut State, ev, tx| {
            if ev.key != rune::Key::Escape {
                return false;
            }
            s.cancel_rename();
            tx.blur();
            true
        })
        .build(&look.k)
        .key(keys::THEME_RENAME)
}

fn theme_swatch(s: &State, look: &Look, theme: &crate::theme::Theme, current: bool) -> El {
    let id = theme.id.clone();
    let renaming = current && s.renaming_theme;
    let mut swatch = look
        .tab_stop(row())
        .key(keys::theme(&theme.id))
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
        .child(el().size(10.0, 10.0).radius(5.0).fill(theme.accent));
    if theme.custom {
        // The first press of the pair chose the theme, so the rename is of the active one.
        swatch = swatch.on_double_press_tx(|s: &mut State, tx| s.start_rename(tx));
    }
    swatch = if renaming {
        swatch.child(rename_field(s, look))
    } else {
        swatch.child(text(theme.name.to_lowercase()).font(look.ui(14.0)).color(theme.text))
    };
    if current {
        swatch = swatch.outline(2.0, 2.0, look.t.text);
    }
    if theme.custom {
        let id = theme.id.clone();
        swatch = swatch.child(
            text("×")
                .key(keys::theme_remove(&theme.id))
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
    let mut grid = row().key(keys::THEMES).role("radiogroup").flex_wrap().gaps(10.0, 10.0).w(520.0).justify_end();
    for theme in &s.themes {
        grid = grid.child(theme_swatch(s, look, theme, theme.id == s.theme().id));
    }
    grid.child(look.chip(keys::THEME_IMPORT, "import…", false).on_press_tx(crate::view::dialogs::open_theme_import))
        .child(look.chip(keys::THEME_COPY, "copy as json", false).on_press_tx(|s: &mut State, tx| s.copy_theme(tx)))
}

/// The theme's font, then a chip for each font offered by name (fetched when first needed, and
/// Inter), then the rest (the system's) through the palette. Too many for one band, so they
/// stack in bands of four.
fn font_control(s: &State, look: &Look) -> El {
    let current = &s.settings.font_family;
    let by_theme = current.eq_ignore_ascii_case(THEME_FONT);
    let mut chips = vec![
        look.toggle_chip(keys::FONT_THEME, "theme", by_theme)
            .label(format!("The theme's font: {}", s.theme().font))
            .on_press(|s: &mut State| s.update_settings(|x| x.font_family = THEME_FONT.to_owned())),
    ];
    let named = fonts::ONLINE.iter().map(|f| f.name).chain([fonts::SANS_FAMILY]);
    for name in named {
        chips.push(
            look.toggle_chip(keys::font(name), &name.to_lowercase(), current.eq_ignore_ascii_case(name))
                .on_press(move |s: &mut State| s.update_settings(|x| x.font_family = name.to_owned())),
        );
    }
    let other = !by_theme && !fonts::is_online(current) && !fonts::is_builtin(current);
    let label = if other { format!("{}…", current.to_lowercase()) } else { "system fonts…".to_owned() };
    chips.push(look.toggle_chip(keys::FONT_MORE, &label, other).on_press_tx(|s: &mut State, tx| palette::open_with(s, tx, "font ")));
    let mut bands = col().key(keys::FONTS).role("radiogroup").gap(6.0).items_end();
    let mut chips = chips.into_iter().peekable();
    while chips.peek().is_some() {
        bands = bands.child(chips.by_ref().take(4).fold(look.pill(), El::child));
    }
    bands
}

fn font_size(s: &State, look: &Look) -> El {
    let size = s.settings.font_size;
    look.pill()
        .child(
            look.chip(keys::FONT_SMALLER, "−", false)
                .label("Smaller text")
                .disabled(size <= FONT_SIZE_RANGE.0)
                .on_press(|s: &mut State| s.update_settings(|x| x.font_size -= 2.0)),
        )
        .child(text(format!("{size:.0}")).key(keys::FONT_SIZE).font(look.ui(14.0)).color(look.t.text).w(30.0).align(rune::Align::Center))
        .child(
            look.chip(keys::FONT_LARGER, "+", false)
                .label("Larger text")
                .disabled(size >= FONT_SIZE_RANGE.1)
                .on_press(|s: &mut State| s.update_settings(|x| x.font_size += 2.0)),
        )
}

/// The words a query is matched against: lower case, split on whitespace.
pub fn terms(query: &str) -> Vec<String> {
    query.to_lowercase().split_whitespace().map(str::to_owned).collect()
}

/// Whether every term is found somewhere in `haystack` (any case). No terms match everything.
pub fn matches(terms: &[String], haystack: &[&str]) -> bool {
    let haystack = haystack.join(" ").to_lowercase();
    terms.iter().all(|term| haystack.contains(term.as_str()))
}

/// The option labels of a row of choices, as words a search can find it by.
fn words<T: Copy>(all: &[T], label: impl Fn(T) -> &'static str) -> String {
    all.iter().map(|v| label(*v)).collect::<Vec<_>>().join(" ")
}

/// The settings page as it is built: each setting goes in only if it matches the search, and a
/// section's heading only above the first of its settings that does.
struct Page<'a> {
    look: &'a Look,
    terms: Vec<String>,
    body: El,
    section: &'static str,
    section_shown: bool,
    /// Whether the last setting offered went in, for what hangs under it (the colour picker).
    last_shown: bool,
    shown: usize,
}

impl Page<'_> {
    fn section(mut self, title: &'static str) -> Self {
        self.section = title;
        self.section_shown = false;
        self
    }

    /// A setting, found by its name, its help, its section and `extra` (its options' labels and
    /// other words someone might look for it by).
    fn setting(mut self, key: &str, title: &str, help: &str, extra: &str, control: El) -> Self {
        self.last_shown = matches(&self.terms, &[self.section, title, help, extra]);
        if self.last_shown {
            if !self.section_shown {
                self.body = self.body.child(section(self.look, self.section));
                self.section_shown = true;
            }
            self.body = self.body.child(setting(self.look, key, title, help, control));
            self.shown += 1;
        }
        self
    }

    /// Something under the last setting that shows only when it does.
    fn under(mut self, e: Option<El>) -> Self {
        if self.last_shown {
            self.body = self.body.children(e);
        }
        self
    }
}

/// Keys in the search field: Escape empties it, or leaves it when it is empty. Tab moves on to
/// the settings that are left.
fn search_key(s: &mut State, ev: &rune::KeyEvent, tx: &mut rune::Tx) -> bool {
    match ev.key {
        rune::Key::Escape if !s.settings_query.text.is_empty() => {
            s.settings_query = TextEdit::new("");
            tx.instant();
            true
        }
        rune::Key::Escape => {
            tx.blur();
            true
        }
        _ => false,
    }
}

/// The search field over the settings. Typing anywhere on the screen lands here too
/// (`input::on_key`).
fn search(s: &State, look: &Look) -> El {
    let t = &look.t;
    let field = text_input(&s.settings_query, look.ui(15.0))
        .key(keys::SETTINGS_SEARCH)
        .label("Search settings")
        .placeholder("search settings…", t.sub)
        .color(t.text)
        .grow(1.0)
        .h(40.0)
        .align_y(rune::Align::Center)
        .on_edit(|s: &mut State| &mut s.settings_query)
        // The list narrows in place; nothing should slide.
        .on_input_change(|s: &mut State, tx| {
            // No longer than a link can carry.
            s.cap_search();
            tx.instant();
        })
        .on_input_key(search_key);
    let mut bar = row()
        .key(keys::SETTINGS_SEARCH_BOX)
        .role("search")
        .w_full()
        .h(40.0)
        .pl(14.0)
        .pr(6.0)
        .gap(10.0)
        .center_y()
        .radius(10.0)
        .fill(t.raised())
        .border(1.0, look.rule_color())
        .child(text("/").font(look.mono_bold(15.0)).color(t.accent))
        .child(field);
    if !s.settings_query.text.is_empty() {
        bar = bar.child(look.chip(keys::SETTINGS_SEARCH_CLEAR, "×", false).label("Clear the search").on_press_tx(|s: &mut State, tx| {
            s.settings_query = TextEdit::new("");
            tx.focus(keys::SETTINGS_SEARCH, false);
            tx.instant();
        }));
    }
    bar
}

pub fn view(s: &State, _cx: &mut Cx<State>, look: &Look) -> El {
    let x = &s.settings;
    let t = s.theme();
    let mut word_lists = look.pill().role("radiogroup");
    let names = s.word_list_names();
    for name in &names {
        let label = WordList::display_name(name);
        let chosen = name.clone();
        word_lists = word_lists.child(
            look.toggle_chip(keys::word_list(name), &label, x.word_list == *name)
                .on_press(move |s: &mut State| s.update_settings(|x| x.word_list = chosen.clone())),
        );
    }
    let list_words = names.iter().map(|n| WordList::display_name(n)).collect::<Vec<_>>().join(" ");
    let lists_help = match s.store.word_lists_location() {
        Some(folder) => {
            format!("Where time and words tests draw their words from. Add your own lists (any language) as JSON files in {folder}")
        }
        None => "Where time and words tests draw their words from.".to_owned(),
    };
    let theme_words = s.themes.iter().map(|t| format!("{} {}", t.name, t.vibe)).collect::<Vec<_>>().join(" ");
    let colour_words = format!("color colors palette hex {}", words(&ColorSlot::ALL, ColorSlot::label));
    let font_words =
        format!("typeface family theme {}", fonts::ONLINE.iter().map(|f| f.name).chain([fonts::SANS_FAMILY]).collect::<Vec<_>>().join(" "));
    let on_off = "on off toggle";

    let page = Page { look, terms: terms(&s.settings_query.text), body: col().key(keys::SETTINGS_BODY).w_full().pb(32.0), section: "", section_shown: false, last_shown: false, shown: 0 }
        .section("Test")
        .setting("word-list", "Word list", &lists_help, &format!("language words {list_words}"), word_lists)
        .setting(
            "stop-on-error",
            "Stop on error",
            "Letter: a wrong key is not accepted. Word: space waits until the word is right.",
            &words(&StopOnError::ALL, StopOnError::label),
            choices(look, "stop", &StopOnError::ALL.map(|v| (v, v.label())), x.stop_on_error, |x, v| x.stop_on_error = v),
        )
        .setting(
            "confidence",
            "Confidence mode",
            "Backspace is disabled: commit to every key.",
            on_off,
            switch(look, "confidence", x.confidence, |x, v| x.confidence = v),
        )
        .setting("blind", "Blind mode", "Mistakes are not highlighted while you type.", on_off, switch(look, "blind", x.blind, |x, v| x.blind = v))
        .setting(
            "allow-skip",
            "Allow skipping words",
            "Space on a word with nothing typed moves past it.",
            on_off,
            switch(look, "skip", x.allow_skip, |x, v| x.allow_skip = v),
        )
        .setting(
            "weak-keys",
            "Weak keys practice",
            "Favour words with the keys you miss most or type slowest, from your history.",
            on_off,
            switch(look, "weak", x.weak_keys, |x, v| x.weak_keys = v),
        )
        .section("Appearance")
        .setting(
            "theme",
            "Theme",
            if s.gpu_paused {
                "A preset for the colours and the look below. Glow and backgrounds are paused for now because frames were dropping: pick a theme to bring them back."
            } else {
                "A preset for the colours and the look below. Change anything below and you get your own copy, which you can double-click to rename; the preset stays as it was."
            },
            &format!("dark light import json {theme_words}"),
            themes(s, look),
        )
        .setting("colours", "Colours", readability(t).unwrap_or("The theme's colours. Pick one to change it."), &colour_words, colours(s, look))
        .under(s.color_edit.map(|(slot, last)| row().w_full().pl(NAMES).justify_end().pb(12.0).child(colour_picker(s, look, slot, last))))
        .setting(
            "background",
            "Background",
            "Flat, film grain, or a soft gradient. It never moves while you type.",
            &words(Surface::ALL, Surface::label),
            look_choices(look, "background", Surface::ALL, Surface::label, t.surface, Tweak::Surface),
        )
        .setting(
            "typed-letters",
            "Typed letters",
            "Glow puts a soft light behind what you have typed. It never reaches the letters ahead.",
            &words(Ignition::ALL, Ignition::label),
            look_choices(look, "ignition", Ignition::ALL, Ignition::label, t.ignition, Tweak::Ignition),
        )
        .setting(
            "mistakes",
            "Mistakes",
            "A mistake is always red and underlined. Ember adds a faint glow under the wrong letter.",
            &format!("errors {}", words(ErrorFx::ALL, ErrorFx::label)),
            look_choices(look, "mistakes", ErrorFx::ALL, ErrorFx::label, t.error_fx, Tweak::Mistakes),
        )
        .setting(
            "caret-glow",
            "Caret glow",
            "A small soft glow around the caret, the same at every speed.",
            &format!("cursor {}", words(CaretGlow::ALL, CaretGlow::label)),
            look_choices(look, "caret-glow", CaretGlow::ALL, CaretGlow::label, t.caret, Tweak::Caret),
        )
        .setting(
            "keycaps",
            "Keycaps",
            "How the keys of the on-screen keyboard look.",
            &words(Keycaps::ALL, Keycaps::label),
            look_choices(look, "keycaps", Keycaps::ALL, Keycaps::label, t.keycaps, Tweak::Keycaps),
        )
        .setting(
            "icons",
            "Icons",
            "How the icons are drawn: cut has square ends and sharp corners, round has curves.",
            &words(&IconStyle::ALL, IconStyle::label),
            look_choices(look, "icons", &IconStyle::ALL, IconStyle::label, t.icons, Tweak::Icons),
        )
        .setting(
            "celebration",
            "Personal best",
            "Small underlines a new best; big adds sparks around the number.",
            &format!("pb record celebration {}", words(Celebration::ALL, Celebration::label)),
            look_choices(look, "celebration", Celebration::ALL, Celebration::label, t.celebration, Tweak::Celebration),
        )
        .setting(
            "motion",
            "Motion",
            "How things move: the caret, screen changes, shakes and reveals. Off moves nothing.",
            &format!("animation reduce {}", words(&Motion::ALL, Motion::label)),
            choices(look, "motion", &Motion::ALL.map(|v| (v, v.label())), x.motion, |x, v| x.motion = v),
        )
        .setting(
            "caret",
            "Caret shape",
            "A line, a block or an underline.",
            &format!("cursor {}", words(&CaretStyle::ALL, CaretStyle::label)),
            choices(look, "caret", &CaretStyle::ALL.map(|v| (v, v.label())), x.caret, |x, v| x.caret = v),
        )
        .setting(
            "font",
            "Font",
            "The typeface of the whole app: the passage, the numbers and the controls. Theme uses the one the theme names; any installed font works.",
            &font_words,
            font_control(s, look),
        )
        .setting("font-size", "Passage size", "The size of the text you type, in points.", "font text bigger smaller larger", font_size(s, look))
        .setting(
            "counter",
            "Counter",
            "Where the countdown sits while you type. Poster is one huge number bottom right, cut by the edge; corner is smaller and whole; above is a small number just over the text.",
            &format!("timer clock {}", words(&Counter::ALL, Counter::label)),
            choices(look, "counter", &Counter::ALL.map(|v| (v, v.label())), x.counter, |x, v| x.counter = v),
        )
        .setting(
            "live-wpm",
            "Live speed",
            "Show words a minute while you type.",
            "wpm on off",
            switch(look, "livewpm", x.show_live_wpm, |x, v| x.show_live_wpm = v),
        )
        .setting(
            "progress-bar",
            "Progress bar",
            "A thin line along the top that fills as the test runs.",
            on_off,
            switch(look, "progressbar", x.show_progress_bar, |x, v| x.show_progress_bar = v),
        )
        .setting(
            "ghost",
            "Pace ghost",
            "A faint second caret moving at your best speed for the test on screen. Race yourself.",
            on_off,
            switch(look, "ghost", x.pace_ghost, |x, v| x.pace_ghost = v),
        )
        .setting(
            "funbox",
            "Funbox",
            "Toys. Upside down turns the text over; hidden hides words you have typed and lines you have not reached.",
            &words(&Funbox::ALL, Funbox::label),
            choices(look, "funbox", &Funbox::ALL.map(|v| (v, v.label())), x.funbox, |x, v| x.funbox = v),
        )
        .section("Keyboard and sound")
        .setting(
            "keyboard",
            "On-screen keyboard",
            "Shows the key you pressed and hints the next one. It pulls your eyes down, so it is off by default.",
            on_off,
            switch(look, "keyboard", x.show_keyboard, |x, v| x.show_keyboard = v),
        )
        .setting(
            "layout",
            "Keyboard layout",
            "The layout the on-screen keyboard and the heatmap draw.",
            &words(&KeyboardLayout::ALL, KeyboardLayout::label),
            choices(look, "layout", &KeyboardLayout::ALL.map(|v| (v, v.label())), x.keyboard_layout, |x, v| x.keyboard_layout = v),
        )
        .setting(
            "sound",
            "Key sounds",
            if s.sound.unavailable() {
                "A sound on every key. No audio output could be opened, so this is silent for now."
            } else {
                "A sound on every key, pitched a little higher as you heat up. \"theme\" picks the one that suits the theme."
            },
            &format!("audio volume mute {}", words(&SoundPack::ALL, SoundPack::label)),
            choices(look, "sound", &SoundPack::ALL.map(|v| (v, v.label())), x.sound, |x, v| x.sound = v),
        )
        .section("Data")
        .setting(
            "storage",
            "Saved in",
            &s.store.describe(),
            "storage history clear delete results",
            look.pill().child(
                look.chip(keys::CLEAR_HISTORY, "clear history", false)
                    .disabled(s.history.results.is_empty())
                    .on_press(|s: &mut State| s.clear_history()),
            ),
        )
        .setting(
            "reset",
            "Reset settings",
            "Put every setting back to its default.",
            "defaults restore",
            look.pill().child(
                look.chip(keys::RESET_SETTINGS, "reset", false).on_press(|s: &mut State| s.update_settings(|x| *x = Settings::default())),
            ),
        );

    let mut body = page.body;
    if page.shown == 0 {
        body = body.child(
            row().key(keys::SETTINGS_NONE).w_full().pl(NAMES).pt(24.0).child(
                text(format!("No setting matches \u{201c}{}\u{201d}.", s.settings_query.text.trim()))
                    .font(look.ui(16.0))
                    .color(look.t.sub)
                    .wrap(),
            ),
        );
    }

    col().key(keys::STAGE).w_full().grow(1.0).min_h(0.0).child(
        look.screen(col())
            .key(keys::SETTINGS)
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .child(row().w_full().px(look.gutter).pb(6.0).child(search(s, look)))
            .child(
                col()
                    .key(keys::SETTINGS_SCROLL)
                    .w_full()
                    .grow(1.0)
                    .min_h(0.0)
                    .scroll(ScrollSpec { stick_bottom: false })
                    .scroll_edge_fade(16.0)
                    .child(row().w_full().px(look.gutter).child(body)),
            ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_term_must_be_found_in_any_case() {
        assert!(matches(&terms(""), &["Theme"]));
        assert!(matches(&terms("  THEME "), &["Appearance", "Theme"]));
        assert!(matches(&terms("app them"), &["Appearance", "Theme"]));
        assert!(!matches(&terms("theme zzz"), &["Appearance", "Theme"]));
    }
}
