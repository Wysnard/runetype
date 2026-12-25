//! The command palette (`mod+shift+p`): every setting and action, searchable, so the whole
//! app can be driven without leaving the keyboard.

use rune::{Cx, El, Key, KeyEvent, TextEdit, Tx, col, el, row, spacer, text, text_input};
use typhra_core::{IconStyle, Mode, QuoteLen, Settings, WordList};

use crate::keys;
use crate::settings_registry::{self as reg, Kind, SettingDef};
use crate::state::{Amount, Overlay, Screen, State, ThemePreview};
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
    /// Flips an on/off setting from the registry.
    Toggle(&'static SettingDef),
    /// Picks a registry setting's option, by its index in the enum's `ALL`.
    Choice(&'static SettingDef, usize),
    Theme(String),
    /// A change to the current theme's look (an edited copy, for a built-in theme).
    Tweak(Tweak),
    Font(String),
    FontSize(f32),
    Go(Screen),
    NewTest,
    Restart,
    Replay,
    ExportVideo,
    CustomText,
    /// Opens the dialog for a time limit or word count of the user's own.
    CustomAmount(Amount),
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

fn current(on: bool) -> &'static str {
    if on { "current" } else { "" }
}

/// The command list as it is built.
struct Commands<'a> {
    settings: &'a Settings,
    out: Vec<Command>,
}

impl Commands<'_> {
    fn add(&mut self, label: String, hint: &'static str, action: Action) {
        self.out.push(Command { label, hint, action });
    }

    /// A registry setting's commands: one for a toggle, one per option for a choice.
    fn setting(&mut self, def: &'static SettingDef) {
        match def.kind {
            Kind::Toggle { get, .. } => self.add(def.palette_label.into(), on_off(get(self.settings)), Action::Toggle(def)),
            Kind::Choice { len, label, get, .. } => {
                let now = get(self.settings);
                for i in 0..len {
                    self.add(format!("{}: {}", def.palette_label, label(i)), current(now == Some(i)), Action::Choice(def, i));
                }
            }
        }
    }
}

/// Every command, in the order shown before a query narrows them. Registry settings are placed
/// by hand (`c.setting`) because the palette keeps its own order.
pub fn commands(s: &State) -> Vec<Command> {
    let x = &s.settings;
    let mut c = Commands { settings: x, out: Vec::new() };

    c.add("new test".into(), "", Action::NewTest);
    c.add("repeat test (the same words)".into(), "", Action::Restart);
    for secs in Mode::TIMES {
        c.add(format!("mode: time {secs}"), current(x.mode == Mode::Time(secs)), Action::Mode(Mode::Time(secs)));
    }
    let custom_time = matches!(x.mode, Mode::Time(secs) if !Mode::TIMES.contains(&secs));
    c.add("mode: time custom…".into(), current(custom_time), Action::CustomAmount(Amount::Time));
    for count in Mode::WORD_COUNTS {
        c.add(format!("mode: words {count}"), current(x.mode == Mode::Words(count)), Action::Mode(Mode::Words(count)));
    }
    let custom_words = matches!(x.mode, Mode::Words(count) if !Mode::WORD_COUNTS.contains(&count));
    c.add("mode: words custom…".into(), current(custom_words), Action::CustomAmount(Amount::Words));
    for len in QuoteLen::ALL {
        c.add(format!("mode: quote {}", len.label()), current(x.mode == Mode::Quote(len)), Action::Mode(Mode::Quote(len)));
    }
    c.add("mode: zen".into(), current(x.mode == Mode::Zen), Action::Mode(Mode::Zen));
    c.add("mode: custom".into(), current(x.mode == Mode::Custom), Action::Mode(Mode::Custom));
    c.add("custom text: edit…".into(), "", Action::CustomText);
    for name in s.word_list_names() {
        c.add(format!("word list: {}", WordList::display_name(&name)), current(x.word_list == name), Action::WordList(name));
    }
    c.setting(&reg::PUNCTUATION);
    c.setting(&reg::CAPITALS);
    c.setting(&reg::NUMBERS);
    for theme in &s.themes {
        c.add(format!("theme: {}", theme.name.to_lowercase()), current(theme.id == s.theme().id), Action::Theme(theme.id.clone()));
    }
    c.add("theme: import from json…".into(), "", Action::ImportTheme);
    c.add("theme: copy as json".into(), "", Action::CopyTheme);
    if s.theme().custom {
        c.add("theme: rename…".into(), "", Action::RenameTheme);
    }
    let t = s.theme();
    for v in Surface::ALL {
        c.add(format!("theme background: {}", v.label()), current(t.surface == *v), Action::Tweak(Tweak::Surface(*v)));
    }
    for v in Ignition::ALL {
        c.add(format!("theme typed letters: {}", v.label()), current(t.ignition == *v), Action::Tweak(Tweak::Ignition(*v)));
    }
    for v in ErrorFx::ALL {
        c.add(format!("theme mistakes: {}", v.label()), current(t.error_fx == *v), Action::Tweak(Tweak::Mistakes(*v)));
    }
    for v in CaretGlow::ALL {
        c.add(format!("theme caret glow: {}", v.label()), current(t.caret == *v), Action::Tweak(Tweak::Caret(*v)));
    }
    for v in Keycaps::ALL {
        c.add(format!("theme keycaps: {}", v.label()), current(t.keycaps == *v), Action::Tweak(Tweak::Keycaps(*v)));
    }
    for v in IconStyle::ALL {
        c.add(format!("theme icons: {}", v.label()), current(t.icons == v), Action::Tweak(Tweak::Icons(v)));
    }
    for v in Celebration::ALL {
        c.add(format!("theme personal best: {}", v.label()), current(t.celebration == *v), Action::Tweak(Tweak::Celebration(*v)));
    }
    c.setting(&reg::MOTION);
    c.setting(&reg::CARET);
    c.setting(&reg::COUNTER);
    c.add("font size: larger".into(), "", Action::FontSize(2.0));
    c.add("font size: smaller".into(), "", Action::FontSize(-2.0));
    c.setting(&reg::KEYBOARD);
    for def in [&reg::LAYOUT, &reg::SOUND, &reg::STOP_ON_ERROR, &reg::FUNBOX] {
        c.setting(def);
    }
    for def in [&reg::BLIND, &reg::CONFIDENCE, &reg::ALLOW_SKIP, &reg::WEAK_KEYS, &reg::LIVE_WPM, &reg::PROGRESS_BAR, &reg::PACE_GHOST] {
        c.setting(def);
    }
    c.add("go to: test".into(), "", Action::Go(Screen::Typing));
    c.add("go to: stats".into(), "", Action::Go(Screen::Stats));
    c.add("go to: settings".into(), "", Action::Go(Screen::Settings));
    if s.outcome.as_ref().is_some_and(|o| !o.record.result.keystrokes.is_empty()) {
        c.add("watch replay of the last test".into(), "", Action::Replay);
        if cfg!(not(target_arch = "wasm32")) {
            c.add("export replay of the last test as a video".into(), "", Action::ExportVideo);
        }
    }
    c.add("clear history".into(), "", Action::ClearHistory);
    // Fonts last: on a desktop there can be hundreds.
    for choice in &s.font_choices {
        let on = x.font_family.eq_ignore_ascii_case(&choice.name);
        c.add(format!("font: {}", choice.name.to_lowercase()), current(on), Action::Font(choice.name.clone()));
    }
    c.out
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
    preview_highlighted(s);
    tx.focus_when_shown(keys::PALETTE_INPUT, false);
}

