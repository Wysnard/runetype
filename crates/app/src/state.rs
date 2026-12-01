//! The app's state and everything that changes it. Views read this; handlers call these
//! methods. Nothing here draws.

use rune::{LiveText, TextEdit};
use typhra_core::{GenOptions, Generator, Heatmap, History, Mode, PbOutcome, Phase, Quote, Record, Rng, Settings, TestSession, WordList};
use typhra_storage::Store;

use crate::fx::Heat;
use crate::theme::Theme;
use crate::{fonts, platform};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Screen {
    #[default]
    Typing,
    Results,
    Stats,
    Settings,
}

impl Screen {
    /// Where the screen sits in the menu, left to right. A test and its result are both
    /// "Practice".
    fn place(self) -> i8 {
        match self {
            Screen::Typing | Screen::Results => 0,
            Screen::Stats => 1,
            Screen::Settings => 2,
        }
    }

    /// The direction this screen comes in from when it replaces `from`, as a unit step:
    /// from the right when it is further along the menu and from the left when it is
    /// before it. Within Practice, a result rises from below and the next test drops in
    /// from above.
    pub fn enters_from(self, from: Screen) -> (f32, f32) {
        match self.place() - from.place() {
            0 if self == Screen::Results => (0.0, 1.0),
            0 => (0.0, -1.0),
            step => (f32::from(step.signum()), 0.0),
        }
    }
}

/// What floats over the current screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Overlay {
    #[default]
    None,
    /// The command palette (`mod+shift+p`).
    Palette,
    /// The editor for custom-mode text.
    CustomText,
    /// Paste a theme's JSON to add it.
    ThemeImport,
}

/// The finished test being shown on the results screen.
#[derive(Clone, Debug)]
pub struct Outcome {
    pub record: Record,
    pub pb: PbOutcome,
    /// Where the quote came from, in quote mode.
    pub source: Option<String>,
    /// The rules the test ran under, so a replay applies its keys the same way.
    pub options: typhra_core::SessionOptions,
    /// Whether the result was stored (a test with nothing right in it is shown, not kept).
    pub kept: bool,
    /// Computed once since deriving the word chart replays the whole keystroke log.
    pub word_spans: Vec<typhra_core::WordSpan>,
    pub mistakes: usize,
    /// Current beat of the result entrance.
    pub build_step: u8,
    /// 0 during the count-up, 1 during the celebration, 2 once settled.
    pub stage: u8,
    pub stage_at: f64,
}

impl Outcome {
    pub const BUILD_STEPS: u8 = 16;
    pub const BUILD_TIME: f64 = 0.48;

    fn mistakes(record: &Record) -> usize {
        record
            .result
            .keystrokes
            .iter()
            .filter(|k| !k.correct && !matches!(k.key, typhra_core::Key::Backspace | typhra_core::Key::WordBackspace))
            .count()
    }
}

/// A word being shaken after a wrong key; cleared a few frames later so it springs back.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shake {
    pub word: usize,
    pub until: f64,
    /// Alternates so two errors in a row push opposite ways.
    pub left: bool,
}

/// How long the chrome stays hidden after the last key of a running test.
const HIDE_UI_FOR: f64 = 2.5;
/// Custom mode's text when the user hasn't pasted any.
pub const CUSTOM_FALLBACK: &str = "paste your own text in the custom text editor and it will appear here ready to type";

