//! The command palette (`mod+shift+p`): every setting and action, searchable, so the whole
//! app can be driven without leaving the keyboard.

use rune::{Cx, El, Key, KeyEvent, TextEdit, Tx, col, el, row, spacer, text, text_input};
use typhra_core::{CaretStyle, Counter, Funbox, IconStyle, KeyboardLayout, Mode, Motion, QuoteLen, SoundPack, StopOnError, WordList};

use crate::keys;
use crate::state::{Overlay, Screen, State};
use crate::theme::{CaretGlow, Celebration, ErrorFx, Ignition, Keycaps, Surface, Tweak};
use crate::ui::Look;
use crate::{fonts, replay};

/// Rows shown at once; the list scrolls to keep the highlighted one in view.
const VISIBLE: usize = 9;
const ROW: f32 = 34.0;

/// What a command does.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Mode(Mode),
    WordList(String),
    Punctuation,
    Numbers,
    Theme(String),
    Motion(Motion),
    /// A change to the current theme's look (an edited copy, for a built-in theme).
    Tweak(Tweak),
    Caret(CaretStyle),
    Counter(Counter),
    Font(String),
    FontSize(f32),
    Keyboard,
    Layout(KeyboardLayout),
    Sound(SoundPack),
    StopOnError(StopOnError),
    Funbox(Funbox),
    Blind,
    Confidence,
    AllowSkip,
    WeakKeys,
    LiveWpm,
    ProgressBar,
    PaceGhost,
    Go(Screen),
    NewTest,
    Restart,
    Replay,
    ExportVideo,
    CustomText,
    ImportTheme,
    CopyTheme,
    RenameTheme,
    ClearHistory,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Command {
    /// What is searched and shown: `theme: paper`, `mode: time 30`.
    pub label: String,
    /// Shown on the right: `current`, `on`, or nothing.
    pub hint: &'static str,
    pub action: Action,
}

fn on_off(on: bool) -> &'static str {
    if on { "on" } else { "off" }
}

