//! The app's state and everything that changes it. Views read this; handlers call these
//! methods. Nothing here draws.

use rune::{LiveText, TextEdit, Tx};
use typhra_core::{GenOptions, Generator, Heatmap, History, Mode, PbOutcome, Phase, Quote, Record, Rng, Settings, TestSession, WordList};
use typhra_storage::Store;

use crate::fx::Heat;
use crate::keys;
use crate::route::{self, Link};
use crate::theme::{ColorSlot, Theme, Tweak};
use crate::theme_library::ThemeLibrary;
use crate::{fonts, history_table, platform};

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
    /// Type a time limit or word count of your own.
    CustomAmount(Amount),
}

/// The length of a test that the custom-length dialog sets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Amount {
    /// A time test's seconds.
    Time,
    /// A words test's count.
    Words,
}

impl Amount {
    /// The mode family the length belongs to.
    pub fn family(self) -> &'static str {
        match self {
            Amount::Time => "time",
            Amount::Words => "words",
        }
    }
}

/// The chart bar under the pointer, and what its label says.
#[derive(Clone, Debug, PartialEq)]
pub struct BarTip {
    /// The chart it belongs to, so only that chart dims around it.
    pub chart: String,
    pub index: usize,
    /// The key of the bar's hover zone, a column as tall as the chart: the label sits over it,
    /// so it keeps one height along a chart and never covers a taller bar next door.
    pub anchor: String,
    pub title: String,
    pub detail: String,
}

impl BarTip {
    /// Whether this is bar `index` of `chart`.
    pub fn is(tip: &Option<BarTip>, chart: &str, index: usize) -> bool {
        tip.as_ref().is_some_and(|t| t.chart == chart && t.index == index)
    }