pub struct State {
    pub screen: Screen,
    /// The screen shown before this one: the new screen comes in from that side
    /// ([`Screen::enters_from`]).
    pub came_from: Screen,
    pub overlay: Overlay,
    pub session: TestSession,
    /// The session as it was before any key, so "restart" replays the same words.
    pristine: TestSession,
    pub settings: Settings,
    pub history: History,
    /// Per-key stats over the stored history; rebuilt when a result is added.
    pub heatmap: Heatmap,
    pub store: Store,
    pub themes: Vec<Theme>,
    /// Word lists the user added as data files, beside the built-in ones.
    pub word_lists: Vec<WordList>,
    pub outcome: Option<Outcome>,
    /// The source of the quote being typed.
    pub quote_source: Option<String>,
    rng: Rng,
    /// The latest frame clock seen, in seconds.
    pub clock: f64,
    /// When the last test key landed; the chrome hides for a while after it.
    pub last_key: f64,
    /// Tab was the last key on the typing screen: the restart button is brought up (it hides
    /// while a test runs) so focus can land on it.
    pub tab_armed: bool,
    /// Whether a control has keyboard focus. Tab moves it, Enter presses what it is on, and
    /// typing drops it so the keys reach the test again.
    pub has_focus: bool,
    pub hovered_link: Option<&'static str>,
    pub focused_link: Option<&'static str>,
    /// The icon button under the pointer, and the one with keyboard focus, as (key, name): a
    /// label under it names it (`view::tooltip`), since icon buttons carry no text of their own.
    pub hovered: Option<(String, String)>,
    pub focused: Option<(String, String)>,
    /// Whether the chrome is hidden right now; `poll` keeps it in step with [`State::focused`].
    pub chrome_hidden: bool,
    pub heat: Heat,
    pub shake: Option<Shake>,
    /// The letter just mistyped (word, cell) and when, for the error zap at `Full` and above.
    pub zap: Option<(usize, usize, f64)>,
    /// The word just completed correctly and when, for its flash at `Full` and above.
    pub flash: Option<(usize, f64)>,
    /// The timer (or word counter) and live WPM, updated without rebuilding the view.
    pub timer_text: LiveText,
    pub wpm_text: LiveText,
    /// The mono slot no longer matches `settings.font_family`; `poll` applies it.
    pub fonts_dirty: bool,
    /// A short message at the bottom of the window (a save error, "theme added").
    pub notice: Option<(String, f64)>,
    /// The command palette's query and highlighted row.
    pub palette_query: TextEdit,
    pub palette_index: usize,
    /// The custom-text and theme-import editors.
    pub custom_edit: TextEdit,
    pub import_edit: TextEdit,
    pub import_error: Option<String>,
    /// The fonts the palette offers; listed from the OS the first time it opens.
    pub font_choices: Vec<fonts::FontChoice>,
    /// The key just pressed and when its highlight ends, for the on-screen keyboard.
    pub tap: Option<(char, f64)>,
    /// The key of the on-screen keyboard heatmap being inspected on the stats screen.
    pub inspect_key: Option<char>,
    /// The history table's sort, selection and column widths, and the row order it shows
    /// (indices into `history.results`).
    pub table: rune_kit::TableState,
    pub table_rows: Vec<usize>,
    /// The most the effects level may be for the rest of this session, set when frames were
    /// dropping at a higher one. The saved setting is left alone.
    pub effects_cap: Option<typhra_core::EffectsLevel>,
    /// A headless run or a test: no audio, no frame-rate judgements, nothing from the real clock.
    pub headless: bool,
    /// A replay video being rendered by a headless copy of the app.
    pub export: Option<crate::export::Export>,
    /// In that headless copy: when, on its clock, the replay should begin.
    pub export_replay_at: Option<f64>,
    /// A replay of the last result in progress.
    pub replay: Option<crate::replay::Replay>,
    pub sound: crate::sound::Sound,
}

impl State {
    /// State over the platform's persistent store.
    pub fn load() -> State {
        State::with_store(Store::open(), platform::seed())
    }

    /// State over a store that forgets, with a fixed seed: for tests and headless runs, which
    /// must be reproducible and must not read or write the user's real data.
    pub fn ephemeral(seed: u64) -> State {
        let mut state = State::with_store(Store::in_memory(), seed);
        state.sound.muted = true;
        state.headless = true;
        state
    }

    /// State for the headless copy that renders a replay to video: the exporting app's
    /// settings and result, on the results screen, with the replay due after a short lead-in.
    pub fn for_export(job: crate::export::Job) -> State {
        let mut state = State::ephemeral(7);
        state.settings = job.settings.sanitized();
        state.fonts_dirty = true;
        state.outcome = Some(Outcome {
            word_spans: job.record.result.word_spans(job.options),
            mistakes: Outcome::mistakes(&job.record),
            record: job.record,
            pb: PbOutcome::Unranked,
            source: job.source,
            options: job.options,
            kept: true,
            build_step: 0,
            stage: 2,
            stage_at: 0.0,
        });
        state.show(Screen::Results);
        state.export_replay_at = Some(crate::export::lead_in());
        state
    }