/// Every command, in the order shown before a query narrows them.
pub fn commands(s: &State) -> Vec<Command> {
    let x = &s.settings;
    let mut out = Vec::new();
    let mut add = |label: String, hint: &'static str, action: Action| out.push(Command { label, hint, action });
    let current = |on: bool| if on { "current" } else { "" };

    add("new test".into(), "", Action::NewTest);
    add("repeat test (the same words)".into(), "", Action::Restart);
    for secs in Mode::TIMES {
        add(format!("mode: time {secs}"), current(x.mode == Mode::Time(secs)), Action::Mode(Mode::Time(secs)));
    }
    for count in Mode::WORD_COUNTS {
        add(format!("mode: words {count}"), current(x.mode == Mode::Words(count)), Action::Mode(Mode::Words(count)));
    }
    for len in QuoteLen::ALL {
        add(format!("mode: quote {}", len.label()), current(x.mode == Mode::Quote(len)), Action::Mode(Mode::Quote(len)));
    }
    add("mode: zen".into(), current(x.mode == Mode::Zen), Action::Mode(Mode::Zen));
    add("mode: custom".into(), current(x.mode == Mode::Custom), Action::Mode(Mode::Custom));
    add("custom text: edit…".into(), "", Action::CustomText);
    for name in s.word_list_names() {
        add(format!("word list: {}", WordList::display_name(&name)), current(x.word_list == name), Action::WordList(name));
    }
    add("punctuation".into(), on_off(x.punctuation), Action::Punctuation);
    add("numbers".into(), on_off(x.numbers), Action::Numbers);
    for theme in &s.themes {
        add(format!("theme: {}", theme.name.to_lowercase()), current(theme.id == s.theme().id), Action::Theme(theme.id.clone()));
    }
    add("theme: import from json…".into(), "", Action::ImportTheme);
    add("theme: copy as json".into(), "", Action::CopyTheme);
    if s.theme().custom {
        add("theme: rename…".into(), "", Action::RenameTheme);
    }
    let t = s.theme();
    for v in Surface::ALL {
        add(format!("theme background: {}", v.label()), current(t.surface == *v), Action::Tweak(Tweak::Surface(*v)));
    }
    for v in Ignition::ALL {
        add(format!("theme typed letters: {}", v.label()), current(t.ignition == *v), Action::Tweak(Tweak::Ignition(*v)));
    }
    for v in ErrorFx::ALL {
        add(format!("theme mistakes: {}", v.label()), current(t.error_fx == *v), Action::Tweak(Tweak::Mistakes(*v)));
    }
    for v in CaretGlow::ALL {
        add(format!("theme caret glow: {}", v.label()), current(t.caret == *v), Action::Tweak(Tweak::Caret(*v)));
    }
    for v in Keycaps::ALL {
        add(format!("theme keycaps: {}", v.label()), current(t.keycaps == *v), Action::Tweak(Tweak::Keycaps(*v)));
    }
    for v in IconStyle::ALL {
        add(format!("theme icons: {}", v.label()), current(t.icons == v), Action::Tweak(Tweak::Icons(v)));
    }
    for v in Celebration::ALL {
        add(format!("theme personal best: {}", v.label()), current(t.celebration == *v), Action::Tweak(Tweak::Celebration(*v)));
    }
    for motion in Motion::ALL {
        add(format!("motion: {}", motion.label()), current(x.motion == motion), Action::Motion(motion));
    }
    for caret in CaretStyle::ALL {
        add(format!("caret: {}", caret.label()), current(x.caret == caret), Action::Caret(caret));
    }
    for counter in Counter::ALL {
        add(format!("counter: {}", counter.label()), current(x.counter == counter), Action::Counter(counter));
    }
    add("font size: larger".into(), "", Action::FontSize(2.0));
    add("font size: smaller".into(), "", Action::FontSize(-2.0));
    add("on-screen keyboard".into(), on_off(x.show_keyboard), Action::Keyboard);
    for layout in KeyboardLayout::ALL {
        add(format!("keyboard layout: {}", layout.label()), current(x.keyboard_layout == layout), Action::Layout(layout));
    }
    for pack in SoundPack::ALL {
        add(format!("sound: {}", pack.label()), current(x.sound == pack), Action::Sound(pack));
    }
    for stop in StopOnError::ALL {
        add(format!("stop on error: {}", stop.label()), current(x.stop_on_error == stop), Action::StopOnError(stop));
    }
    for toy in Funbox::ALL {
        add(format!("funbox: {}", toy.label()), current(x.funbox == toy), Action::Funbox(toy));
    }
    add("blind mode".into(), on_off(x.blind), Action::Blind);
    add("confidence mode".into(), on_off(x.confidence), Action::Confidence);
    add("allow skipping words".into(), on_off(x.allow_skip), Action::AllowSkip);
    add("weak keys practice".into(), on_off(x.weak_keys), Action::WeakKeys);
    add("live speed".into(), on_off(x.show_live_wpm), Action::LiveWpm);
    add("progress bar".into(), on_off(x.show_progress_bar), Action::ProgressBar);
    add("pace ghost".into(), on_off(x.pace_ghost), Action::PaceGhost);
    add("go to: test".into(), "", Action::Go(Screen::Typing));
    add("go to: stats".into(), "", Action::Go(Screen::Stats));
    add("go to: settings".into(), "", Action::Go(Screen::Settings));
    if s.outcome.as_ref().is_some_and(|o| !o.record.result.keystrokes.is_empty()) {
        add("watch replay of the last test".into(), "", Action::Replay);
        if cfg!(not(target_arch = "wasm32")) {
            add("export replay of the last test as a video".into(), "", Action::ExportVideo);
        }
    }
    add("clear history".into(), "", Action::ClearHistory);
    // Fonts last: on a desktop there can be hundreds.
    let theme_font = typhra_core::config::THEME_FONT;
    add(format!("font: {theme_font}"), current(x.font_family.eq_ignore_ascii_case(theme_font)), Action::Font(theme_font.to_owned()));
    for choice in &s.font_choices {
        let on = x.font_family.eq_ignore_ascii_case(&choice.name);
        add(format!("font: {}", choice.name.to_lowercase()), current(on), Action::Font(choice.name.clone()));
    }
    out
}