    /// Whether some bar of `chart` is pointed at.
    pub fn on(tip: &Option<BarTip>, chart: &str) -> bool {
        tip.as_ref().is_some_and(|t| t.chart == chart)
    }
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

/// What the pointer and the keyboard focus are on, for the hover underlines and the labels that
/// float over icon buttons and chart bars. A new screen starts with nothing pointed at; only the
/// count of each icon's plays carries on, so its next move still differs from the last.
#[derive(Clone, Debug, Default)]
pub struct Pointer {
    pub hovered_link: Option<&'static str>,
    pub focused_link: Option<&'static str>,
    /// The icon button under the pointer, and the one with keyboard focus, as (key, name): a
    /// label under it names it (`view::tooltip`), since icon buttons carry no text of their own.
    pub hovered: Option<(String, String)>,
    pub focused: Option<(String, String)>,
    /// For each icon button (by key) that has been hovered or focused: how many times, and
    /// when on the frame clock the last time began. Each time, its icon plays its move
    /// (`Look::icon_button`).
    pub icon_plays: std::collections::HashMap<String, (u32, f64)>,
    /// The chart bar under the pointer: it stays lit while the rest dim, and a label over it
    /// gives its numbers (`view::bar_tooltip`).
    pub bar_tip: Option<BarTip>,
}

/// A theme shown in place of the chosen one while the user looks it over: the one highlighted
/// in the command palette, or the swatch under the pointer on the settings screen. Nothing is
/// saved; moving away or closing the palette brings the chosen theme back.
#[derive(Clone, Debug, PartialEq)]
pub struct ThemePreview {
    pub id: String,
    /// Whether the theme's font is shown too. The palette's rows have fixed sizes, so a new
    /// font can show there; on the settings screen it would reflow the swatches under the
    /// pointer, which would then hover another one.
    pub font: bool,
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
    /// Every theme on offer, and the user's own as stored.
    pub themes: ThemeLibrary,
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
    /// Whether the typing screen warns that Caps Lock is on; `poll` keeps it in step with the
    /// keyboard.
    pub caps_warning: bool,
    /// Caps Lock as the keyboard last reported it. Only a change in it moves
    /// [`State::caps_warning`], so a scene can show the warning with no keyboard at all.
    pub caps_lock: bool,
    pub pointer: Pointer,
    /// The theme being looked at, if any; see [`State::shown_theme`].
    pub preview: Option<ThemePreview>,
    /// Whether the chrome is hidden right now; `poll` keeps it in step with [`State::focused`].
    pub chrome_hidden: bool,
    pub heat: Heat,
    pub shake: Option<Shake>,
    /// The timer (or word counter) and live WPM, updated without rebuilding the view.
    pub timer_text: LiveText,
    pub wpm_text: LiveText,
    /// The whole second of the test the live WPM was last worked out for: it changes once a
    /// second rather than every frame, so it can be read.
    wpm_second: Option<u64>,
    /// The font slots no longer match [`State::font_family`]; `poll` applies it.
    pub fonts_dirty: bool,
    /// A short message at the bottom of the window (a save error, "theme added").
    pub notice: Option<(String, f64)>,
    /// The command palette's query and highlighted row.
    pub palette_query: TextEdit,
    pub palette_index: usize,
    /// What the settings screen's search field holds: only the settings that match it show.
    /// Cleared on leaving the screen.
    pub settings_query: TextEdit,
    /// The custom-text and theme-import editors.
    pub custom_edit: TextEdit,
    pub import_edit: TextEdit,
    pub import_error: Option<String>,
    /// The custom-length field, and why what it held could not be used.
    pub amount_edit: TextEdit,
    pub amount_error: Option<String>,
    /// The theme colour open in the settings colour picker, as the picker last left it (so
    /// dragging through grays keeps the hue), and the picker's hex field.
    pub color_edit: Option<(ColorSlot, rune_kit::Hsv)>,
    pub color_hex: TextEdit,
    /// Whether the active theme's swatch is a name field (a double-click on the user's own
    /// theme), and what the field holds.
    pub renaming_theme: bool,
    pub theme_name: TextEdit,
    /// The fonts the palette offers; listed from the OS the first time it opens.
    pub font_choices: Vec<fonts::FontChoice>,
    /// The fonts themes name, fetched and kept on disk (none in tests and headless runs).
    pub font_downloads: fonts::Downloads,
    /// The key just pressed and when its highlight ends, for the on-screen keyboard.
    pub tap: Option<(char, f64)>,
    /// The key of the on-screen keyboard heatmap being inspected on the stats screen.
    pub inspect_key: Option<char>,
    /// The history table's sort, selection and column widths, and the row order it shows
    /// (indices into `history.results`).
    pub table: rune_kit::TableState,
    pub table_rows: Vec<usize>,
    /// GPU effects (glow, grain, gradients, plastic keycaps, sparkles) are off for the rest of
    /// this session because frames were dropping. The theme itself is left alone.
    pub gpu_paused: bool,
    /// A headless run or a test: no audio, no frame-rate judgements, nothing from the real clock.
    pub headless: bool,
    /// A replay video being rendered by a headless copy of the app.
    pub export: Option<crate::export::Export>,
    /// In that headless copy: when, on its clock, the replay should begin.
    pub export_replay_at: Option<f64>,
    /// A replay of the last result in progress.
    pub replay: Option<crate::replay::Replay>,
    /// What the browser's address bar says right now, once it has been written or read
    /// ([`State::sync_link`] writes only when the app has moved on from it); `None` until then,
    /// or when the address says something the app couldn't follow and is to be rewritten.
    pub link: Option<Link>,
    pub sound: crate::sound::Sound,
}

impl State {
    /// State over the platform's persistent store.
    pub fn load() -> State {
        let mut state = State::with_store(Store::open(), platform::seed());
        state.font_downloads = fonts::Downloads::open();
        let active = state.font_family().to_owned();
        if state.font_downloads.preload_now(&active) {
            state.fonts_dirty = true;
        }
        state.sync_fonts();
        state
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
        state.font_downloads = fonts::Downloads::cached_only();
        state.sync_fonts();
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
        let settings = store.settings();
        let history = store.history();
        let themes = ThemeLibrary::load(&store);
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
            caps_warning: false,
            caps_lock: false,
            pointer: Pointer::default(),
            preview: None,
            chrome_hidden: false,
            heat: Heat::default(),
            shake: None,
            timer_text: LiveText::new(""),
            wpm_text: LiveText::new(""),
            wpm_second: None,
            fonts_dirty,
            notice: None,
            palette_query: TextEdit::new(""),
            settings_query: TextEdit::new(""),
            palette_index: 0,
            custom_edit,
            import_edit: TextEdit::new(""),
            import_error: None,
            amount_edit: TextEdit::new(""),
            amount_error: None,
            color_edit: None,
            color_hex: TextEdit::new(""),
            renaming_theme: false,
            theme_name: TextEdit::new(""),
            font_choices: Vec::new(),
            font_downloads: fonts::Downloads::default(),
            tap: None,
            inspect_key: None,
            table: rune_kit::TableState::new().key(keys::HISTORY_TABLE),
            table_rows: Vec::new(),
            gpu_paused: false,
            headless: false,
            export: None,
            export_replay_at: None,
            replay: None,
            link: None,
            sound: crate::sound::Sound::default(),
        };
        state.resort_table();
        state.new_test();
        if state.settings.legacy_icons.take() == Some(typhra_core::IconStyle::Round) {
            state.keep_round_icons();
        }
        state.keep_theme_font();
        state.keep_font_in_theme();
        state
    }