    pub fn with_store(store: Store, seed: u64) -> State {
        fonts::register();
        let settings = store.settings();
        let history = store.history();
        let mut themes = Theme::builtin();
        if let Some(json) = store.custom_themes() {
            let custom = Theme::custom_from_json(&json, &themes);
            themes.extend(custom);
        }
        let word_lists = store.word_lists();
        let heatmap = history.heatmap();
        let session = TestSession::zen(Default::default());
        // Always applied on the first frame, even for the default font: on the web Rune starts
        // with its own mono face whatever `AppSpec::families` says. Asking for the families
        // the slots already hold costs nothing.
        let fonts_dirty = true;
        let custom_edit = TextEdit::new(settings.custom_text.as_str());
        let mut state = State {
            screen: Screen::Typing,
            came_from: Screen::Typing,
            overlay: Overlay::None,
            pristine: session.clone(),
            session,
            settings,
            history,
            heatmap,
            store,
            themes,
            word_lists,
            outcome: None,
            quote_source: None,
            rng: Rng::new(seed),
            clock: 0.0,
            last_key: f64::NEG_INFINITY,
            tab_armed: false,
            has_focus: false,
            hovered_link: None,
            focused_link: None,
            hovered: None,
            focused: None,
            chrome_hidden: false,
            heat: Heat::default(),
            shake: None,
            zap: None,
            flash: None,
            timer_text: LiveText::new(""),
            wpm_text: LiveText::new(""),
            fonts_dirty,
            notice: None,
            palette_query: TextEdit::new(""),
            palette_index: 0,
            custom_edit,
            import_edit: TextEdit::new(""),
            import_error: None,
            font_choices: Vec::new(),
            tap: None,
            inspect_key: None,
            table: rune_kit::TableState::new().key("history-table"),
            table_rows: Vec::new(),
            effects_cap: None,
            headless: false,
            export: None,
            export_replay_at: None,
            replay: None,
            sound: crate::sound::Sound::default(),
        };
        state.resort_table();
        state.new_test();
        state
    }

    /// The active theme; an unknown id (a removed custom theme) falls back to the default.
    pub fn theme(&self) -> &Theme {
        self.themes.iter().find(|t| t.id == self.settings.theme).unwrap_or(&self.themes[0])
    }

    /// The key sound to play: the chosen pack, or the theme's own when the setting is "theme".
    pub fn sound_pack(&self) -> typhra_core::SoundPack {
        match self.settings.sound {
            typhra_core::SoundPack::Theme => self.theme().sound,
            pack => pack,
        }
    }

    /// Whether a test (or a replay of one) is being typed right now. Ambient effects move
    /// only while this holds, so the app still draws nothing at rest.
    pub fn typing_live(&self) -> bool {
        self.screen == Screen::Typing && self.session.phase == Phase::Running
    }

    /// The effects level in force: the saved setting, unless this session has been capped
    /// lower because frames were dropping.
    pub fn effects(&self) -> typhra_core::EffectsLevel {
        self.effects_cap.map_or(self.settings.effects, |cap| cap.min(self.settings.effects))
    }

    /// Steps the effects down to `subtle` for this session: the compositor calls it when
    /// frames with GPU effects have been dropping. The setting itself is not changed, and
    /// choosing a level again in settings lifts the cap.
    pub fn limit_effects(&mut self) {
        use typhra_core::EffectsLevel;
        if self.headless || self.effects() < EffectsLevel::Full {
            return;
        }
        self.effects_cap = Some(EffectsLevel::Subtle);
        self.zap = None;
        self.flash = None;
        self.notify("Effects lowered to subtle for now: frames were dropping. Set the level again in settings to undo.");
    }

    /// The pace the ghost caret runs at: your best for the kind of test on screen, when the
    /// ghost is on and there is a best to race.
    pub fn ghost_wpm(&self) -> Option<f64> {
        if !self.settings.pace_ghost || !self.settings.mode.ranked() {
            return None;
        }
        let x = &self.settings;
        let key = typhra_core::pb_key_for(x.mode, &x.word_list, x.punctuation, x.numbers);
        self.history.best(&key).map(|record| record.result.wpm).filter(|wpm| *wpm > 0.0)
    }