/// The commands matching `query`, best first: every whitespace-separated term must appear in
/// the label, and labels where the first term starts a word rank above the rest. The original
/// order breaks ties, so an empty query lists everything as built.
pub fn filter(commands: &[Command], query: &str) -> Vec<usize> {
    let query = query.to_lowercase();
    let terms: Vec<&str> = query.split_whitespace().collect();
    let mut matches: Vec<(u8, usize)> = commands
        .iter()
        .enumerate()
        .filter(|(_, c)| terms.iter().all(|term| c.label.contains(term)))
        .map(|(i, c)| {
            let first = terms.first().copied().unwrap_or("");
            let rank = if first.is_empty() || c.label.starts_with(first) {
                0
            } else if c.label.split([' ', ':']).any(|word| word.starts_with(first)) {
                1
            } else {
                2
            };
            (rank, i)
        })
        .collect();
    matches.sort();
    matches.into_iter().map(|(_, i)| i).collect()
}

/// The first row to show so that `index` is visible among `len` rows.
pub fn window_start(index: usize, len: usize) -> usize {
    index.saturating_sub(VISIBLE / 2).min(len.saturating_sub(VISIBLE))
}

pub fn open(s: &mut State, tx: &mut Tx) {
    open_with(s, tx, "");
}

/// Opens the palette with `query` already typed (the font picker opens it at `font `).
pub fn open_with(s: &mut State, tx: &mut Tx, query: &str) {
    if s.font_choices.is_empty() {
        // Listing installed fonts asks the OS; do it the first time the palette opens.
        s.font_choices = fonts::choices();
    }
    s.palette_query = TextEdit::new(query);
    s.palette_index = 0;
    s.overlay = Overlay::Palette;
    tx.focus_when_shown(keys::PALETTE_INPUT, false);
}

pub fn close(s: &mut State, tx: &mut Tx) {
    s.overlay = Overlay::None;
    tx.blur();
}

/// Runs a command. Most are a settings change; the palette closes first so a new test (or
/// another overlay) is what the change lands on.
pub fn run(s: &mut State, action: Action, tx: &mut Tx) {
    close(s, tx);
    match action {
        Action::Mode(mode) => {
            s.go(Screen::Typing);
            s.update_settings(|x| x.set_mode(mode));
        }
        Action::WordList(name) => s.update_settings(|x| x.word_list = name),
        Action::Punctuation => s.update_settings(|x| x.punctuation = !x.punctuation),
        Action::Numbers => s.update_settings(|x| x.numbers = !x.numbers),
        Action::Theme(id) => s.update_settings(|x| x.theme = id),
        Action::Motion(motion) => s.update_settings(|x| x.motion = motion),
        Action::Tweak(tweak) => s.tweak_theme(tweak),
        Action::Caret(caret) => s.update_settings(|x| x.caret = caret),
        Action::Counter(counter) => s.update_settings(|x| x.counter = counter),
        Action::Font(name) => s.update_settings(|x| x.font_family = name),
        Action::FontSize(delta) => s.update_settings(|x| x.font_size += delta),
        Action::Keyboard => s.update_settings(|x| x.show_keyboard = !x.show_keyboard),
        Action::Layout(layout) => s.update_settings(|x| x.keyboard_layout = layout),
        Action::Sound(pack) => s.update_settings(|x| x.sound = pack),
        Action::StopOnError(stop) => s.update_settings(|x| x.stop_on_error = stop),
        Action::Funbox(toy) => s.update_settings(|x| x.funbox = toy),
        Action::Blind => s.update_settings(|x| x.blind = !x.blind),
        Action::Confidence => s.update_settings(|x| x.confidence = !x.confidence),
        Action::AllowSkip => s.update_settings(|x| x.allow_skip = !x.allow_skip),
        Action::WeakKeys => s.update_settings(|x| x.weak_keys = !x.weak_keys),
        Action::LiveWpm => s.update_settings(|x| x.show_live_wpm = !x.show_live_wpm),
        Action::ProgressBar => s.update_settings(|x| x.show_progress_bar = !x.show_progress_bar),
        Action::PaceGhost => s.update_settings(|x| x.pace_ghost = !x.pace_ghost),
        Action::Go(screen) => s.go(screen),
        Action::NewTest => s.new_test(),
        Action::Restart => s.restart(),
        Action::Replay => replay::start(s, 1.0),
        Action::ExportVideo => crate::export::start(s),
        Action::CustomText => crate::view::dialogs::open_custom_text(s, tx),
        Action::ImportTheme => crate::view::dialogs::open_theme_import(s, tx),
        Action::CopyTheme => s.copy_theme(tx),
        Action::RenameTheme => {
            s.go(Screen::Settings);
            tx.scroll_into_view(keys::setting("theme"));
            s.start_rename(tx);
        }
        Action::ClearHistory => s.clear_history(),
    }
}