    /// Round icons were once a setting of their own; now they belong to the theme. Someone who
    /// chose them gets a new theme with them, said out loud, and the theme they were on stays
    /// as it was. Nothing to do when that theme is round already.
    fn keep_round_icons(&mut self) {
        let current = self.theme().clone();
        if current.icons == typhra_core::IconStyle::Round {
            return;
        }
        let mut copy = current.copy_for_editing(self.themes.as_slice());
        copy.icons = typhra_core::IconStyle::Round;
        let (id, name) = (copy.id.clone(), copy.name.clone());
        let saved = self.themes.add(&self.store, copy);
        self.switch_theme_keeping_font(id);
        match saved {
            Err(error) => self.notify(format!("Your round icons are in use but were not saved: {error}")),
            Ok(()) => self.notify(format!(
                "Icons now belong to the theme: your round icons are in a new theme, \"{name}\". {} is unchanged",
                current.name
            )),
        }
    }

    /// The font setting once had a "theme" choice that followed whichever theme was in use. Now
    /// a theme is a preset that sets the font when it is chosen, so whoever had "theme" gets the
    /// font they were looking at, by name, and nothing on screen changes.
    fn keep_theme_font(&mut self) {
        if self.settings.font_family.eq_ignore_ascii_case(typhra_core::config::LEGACY_THEME_FONT) {
            let font = self.theme().font.clone();
            self.change_settings(true, false, |s| s.font_family = font);
        }
    }

    /// The font was once a setting apart from the theme, so it could differ from the one the
    /// theme names. Now the theme carries it: someone whose font differs keeps it, in a new
    /// theme when theirs is built in (said out loud), or written into their own theme.
    fn keep_font_in_theme(&mut self) {
        let font = self.settings.font_family.clone();
        let current = self.theme().clone();
        if current.font.eq_ignore_ascii_case(&font) {
            return;
        }
        let Some(edited) = self.themes.tweak(&self.store, &current, Tweak::Font(font.clone())) else { return };
        self.switch_theme_keeping_font(edited.id);
        match edited.saved {
            Err(error) => self.notify(format!("Your font is in use but was not saved with the theme: {error}")),
            Ok(()) if current.custom => self.notify(format!("Fonts now belong to the theme: \"{}\" now uses {font}", current.name)),
            Ok(()) => self.notify(format!(
                "Fonts now belong to the theme: your {font} is in a new theme, \"{}\". {} is unchanged",
                edited.name, current.name
            )),
        }
    }

    /// Switches to `id` without applying its font, for a theme that is a copy of the one in use:
    /// the user did not pick a new preset, so the font they have stays.
    fn switch_theme_keeping_font(&mut self, id: String) {
        self.change_settings(true, false, |s| s.theme = id);
    }