    /// The word list in use: one the user added, else a built-in (an unknown name, such as
    /// a list whose file was removed, falls back to the default).
    pub fn word_list(&self) -> &WordList {
        let name = &self.settings.word_list;
        self.word_lists.iter().find(|l| &l.name == name).unwrap_or_else(|| WordList::builtin(name))
    }

    /// The names of every word list on offer, built-in first.
    pub fn word_list_names(&self) -> Vec<String> {
        WordList::BUILTIN.iter().map(|n| (*n).to_owned()).chain(self.word_lists.iter().map(|l| l.name.clone())).collect()
    }

    /// Whether the chrome (header, mode bar, hints) should be hidden: a test is running and
    /// a key landed recently. Stop typing and it fades back.
    pub fn focused(&self) -> bool {
        self.screen == Screen::Typing
            && self.overlay == Overlay::None
            && self.replay.is_none()
            && self.session.phase == Phase::Running
            && self.clock - self.last_key < HIDE_UI_FOR
    }

    fn generator(&mut self) -> Generator {
        let list = self.word_list().clone();
        let list = &list;
        let options = GenOptions { punctuation: self.settings.punctuation, numbers: self.settings.numbers };
        let seed = self.rng.next_u64();
        if self.settings.weak_keys && !self.heatmap.weakest(1).is_empty() {
            let heatmap = self.heatmap.clone();
            Generator::weighted(list, options, seed, move |word| heatmap.word_weight(word))
        } else {
            Generator::new(list, options, seed)
        }
    }

    /// Starts a fresh test for the current settings, with new words.
    pub fn new_test(&mut self) {
        let options = self.settings.session_options();
        self.quote_source = None;
        let session = match self.settings.mode {
            Mode::Time(secs) => TestSession::timed(secs, self.generator(), options),
            Mode::Words(count) => TestSession::words(count, self.generator(), options),
            Mode::Quote(len) => {
                let last = self.outcome.as_ref().map(|o| o.record.result.text.clone());
                let quote = Quote::pick(len, &mut self.rng, last.as_deref());
                self.quote_source = Some(quote.source.clone());
                TestSession::text(Mode::Quote(len), &quote.text, options)
            }
            Mode::Zen => TestSession::zen(options),
            Mode::Custom => {
                let text = self.settings.custom_text.trim();
                TestSession::text(Mode::Custom, if text.is_empty() { CUSTOM_FALLBACK } else { text }, options)
            }
        };
        self.pristine = session.clone();
        self.begin(session);
    }

    /// Starts a short drill made from the last result's weakest words: the ones with
    /// mistakes first, then the slowest, each several times over in a shuffled order.
    /// It runs as a custom test, so it never counts towards a personal best.
    pub fn practise_slow_words(&mut self) {
        let Some(outcome) = &self.outcome else { return };
        let mut spans = outcome.word_spans.clone();
        spans.retain(|w| w.word.chars().count() >= 2);
        spans.sort_by(|a, b| (b.mistakes > 0).cmp(&(a.mistakes > 0)).then(a.wpm.total_cmp(&b.wpm)));
        let mut words: Vec<String> = Vec::new();
        for span in spans {
            if !words.contains(&span.word) {
                words.push(span.word);
            }
            if words.len() == 6 {
                break;
            }
        }
        if words.is_empty() {
            return;
        }
        let mut drill: Vec<String> = Vec::new();
        for _ in 0..4 {
            let mut round = words.clone();
            for i in (1..round.len()).rev() {
                round.swap(i, (self.rng.next_u64() % (i as u64 + 1)) as usize);
            }
            // The same word twice in a row reads as a stutter: move it along.
            if round.len() > 1 && drill.last() == round.first() {
                round.rotate_left(1);
            }
            drill.extend(round);
        }
        self.quote_source = None;
        let session = TestSession::text(Mode::Custom, &drill.join(" "), self.settings.session_options());
        self.pristine = session.clone();
        self.begin(session);
    }