pub fn close(s: &mut State, tx: &mut Tx) {
    s.overlay = Overlay::None;
    s.set_preview(None);
    tx.blur();
}

/// Shows the highlighted command's theme, if it names one, so the whole app can be seen in
/// it before it is chosen; any other command shows the chosen theme.
fn preview_highlighted(s: &mut State) {
    let all = commands(s);
    let shown = filter(&all, &s.palette_query.text);
    let index = s.palette_index.min(shown.len().saturating_sub(1));
    let id = shown.get(index).and_then(|&i| match &all[i].action {
        Action::Theme(id) => Some(id.clone()),
        _ => None,
    });
    s.set_preview(id.map(|id| ThemePreview { id, font: true }));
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
        Action::Toggle(def) => s.update_settings(|x| def.toggle(x)),
        Action::Choice(def, index) => s.update_settings(|x| def.choose(x, index)),
        Action::Theme(id) => s.update_settings(|x| x.theme = id),
        Action::Tweak(tweak) => s.tweak_theme(tweak),
        Action::Font(name) => s.set_font(name),
        Action::FontSize(delta) => s.update_settings(|x| x.font_size += delta),
        Action::Go(screen) => s.go(screen),
        Action::NewTest => s.new_test(),
        Action::Restart => s.restart(),
        Action::Replay => replay::start(s, 1.0),
        Action::ExportVideo => crate::export::start(s),
        Action::CustomText => crate::view::dialogs::open_custom_text(s, tx),
        Action::CustomAmount(amount) => crate::view::dialogs::open_custom_amount(s, tx, amount),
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
    if s.overlay == Overlay::Palette {
        preview_highlighted(s);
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
            preview_highlighted(s);
            tx.instant();
        })
        .on_input_key(field_key);

    let mut list = col().key(keys::PALETTE_LIST).role("listbox").label("Commands").w_full();
    for (row_index, &i) in shown.iter().enumerate().skip(start).take(VISIBLE) {
        let command = &all[i];
        let selected = row_index == index;
        let action = command.action.clone();
        let mut item = row();
        if let Action::Theme(id) = &command.action {
            // Pointing at a theme shows it, as the highlight does; leaving it goes back to the
            // highlighted row's.
            let id = id.clone();
            item = item.on_hover_change(move |s: &mut State, inside, _tx: &mut Tx| {
                if inside {
                    s.set_preview(Some(ThemePreview { id: id.clone(), font: true }));
                } else {
                    preview_highlighted(s);
                }
            });
        }
        list = list.child(
            item.key(keys::command(&command.label))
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
                .on_press(move |s: &mut State, tx: &mut Tx| run(s, action.clone(), tx))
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