    /// The active theme; an unknown id (a removed custom theme) falls back to the default.
    pub fn theme(&self) -> &Theme {
        self.themes.active(&self.settings.theme)
    }

    /// The theme to draw: the one being previewed, or else the active one. Everything that
    /// changes or names the chosen theme uses [`State::theme`] instead.
    pub fn shown_theme(&self) -> &Theme {
        match &self.preview {
            Some(preview) => self.themes.active(&preview.id),
            None => self.theme(),
        }
    }

    /// Shows `preview` in place of the chosen theme, or stops previewing with `None`. The
    /// chosen theme itself is never previewed, so its font stays the user's.
    pub fn set_preview(&mut self, preview: Option<ThemePreview>) {
        let preview = preview.filter(|p| p.id != self.settings.theme);
        if preview == self.preview {
            return;
        }
        let font = self.font_family().to_owned();
        self.preview = preview;
        if self.font_family() != font {
            self.fonts_dirty = true;
        }
    }

    /// Stops previewing `id`, if it is the theme being previewed (the pointer may already be on
    /// another swatch).
    pub fn end_preview(&mut self, id: &str) {
        if self.preview.as_ref().is_some_and(|p| p.id == id) {
            self.set_preview(None);
        }
    }

    /// The key sound to play: the chosen pack, or the theme's own when the setting is "theme".
    pub fn sound_pack(&self) -> typhra_core::SoundPack {
        match self.settings.sound {
            typhra_core::SoundPack::Theme => self.theme().sound,
            pack => pack,
        }
    }

    /// Makes the fonts the themes and the font setting name available, the one in use first,
    /// and lets go of the downloaded ones nothing names any more. Run whenever a theme comes
    /// or goes or the font setting changes. Every theme's font is kept so that choosing a theme
    /// shows its font at once.
    pub fn sync_fonts(&mut self) {
        let mut wanted: Vec<String> = self.themes.iter().map(|t| t.font.clone()).collect();
        wanted.push(self.settings.font_family.clone());
        let active = self.font_family().to_owned();
        if self.font_downloads.want(&wanted, &active) {
            self.fonts_dirty = true;
        }
    }

    /// The typeface to use: the active theme's font, which choosing a theme sets and
    /// [`State::set_font`] changes along with the theme.
    pub fn font_family(&self) -> &str {
        match &self.preview {
            Some(preview) if preview.font => &self.themes.active(&preview.id).font,
            _ => &self.settings.font_family,
        }
    }

    /// Whether a test (or a replay of one) is being typed right now. Ambient effects move
    /// only while this holds, so the app still draws nothing at rest.
    pub fn typing_live(&self) -> bool {
        self.screen == Screen::Typing && self.session.phase == Phase::Running
    }

    /// Whether the theme's GPU effects are drawn: always, unless this session paused them.
    pub fn gpu_effects(&self) -> bool {
        !self.gpu_paused
    }

    /// Whether anything animates.
    pub fn moves(&self) -> bool {
        self.settings.motion != typhra_core::Motion::Off
    }

    /// Pauses the theme's GPU effects for this session: the compositor calls it when frames
    /// with GPU effects have been dropping. The theme is not changed, and choosing a theme or
    /// changing its look brings them back.
    pub fn pause_gpu_effects(&mut self) {
        if self.headless || self.gpu_paused {
            return;
        }
        self.gpu_paused = true;
        self.notify("Glow and backgrounds paused for now: frames were dropping. Pick a theme again to bring them back.");
    }