    /// Starts the same test again: the same words, nothing typed.
    pub fn restart(&mut self) {
        let session = self.pristine.clone();
        self.begin(session);
    }

    fn begin(&mut self, session: TestSession) {
        self.session = session;
        self.show(Screen::Typing);
        self.overlay = Overlay::None;
        self.heat.reset();
        self.shake = None;
        self.zap = None;
        self.flash = None;
        self.replay = None;
        self.last_key = f64::NEG_INFINITY;
        self.chrome_hidden = false;
        self.refresh_live(true);
    }

    /// Shows a screen. Leaving the typing screen abandons a running test.
    pub fn go(&mut self, screen: Screen) {
        if screen == self.screen {
            return;
        }
        self.overlay = Overlay::None;
        self.replay = None;
        match screen {
            Screen::Typing => self.new_test(),
            // The results screen is only reached by finishing a test.
            Screen::Results if self.outcome.is_none() => {}
            _ => self.show(screen),
        }
    }

    /// Puts a screen up, remembering the one it replaces. Everything that changes the screen
    /// comes through here, so the view always knows which way the new one enters.
    pub(crate) fn show(&mut self, screen: Screen) {
        if screen != self.screen {
            self.hovered_link = None;
            self.focused_link = None;
            self.hovered = None;
            self.focused = None;
            self.came_from = self.screen;
            self.screen = screen;
        }
    }

    /// Changes settings, saves them, and starts a new test when the change affects the words
    /// or the rules (anything else leaves a test in progress alone).
    pub fn update_settings(&mut self, change: impl FnOnce(&mut Settings)) {
        let before = self.settings.clone();
        change(&mut self.settings);
        self.settings = self.settings.clone().sanitized();
        if self.settings == before {
            return;
        }
        if self.settings.font_family != before.font_family {
            self.fonts_dirty = true;
        }
        if self.settings.effects != before.effects {
            // Choosing a level is a decision: it overrides this session's automatic cap.
            self.effects_cap = None;
        }
        let s = &self.settings;
        let test_changed = s.mode != before.mode
            || s.word_list != before.word_list
            || s.punctuation != before.punctuation
            || s.numbers != before.numbers
            || s.custom_text != before.custom_text
            || s.weak_keys != before.weak_keys
            || s.session_options() != before.session_options();
        if let Err(error) = self.store.save_settings(&self.settings) {
            self.notify(format!("Settings were not saved: {error}"));
        }
        if test_changed && self.screen != Screen::Settings && self.screen != Screen::Stats {
            self.new_test();
        } else if test_changed {
            // On another screen: have the new test ready for when they go back.
            let (screen, came_from) = (self.screen, self.came_from);
            self.new_test();
            (self.screen, self.came_from) = (screen, came_from);
        }
    }

    /// Records the finished test and shows its result.
    pub fn complete(&mut self) {
        let Some(result) = self.session.result() else { return };
        let generated = matches!(result.mode, Mode::Time(_) | Mode::Words(_));
        let record = Record::new(
            result,
            platform::unix_ms(),
            if generated { &self.settings.word_list } else { "" },
            generated && self.settings.punctuation,
            generated && self.settings.numbers,
            &mut self.rng,
        );
        // A test with nothing right in it isn't a result worth keeping (a cat on the keyboard,
        // a time test started by accident), and it must never become a personal best.
        let keep = record.result.chars.correct > 0 && record.result.duration >= 1.0;
        let pb = if keep {
            self.heatmap.add_log(&record.result.keystrokes);
            let pb = self.history.add(record.clone());
            if let Err(error) = self.store.save_history(&self.history) {
                self.notify(format!("This result was not saved: {error}"));
            }
            self.resort_table();
            pb
        } else {
            PbOutcome::Unranked
        };
        // With effects off there is no reveal: the numbers are simply there.
        let stage = if self.effects() == typhra_core::EffectsLevel::Off { 2 } else { 0 };
        self.outcome = Some(Outcome {
            word_spans: record.result.word_spans(self.session.options),
            mistakes: Outcome::mistakes(&record),
            record,
            pb,
            source: self.quote_source.clone(),
            options: self.session.options,
            kept: keep,
            build_step: 0,
            stage,
            stage_at: self.clock,
        });
        self.show(Screen::Results);
        self.heat.reset();
        self.shake = None;
    }