/// Keys while the palette's field has focus: arrows move, Return runs, Escape closes.
/// Everything else types into the query.
fn field_key(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    let all = commands(s);
    let shown = filter(&all, &s.palette_query.text);
    match ev.key {
        Key::Down => s.palette_index = if shown.is_empty() { 0 } else { (s.palette_index + 1) % shown.len() },
        Key::Up => s.palette_index = if shown.is_empty() { 0 } else { (s.palette_index + shown.len() - 1) % shown.len() },
        Key::Enter => {
            if let Some(&i) = shown.get(s.palette_index) {
                run(s, all[i].action.clone(), tx);
            }
        }
        Key::Escape => close(s, tx),
        Key::Tab => {}
        _ => return false,
    }
    // The list is redrawn in place; nothing should slide.
    tx.instant();
    true
}

/// Keys that reach the window while the palette is open (its field passed them on, or
/// lost focus to a click on the panel).
pub fn on_key(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    field_key(s, ev, tx)
}

pub fn view(s: &State, _cx: &mut Cx<State>, look: &Look) -> El {
    let t = &look.t;
    let all = commands(s);
    let shown = filter(&all, &s.palette_query.text);
    let index = s.palette_index.min(shown.len().saturating_sub(1));
    let start = window_start(index, shown.len());

    let field = text_input(&s.palette_query, look.mono(15.0))
        .key(keys::PALETTE_INPUT)
        .label("Command")
        .placeholder("type a command…", t.sub)
        .color(t.text)
        .grow(1.0)
        .h(44.0)
        .align_y(rune::Align::Center)
        .on_edit(|s: &mut State| &mut s.palette_query)
        .on_input_change(|s: &mut State, tx| {
            s.palette_index = 0;
            tx.instant();
        })
        .on_input_key(field_key);

    let mut list = col().key(keys::PALETTE_LIST).role("listbox").label("Commands").w_full();
    for (row_index, &i) in shown.iter().enumerate().skip(start).take(VISIBLE) {
        let command = &all[i];
        let selected = row_index == index;
        let action = command.action.clone();
        list = list.child(
            row()
                .key(keys::command(&command.label))
                .role("option")
                .label(command.label.clone())
                .w_full()
                .h(ROW)
                .px(14.0)
                .center_y()
                .radius(6.0)
                .fill(if selected { t.text.alpha(0.09) } else { rune::Color::TRANSPARENT })
                .hover_fill(t.text.alpha(0.06))
                .cursor(rune::Cursor::Pointer)
                .on_press_tx(move |s: &mut State, tx| run(s, action.clone(), tx))
                .child(text(command.label.clone()).font(look.mono(13.0)).color(if selected { t.text } else { t.sub }).truncate())
                .child(spacer())
                .child(text(command.hint).font(look.mono(11.0)).color(t.accent)),
        );
    }
    if shown.is_empty() {
        list = list.child(row().h(ROW).px(14.0).center_y().child(text("no matching command").font(look.mono(13.0)).color(t.sub)));
    }
    let count = format!("{} of {}", if shown.is_empty() { 0 } else { index + 1 }, shown.len());

    let panel = col()
        .key(keys::PALETTE)
        .role("dialog")
        .label("Command palette")
        .w(580.0)
        .radius(12.0)
        .fill(t.raised())
        .border(1.0, t.line())
        .shadow(18.0, 48.0, rune::Color::BLACK.alpha(if t.dark { 0.5 } else { 0.18 }))
        .modal_tx(true, |s: &mut State, tx| close(s, tx))
        .child(row().w_full().px(14.0).center_y().child(text("›").font(look.mono_bold(16.0)).color(t.accent).mr(10.0)).child(field))
        .child(el().w_full().h(1.0).fill(t.line()))
        .child(col().w_full().padding(6.0).child(list))
        .child(
            row()
                .w_full()
                .h(30.0)
                .px(14.0)
                .center_y()
                .gap(16.0)
                .fill(t.text.alpha(0.03))
                .child(look.keys(&["↑", "↓"], "move"))
                .child(look.hint(&["Enter"], "run"))
                .child(look.hint(&["Esc"], "close"))
                .child(spacer())
                .child(text(count).font(look.mono(11.0)).color(t.sub)),
        );
    crate::view::dialogs::scrim(look, panel, 96.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(s: &State, query: &str) -> Vec<String> {
        let all = commands(s);
        filter(&all, query).into_iter().map(|i| all[i].label.clone()).collect()
    }

    #[test]
    fn an_empty_query_lists_every_command_in_order() {
        let s = State::ephemeral(1);
        let all = commands(&s);
        assert_eq!(filter(&all, ""), (0..all.len()).collect::<Vec<_>>());
        assert_eq!(all[0].label, "new test");
        assert!(all.len() > 50, "{}", all.len());
    }

    #[test]
    fn every_term_must_match_and_word_starts_rank_first() {
        let s = State::ephemeral(1);
        assert_eq!(labels(&s, "theme pa"), ["theme: paper"]);
        assert_eq!(labels(&s, "icons"), ["theme icons: cut", "theme icons: round"]);
        let time = labels(&s, "time");
        assert_eq!(time[..4], ["mode: time 15", "mode: time 30", "mode: time 60", "mode: time 120"]);
        assert!(labels(&s, "zzzz").is_empty());
        // Case and spacing don't matter.
        assert_eq!(labels(&s, "  THEME   PaPer "), ["theme: paper"]);
        // A term starting the label outranks one starting a later word.
        let mode = labels(&s, "mode");
        assert!(mode[0].starts_with("mode:"));
        assert!(mode.iter().any(|l| l == "blind mode"));
        assert!(mode.iter().position(|l| l == "blind mode").unwrap() > mode.iter().position(|l| l == "mode: zen").unwrap());
    }

    #[test]
    fn hints_show_the_current_choice_and_toggle_state() {
        let mut s = State::ephemeral(1);
        s.update_settings(|x| x.punctuation = true);
        let all = commands(&s);
        let hint = |label: &str| all.iter().find(|c| c.label == label).unwrap().hint;
        assert_eq!(hint("mode: time 30"), "current");
        assert_eq!(hint("mode: time 15"), "");
        assert_eq!(hint("punctuation"), "on");
        assert_eq!(hint("numbers"), "off");
        assert_eq!(hint("theme: navy"), "current");
    }

    #[test]
    fn the_window_keeps_the_highlight_in_view() {
        assert_eq!(window_start(0, 40), 0);
        assert_eq!(window_start(4, 40), 0);
        assert_eq!(window_start(10, 40), 6);
        assert_eq!(window_start(39, 40), 31);
        assert_eq!(window_start(2, 3), 0);
    }

    #[test]
    fn the_replay_command_appears_only_with_something_to_replay() {
        let mut s = State::ephemeral(1);
        assert!(!commands(&s).iter().any(|c| c.action == Action::Replay));
        crate::demo::finish(&mut s, crate::demo::Typist::flawless(70.0));
        assert!(commands(&s).iter().any(|c| c.action == Action::Replay));
    }
}