    /// The pace the ghost caret runs at: your best for the kind of test on screen, when the
    /// ghost is on and there is a best to race.
    pub fn ghost_wpm(&self) -> Option<f64> {
        if !self.settings.pace_ghost || !self.settings.mode.ranked() {
            return None;
        }
        let x = &self.settings;
        let key = typhra_core::pb_key_for(x.mode, &x.word_list, x.decorations());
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
        let options = self.settings.decorations();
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

    /// Where the app is now, as a link: the screen, and on the settings screen what they are
    /// searched for.
    pub fn link_now(&self) -> Link {
        Link::of(self.screen, &self.settings_query.text)
    }

    /// Goes where a link (a query string, as the address bar has it) says. The test setup it
    /// names becomes this session's, with a new test, as any change of it makes; what it doesn't
    /// mention stays as it was, and a word list this install doesn't have is left out. Nothing is
    /// saved: someone else's link doesn't replace your own setup for next time (until you change
    /// a setting yourself, which saves them all as they are). Then its screen is shown.
    pub fn open_link(&mut self, query: &str) {
        let link = Link::parse(query);
        if let Some(test) = &link.test {
            let list = test.list.as_ref().and_then(|wanted| self.word_list_names().into_iter().find(|name| name == wanted));
            self.change_settings(false, false, |x| {
                x.set_mode(test.mode);
                if let Some(list) = list {
                    x.word_list = list;
                }
                if let Some(on) = test.punctuation {
                    x.punctuation = on;
                }
                if let Some(on) = test.capitals {
                    x.capitals = on;
                }
                if let Some(on) = test.numbers {
                    x.numbers = on;
                }
            });
        }
        self.go(link.screen);
        if self.screen == Screen::Settings && route::clip_search(&self.settings_query.text) != link.search {
            self.settings_query = TextEdit::new(link.search.as_str());
        }
        // The address bar already shows this, so there is nothing to write, unless it says more
        // or other than the app writes (a test setup, other parameters, a hand-written order):
        // then the entry is rewritten to the plain address of what is on screen.
        let now = self.link_now();
        self.link = (now.query().trim_start_matches('?') == query.trim_start_matches('?')).then_some(now);
    }

    /// Brings the address bar in step with the app. When the app has moved on from it, `write`
    /// gets the new query and whether it is a new history entry (a different screen, so Back
    /// returns to the old one) rather than the current entry rewritten (the same screen with
    /// another search: Back skips the letters typed into it). `write`
    /// returns whether the browser took it; if not, this returns true and the next call tries
    /// again.
    pub fn sync_link(&mut self, write: impl FnOnce(&str, bool) -> bool) -> bool {
        if self.link.as_ref().is_some_and(|link| link.is_of(self.screen, &self.settings_query.text)) {
            return false;
        }
        let now = self.link_now();
        let push = self.link.as_ref().is_some_and(|before| before.screen != now.screen);
        if !write(&now.query(), push) {
            return true;
        }
        self.link = Some(now);
        false
    }

    /// Keeps the settings search within what a link can hold.
    pub fn cap_search(&mut self) {
        if self.settings_query.text.chars().count() > route::MAX_SEARCH {
            let kept: String = self.settings_query.text.chars().take(route::MAX_SEARCH).collect();
            self.settings_query = TextEdit::new(kept);
        }
    }

    /// Records that the icon button `button` (key, name) became, or stopped being, hovered or
    /// focused: `slot` picks which. Turning off clears the slot only if it still holds that
    /// button (another one may already have taken it).
    pub(crate) fn point_at(&mut self, slot: fn(&mut Pointer) -> &mut Option<(String, String)>, button: &(String, String), on: bool) {
        let pointer = &mut self.pointer;
        if on {
            *slot(pointer) = Some(button.clone());
            let plays = pointer.icon_plays.entry(button.0.clone()).or_default();
            *plays = (plays.0.wrapping_add(1), self.clock);
        } else if slot(pointer).as_ref().is_some_and(|(k, _)| *k == button.0) {
            *slot(pointer) = None;
        }
    }

    /// Puts a screen up, remembering the one it replaces. Everything that changes the screen
    /// comes through here, so the view always knows which way the new one enters.
    pub(crate) fn show(&mut self, screen: Screen) {
        if screen != self.screen {
            self.pointer.hovered_link = None;
            self.pointer.focused_link = None;
            self.pointer.hovered = None;
            self.pointer.focused = None;
            self.pointer.bar_tip = None;
            self.set_preview(None);
            if self.screen == Screen::Settings {
                self.settings_query = TextEdit::new("");
            }
            self.came_from = self.screen;
            self.screen = screen;
        }
    }

    /// Changes settings, saves them, and starts a new test when the change affects the words
    /// or the rules (anything else leaves a test in progress alone). Choosing another theme
    /// also sets the font to the one it names: a theme is a preset.
    pub fn update_settings(&mut self, change: impl FnOnce(&mut Settings)) {
        self.change_settings(true, true, change);
    }

    /// [`State::update_settings`], saving the settings or not, and with `theme_sets_font`
    /// whether a new theme brings its font.
    fn change_settings(&mut self, save: bool, theme_sets_font: bool, change: impl FnOnce(&mut Settings)) {
        // Whatever was being previewed, the change is to the chosen theme: show that.
        self.set_preview(None);
        let before = self.settings.clone();
        change(&mut self.settings);
        if theme_sets_font && self.settings.theme != before.theme && self.settings.font_family == before.font_family {
            self.settings.font_family = self.theme().font.clone();
        }
        self.settings = self.settings.clone().sanitized();
        if self.settings == before {
            return;
        }
        if self.settings.font_family != before.font_family {
            self.fonts_dirty = true;
            self.sync_fonts();
        }
        if self.settings.theme != before.theme {
            // Choosing a theme is a decision: it lifts this session's automatic pause.
            self.gpu_paused = false;
            self.color_edit = None;
            self.renaming_theme = false;
        }
        let s = &self.settings;
        let test_changed = s.mode != before.mode
            || s.word_list != before.word_list
            || s.decorations() != before.decorations()
            || s.custom_text != before.custom_text
            || s.weak_keys != before.weak_keys
            || s.session_options() != before.session_options();
        if save && let Err(error) = self.store.save_settings(&self.settings) {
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

    /// Sets a time test's seconds or a words test's count from what the custom-length field
    /// says, and switches to that mode. The error says what the field takes.
    pub fn set_custom_amount(&mut self, amount: Amount, text: &str) -> Result<(), String> {
        let mode = match amount {
            Amount::Time => typhra_core::parse_seconds(text).map(Mode::Time).ok_or_else(|| {
                let (low, high) = typhra_core::TIME_RANGE;
                format!("Write seconds from {low} to {high}, or minutes such as 2m, 1m30s or 1:30.")
            })?,
            Amount::Words => typhra_core::parse_word_count(text).map(Mode::Words).ok_or_else(|| {
                let (low, high) = typhra_core::WORDS_RANGE;
                format!("Write a whole number of words from {low} to {high}.")
            })?,
        };
        self.go(Screen::Typing);
        self.update_settings(|x| x.set_mode(mode));
        Ok(())
    }

    /// Records the finished test and shows its result.
    pub fn complete(&mut self) {
        let Some(result) = self.session.result() else { return };
        let generated = result.mode.generated();
        let record = Record::new(
            result,
            platform::unix_ms(),
            if generated { &self.settings.word_list } else { "" },
            if generated { self.settings.decorations() } else { GenOptions::default() },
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
        let stage = if self.moves() { 0 } else { 2 };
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
    /// without rebuilding the view. The WPM is only worked out again when the test enters a new
    /// whole second, or with `force`.
    pub fn refresh_live(&mut self, force: bool) {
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
        let elapsed = s.elapsed(now);
        let second = (s.phase != Phase::Idle).then(|| elapsed.floor() as u64);
        if force || second != self.wpm_second {
            self.wpm_second = second;
            let wpm = if second.unwrap_or(0) == 0 { 0.0 } else { s.live_wpm(now) };
            self.wpm_text.set(format!("{}", wpm.round() as u64));
        }
    }

    /// Rebuilds the history table's row order for its current sort.
    pub fn resort_table(&mut self) {
        self.table_rows = history_table::sorted_rows(&self.history, self.table.sort());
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
        let imported = self.themes.import(&self.store, json)?;
        self.sync_fonts();
        match imported.saved {
            Err(error) => self.notify(format!("The theme is in use but was not saved: {error}")),
            Ok(()) => match &imported.replaced {
                Some(old) => self.notify(format!("Theme \"{}\" replaced your earlier \"{old}\"", imported.name)),
                None => self.notify(format!("Theme \"{}\" added", imported.name)),
            },
        }
        self.update_settings(|s| s.theme = imported.id);
        Ok(())
    }

    /// Changes one thing about the active theme's look. A built-in theme is never changed:
    /// the first change makes your own copy ("Rune (edited)"), switches to it and changes
    /// that, so the preset is always there to go back to.
    pub fn tweak_theme(&mut self, tweak: Tweak) {
        let current = self.theme().clone();
        // Choosing what is already chosen changes nothing, and makes no copy.
        let Some(edited) = self.themes.tweak(&self.store, &current, tweak) else { return };
        if let Err(error) = edited.saved {
            self.notify(format!("The change is in use but was not saved: {error}"));
        } else if !current.custom {
            self.notify(format!("Your changes are in a copy, \"{}\": {} is unchanged", edited.name, current.name));
        }
        // Changing the look is a decision, like choosing a theme: it lifts the automatic pause.
        self.gpu_paused = false;
        if self.settings.theme != edited.id {
            let editing = self.color_edit;
            self.switch_theme_keeping_font(edited.id);
            self.color_edit = editing;
        }
    }

    /// Uses another font. The theme carries its font, so this is an edit to the theme like any
    /// other: a built-in one stays as it is and the font goes into the user's own copy.
    pub fn set_font(&mut self, family: String) {
        self.tweak_theme(Tweak::Font(family.clone()));
        self.change_settings(true, false, |s| s.font_family = family);
    }

    /// Renames the active theme, which must be the user's own. Its id stays as it is, so the
    /// settings that point at it and the saved document still match.
    pub fn rename_theme(&mut self, name: &str) -> Result<(), String> {
        self.themes.rename(&self.store, &self.settings.theme, name)
    }

    /// Turns the active theme's swatch into a name field, when the theme is the user's own.
    pub fn start_rename(&mut self, tx: &mut Tx) {
        if self.renaming_theme || !self.theme().custom {
            return;
        }
        self.renaming_theme = true;
        self.theme_name = TextEdit::new(self.theme().name.as_str());
        tx.focus_when_shown(keys::THEME_RENAME, true);
    }

    /// Saves what the name field holds. A name that can't be used says why; with `keep` the
    /// field stays open to fix it (Enter), otherwise the old name stays (clicking away).
    pub fn finish_rename(&mut self, keep: bool) {
        if !self.renaming_theme {
            return;
        }
        let name = self.theme_name.text.clone();
        match self.rename_theme(&name) {
            Ok(()) => self.renaming_theme = false,
            Err(error) => {
                self.notify(error);
                self.renaming_theme = keep;
            }
        }
    }

    /// Closes the name field without renaming.
    pub fn cancel_rename(&mut self) {
        self.renaming_theme = false;
    }

    /// The active theme as JSON, as it would be imported: for the user's own themes the saved
    /// document (with any fields this version doesn't read), otherwise every colour and look
    /// setting written out.
    pub fn theme_json(&self) -> String {
        ThemeLibrary::json(&self.store, self.theme())
    }

    /// Copies the active theme's JSON to the clipboard and says whether it worked.
    pub fn copy_theme(&mut self, tx: &mut Tx) {
        let name = self.theme().name.clone();
        tx.copy_then(self.theme_json(), move |s: &mut State, result, _| match result {
            Ok(()) => s.notify(format!("\"{name}\" copied as JSON: paste it into import… on any device")),
            Err(error) => s.notify(format!("The theme was not copied: {error}")),
        });
    }

    /// Removes an imported or edited theme; the default takes over if it was in use.
    pub fn remove_theme(&mut self, id: &str) {
        let Some(removed) = self.themes.remove(&self.store, id) else { return };
        if let Err(error) = removed {
            self.notify(format!("The theme was not removed from storage: {error}"));
        }
        if self.settings.theme == id {
            // The font went with the theme, so the default brings its own.
            self.update_settings(|s| s.theme = typhra_core::config::DEFAULT_THEME.to_owned());
        }
        // A font only this theme named is deleted with it.
        self.sync_fonts();
    }
}