    /// Updates the live timer and WPM texts. They are `LiveText`s, so this redraws two labels
    /// without rebuilding the view; with `force` it writes even when the second hasn't changed.
    pub fn refresh_live(&mut self, _force: bool) {
        // A replay runs on the recorded test's time, not the frame clock.
        let now = self.replay.as_ref().map_or(self.clock, |replay| replay.time(self.clock));
        let s = &self.session;
        let timer = match s.mode {
            Mode::Time(_) => format!("{}", s.remaining(now).unwrap_or(0.0).ceil() as u64),
            Mode::Zen => format!("{}", s.submitted()),
            // Words left, counting down like the clock does.
            _ => format!("{}", s.words.len().saturating_sub(s.submitted())),
        };
        self.timer_text.set(timer);
        let wpm = if s.phase == Phase::Idle || s.elapsed(now) < 0.5 { 0.0 } else { s.live_wpm(now) };
        self.wpm_text.set(format!("{}", wpm.round() as u64));
    }

    /// Rebuilds the history table's row order for its current sort.
    pub fn resort_table(&mut self) {
        self.table_rows = crate::view::stats::sorted_rows(&self.history, self.table.sort());
    }

    pub fn notify(&mut self, message: impl Into<String>) {
        self.notice = Some((message.into(), self.clock + 4.0));
    }

    /// Deletes every stored result.
    pub fn clear_history(&mut self) {
        self.history = History::new();
        self.heatmap = Heatmap::default();
        self.outcome = None;
        self.resort_table();
        match self.store.clear_history() {
            Ok(()) => self.notify("History cleared"),
            Err(error) => self.notify(format!("History was not cleared: {error}")),
        }
    }

    /// Adds a theme from pasted JSON and switches to it.
    pub fn import_theme(&mut self, json: &str) -> Result<(), String> {
        let mut theme = Theme::from_json(json)?;
        if self.themes.iter().any(|t| t.id == theme.id && !t.custom) {
            return Err(format!("\"{}\" is the name of a built-in theme; give yours another name", theme.name));
        }
        theme.custom = true;
        let id = theme.id.clone();
        let name = theme.name.clone();
        self.themes.retain(|t| t.id != id);
        self.themes.push(theme);
        // Keep the documents as pasted, so a theme round-trips exactly and can carry fields
        // this version doesn't read.
        let mut stored: Vec<serde_json::Value> =
            self.store.custom_themes().and_then(|json| serde_json::from_str(&json).ok()).unwrap_or_default();
        stored.retain(|v| Theme::from_value(v).map_or(true, |t| t.id != id));
        stored.push(serde_json::from_str(json).map_err(|e| e.to_string())?);
        if let Err(error) = self.store.save_custom_themes(&serde_json::Value::Array(stored).to_string()) {
            self.notify(format!("The theme is in use but was not saved: {error}"));
        } else {
            self.notify(format!("Theme \"{name}\" added"));
        }
        self.update_settings(|s| s.theme = id);
        Ok(())
    }

    /// Removes an imported theme; the default takes over if it was in use.
    pub fn remove_theme(&mut self, id: &str) {
        if !self.themes.iter().any(|t| t.id == id && t.custom) {
            return;
        }
        self.themes.retain(|t| t.id != id);
        let stored: Vec<serde_json::Value> = self
            .store
            .custom_themes()
            .and_then(|json| serde_json::from_str::<Vec<serde_json::Value>>(&json).ok())
            .unwrap_or_default()
            .into_iter()
            .filter(|v| Theme::from_value(v).map_or(true, |t| t.id != id))
            .collect();
        if let Err(error) = self.store.save_custom_themes(&serde_json::Value::Array(stored).to_string()) {
            self.notify(format!("The theme was not removed from storage: {error}"));
        }
        if self.settings.theme == id {
            self.update_settings(|s| s.theme = typhra_core::config::DEFAULT_THEME.to_owned());
        }
    }
}
