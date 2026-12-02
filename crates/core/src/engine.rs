//! The test state machine: target words, what was typed against them, the cursor, and the
//! timestamped keystroke log everything else (stats, chart, heatmap, replay) is derived from.

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::config::StopOnError;
use crate::words::Generator;

/// How many extra characters a word accepts past its own length before keys are ignored.
pub const MAX_EXTRA: usize = 12;
/// Time mode keeps at least this many words ahead of the cursor.
const LOOKAHEAD: usize = 80;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum QuoteLen {
    Short,
    Medium,
    Long,
}

impl QuoteLen {
    pub const ALL: [QuoteLen; 3] = [QuoteLen::Short, QuoteLen::Medium, QuoteLen::Long];

    pub fn label(self) -> &'static str {
        match self {
            QuoteLen::Short => "short",
            QuoteLen::Medium => "medium",
            QuoteLen::Long => "long",
        }
    }
}

/// What ends a test.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "lowercase")]
pub enum Mode {
    /// Type for this many seconds; words never run out.
    Time(u32),
    /// Type this many words.
    Words(u32),
    /// Type one quote of this length.
    Quote(QuoteLen),
    /// Free typing with no target text; the typist ends it.
    Zen,
    /// The typist's own pasted text.
    Custom,
}

impl Mode {
    pub const TIMES: [u32; 4] = [15, 30, 60, 120];
    pub const WORD_COUNTS: [u32; 4] = [10, 25, 50, 100];

    /// A stable identifier for personal bests and history filters: `time-30`, `words-25`,
    /// `quote-short`, `zen`, `custom`.
    pub fn key(self) -> String {
        match self {
            Mode::Time(s) => format!("time-{s}"),
            Mode::Words(n) => format!("words-{n}"),
            Mode::Quote(len) => format!("quote-{}", len.label()),
            Mode::Zen => "zen".to_owned(),
            Mode::Custom => "custom".to_owned(),
        }
    }

    /// What people read: `time 30`, `words 25`, `quote short`.
    pub fn label(self) -> String {
        self.key().replace('-', " ")
    }

    /// The family without its parameter: `time`, `words`, `quote`, `zen`, `custom`.
    pub fn family(self) -> &'static str {
        match self {
            Mode::Time(_) => "time",
            Mode::Words(_) => "words",
            Mode::Quote(_) => "quote",
            Mode::Zen => "zen",
            Mode::Custom => "custom",
        }
    }

    /// Whether the words are made by the generator, so punctuation, capitals and numbers apply.
    /// A quote or a custom text is typed exactly as written, and zen has no text at all.
    pub fn generated(self) -> bool {
        matches!(self, Mode::Time(_) | Mode::Words(_))
    }

    /// Whether a personal best in this mode means anything. Zen has no target and a custom
    /// text is whatever was pasted, so neither is comparable from one run to the next.
    pub fn ranked(self) -> bool {
        matches!(self, Mode::Time(_) | Mode::Words(_) | Mode::Quote(_))
    }
}

impl Default for Mode {
    fn default() -> Self {
        Mode::Time(30)
    }
}

/// A target word.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Word {
    pub chars: Vec<char>,
}

impl Word {
    pub fn new(text: &str) -> Self {
        Word { chars: text.chars().collect() }
    }

    pub fn text(&self) -> String {
        self.chars.iter().collect()
    }

    pub fn len(&self) -> usize {
        self.chars.len()
    }

    pub fn is_empty(&self) -> bool {
        self.chars.is_empty()
    }
}

/// Where the next character goes: a word and a position in what was typed for it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cursor {
    pub word: usize,
    pub ch: usize,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    /// Nothing typed yet; the clock has not started.
    #[default]
    Idle,
    Running,
    Finished,
}

/// How one character cell of a word should be shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CharState {
    /// Not reached yet.
    Untyped,
    Correct,
    /// A wrong character typed over a target character.
    Incorrect,
    /// Typed past the end of the word.
    Extra,
    /// A target character left untyped in a word the typist has moved past.
    Missed,
}

/// One cell of a word: the character to draw and its state. Incorrect cells keep the target
/// character (what should have been typed); extra cells show what was typed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CharCell {
    pub ch: char,
    pub state: CharState,
}

/// A key the engine acts on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    Char(char),
    Space,
    Backspace,
    /// Ctrl/Option + Backspace: delete back to the start of the word.
    WordBackspace,
}

// A keystroke log holds thousands of keys and is the bulk of a stored result, so a key is one
// character on the wire: itself, a space, or the control codes a terminal uses for the two
// deletes (BS and ETB, Ctrl-W).
const BACKSPACE: char = '\u{8}';
const WORD_BACKSPACE: char = '\u{17}';

impl Serialize for Key {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_char(match *self {
            Key::Char(c) => c,
            Key::Space => ' ',
            Key::Backspace => BACKSPACE,
            Key::WordBackspace => WORD_BACKSPACE,
        })
    }
}

impl<'de> Deserialize<'de> for Key {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(match char::deserialize(d)? {
            ' ' => Key::Space,
            BACKSPACE => Key::Backspace,
            WORD_BACKSPACE => Key::WordBackspace,
            c => Key::Char(c),
        })
    }
}

/// One entry of the keystroke log.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Keystroke {
    /// Milliseconds since the first keystroke of the test.
    #[serde(rename = "t")]
    pub t_ms: u32,
    #[serde(rename = "k")]
    pub key: Key,
    /// The character the target wanted here (`' '` at a word's end, `None` past it or for a
    /// delete). The heatmap reads this to charge a miss to the key that was *meant*.
    #[serde(rename = "e", default, skip_serializing_if = "Option::is_none")]
    pub expected: Option<char>,
    /// Whether the key matched the target. Deletes are neither and are stored as `false`.
    #[serde(rename = "ok")]
    pub correct: bool,
}

/// Rules that change how keys are accepted.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SessionOptions {
    /// Space on a word with nothing typed advances past it (every character missed).
    /// Off, the default, a word can't be skipped whole.
    pub allow_skip: bool,
    pub stop_on_error: StopOnError,
    /// Confidence mode: backspace does nothing.
    pub no_backspace: bool,
}

impl Default for SessionOptions {
    fn default() -> Self {
        SessionOptions { allow_skip: false, stop_on_error: StopOnError::Off, no_backspace: false }
    }
}

/// One typing test, from the first key to the result.
#[derive(Clone, Debug)]
pub struct TestSession {
    pub mode: Mode,
    /// Target words. Zen has no target, so there this mirrors `input`.
    pub words: Vec<Word>,
    /// What was typed for each word; always as long as `words`.
    pub input: Vec<Vec<char>>,
    pub cursor: Cursor,
    /// Every key that changed (or tried to change) the text, timestamped.
    pub events: Vec<Keystroke>,
    /// Seconds on the caller's clock when the first key landed.
    pub started_at: Option<f64>,
    pub finished_at: Option<f64>,
    pub phase: Phase,
    pub options: SessionOptions,
    generator: Option<Generator>,
    /// The last word was submitted with a space, so what it left untyped is missed. The
    /// cursor stays on that word: it never points past `words`.
    last_submitted: bool,
}

impl TestSession {
    /// A time test of `secs` seconds over an endless stream of generated words.
    pub fn timed(secs: u32, mut generator: Generator, options: SessionOptions) -> Self {
        let words: Vec<Word> = (0..LOOKAHEAD + 20).map(|_| Word::new(&generator.next_word())).collect();
        Self::with(Mode::Time(secs.max(1)), words, Some(generator), options)
    }

    /// A test of exactly `count` generated words.
    pub fn words(count: u32, mut generator: Generator, options: SessionOptions) -> Self {
        let count = count.max(1);
        let words = (0..count).map(|_| Word::new(&generator.next_word())).collect();
        Self::with(Mode::Words(count), words, None, options)
    }

    /// A test over fixed text (a quote, or pasted custom text), split on whitespace.
    /// Empty text gives a single empty test that finishes on the first space.
    pub fn text(mode: Mode, text: &str, options: SessionOptions) -> Self {
        let mut words: Vec<Word> = text.split_whitespace().map(Word::new).collect();
        if words.is_empty() {
            words.push(Word::new(""));
        }
        Self::with(mode, words, None, options)
    }

    /// Free typing with no target; ends with [`TestSession::finish`].
    pub fn zen(options: SessionOptions) -> Self {
        Self::with(Mode::Zen, vec![Word::new("")], None, options)
    }

    fn with(mode: Mode, words: Vec<Word>, generator: Option<Generator>, options: SessionOptions) -> Self {
        let input = vec![Vec::new(); words.len()];
        TestSession {
            mode,
            words,
            input,
            cursor: Cursor::default(),
            events: Vec::new(),
            started_at: None,
            finished_at: None,
            phase: Phase::Idle,
            options,
            generator,
            last_submitted: false,
        }
    }

    /// The same target and rules with nothing typed: what the log replays onto.
    pub(crate) fn blank(&self) -> TestSession {
        let words = if self.mode == Mode::Zen { vec![Word::new("")] } else { self.words.clone() };
        Self::with(self.mode, words, None, self.options)
    }

    pub fn is_zen(&self) -> bool {
        self.mode == Mode::Zen
    }

    /// Whether the test ends when its words run out (everything but time and zen).
    pub fn finite(&self) -> bool {
        !matches!(self.mode, Mode::Time(_) | Mode::Zen)
    }

    /// How many words the typist has moved past with a space.
    pub fn submitted(&self) -> usize {
        self.cursor.word + usize::from(self.last_submitted)
    }

    /// The time limit, in time mode.
    pub fn limit(&self) -> Option<f64> {
        match self.mode {
            Mode::Time(secs) => Some(f64::from(secs)),
            _ => None,
        }
    }

    /// Seconds since the first key, frozen once the test finishes; 0 before it starts.
    pub fn elapsed(&self, now: f64) -> f64 {
        let Some(start) = self.started_at else { return 0.0 };
        let end = self.finished_at.unwrap_or(now);
        let elapsed = (end - start).max(0.0);
        match self.limit() {
            Some(limit) => elapsed.min(limit),
            None => elapsed,
        }
    }

    /// Seconds left, in time mode.
    pub fn remaining(&self, now: f64) -> Option<f64> {
        self.limit().map(|limit| (limit - self.elapsed(now)).max(0.0))
    }

    /// Whether what was typed for word `i` matches it exactly.
    pub fn word_correct(&self, i: usize) -> bool {
        self.input[i] == self.words[i].chars
    }

    /// Whether what was typed for word `i` so far is a prefix of it.
    pub fn word_on_track(&self, i: usize) -> bool {
        self.words[i].chars.starts_with(&self.input[i])
    }

    /// The character the target wants next: `Some(' ')` at the end of a word, `None` in zen.
    pub fn expected(&self) -> Option<char> {
        if self.is_zen() || self.phase == Phase::Finished {
            return None;
        }
        let word = &self.words[self.cursor.word];
        Some(word.chars.get(self.cursor.ch).copied().unwrap_or(' '))
    }

    /// The cells of word `i`, in drawing order: its own characters, then any extras typed.
    pub fn char_states(&self, i: usize) -> impl Iterator<Item = CharCell> + '_ {
        let target = &self.words[i].chars;
        let typed = &self.input[i];
        let passed = i < self.submitted();
        (0..target.len().max(typed.len())).map(move |j| match (target.get(j), typed.get(j)) {
            (Some(&t), Some(&c)) => CharCell { ch: t, state: if t == c { CharState::Correct } else { CharState::Incorrect } },
            (Some(&t), None) => CharCell { ch: t, state: if passed { CharState::Missed } else { CharState::Untyped } },
            (None, Some(&c)) => CharCell { ch: c, state: CharState::Extra },
            (None, None) => unreachable!("j is below one of the two lengths"),
        })
    }

    /// Whether word `i` has any wrong, extra or missed character: what underlines a word.
    pub fn word_has_error(&self, i: usize) -> bool {
        self.char_states(i).any(|c| matches!(c.state, CharState::Incorrect | CharState::Extra | CharState::Missed))
    }

    /// Starts the clock on the first key, and ends a time test whose limit has passed.
    /// Returns false when the key arrived too late to count.
    fn begin(&mut self, at: f64) -> bool {
        match self.phase {
            Phase::Finished => false,
            Phase::Idle => {
                self.started_at = Some(at);
                self.phase = Phase::Running;
                true
            }
            Phase::Running => !self.tick(at),
        }
    }

    fn stamp(&self, at: f64) -> u32 {
        let start = self.started_at.unwrap_or(at);
        let ms = ((at - start).max(0.0) * 1000.0).round();
        // A clock that steps backwards must not reorder the log.
        let floor = self.events.last().map_or(0, |e| e.t_ms);
        (ms.min(f64::from(u32::MAX)) as u32).max(floor)
    }

    fn log(&mut self, at: f64, key: Key, expected: Option<char>, correct: bool) {
        let t_ms = self.stamp(at);
        self.events.push(Keystroke { t_ms, key, expected, correct });
    }

    /// A typed character. A space goes to [`TestSession::on_space`].
    pub fn on_char(&mut self, c: char, at: f64) {
        if c == ' ' {
            return self.on_space(at);
        }
        if c.is_control() || !self.begin(at) {
            return;
        }
        let w = self.cursor.word;
        if self.is_zen() {
            self.words[w].chars.push(c);
            self.input[w].push(c);
            self.cursor.ch += 1;
            self.log(at, Key::Char(c), Some(c), true);
            return;
        }
        let target = self.words[w].chars.get(self.cursor.ch).copied();
        let correct = target == Some(c);
        if target.is_none() && self.input[w].len() >= self.words[w].len() + MAX_EXTRA {
            return;
        }
        // A wrong key always counts against accuracy, even when a rule keeps it off the page.
        self.log(at, Key::Char(c), target, correct);
        if !correct && self.options.stop_on_error == StopOnError::Letter {
            return;
        }
        self.input[w].push(c);
        self.cursor.ch += 1;
        if self.finite() && w + 1 == self.words.len() && self.word_correct(w) {
            self.end(at);
        }
    }

    /// Space: finish the current word and move to the next.
    pub fn on_space(&mut self, at: f64) {
        let w = self.cursor.word;
        if self.phase != Phase::Finished && self.input[w].is_empty() && (self.is_zen() || !self.options.allow_skip) {
            // Nothing typed for this word and skipping is off: the space is not a keystroke,
            // and a leading one does not start the clock.
            self.tick(at);
            return;
        }
        if !self.begin(at) {
            return;
        }
        if self.is_zen() {
            self.log(at, Key::Space, Some(' '), true);
            self.words.push(Word::new(""));
            self.input.push(Vec::new());
            self.cursor = Cursor { word: w + 1, ch: 0 };
            return;
        }
        let correct = self.word_correct(w);
        let expected = self.words[w].chars.get(self.cursor.ch).copied().unwrap_or(' ');
        self.log(at, Key::Space, Some(expected), correct);
        if !correct && self.options.stop_on_error != StopOnError::Off {
            return;
        }
        if self.finite() && w + 1 == self.words.len() {
            self.last_submitted = true;
            return self.end(at);
        }
        self.cursor = Cursor { word: w + 1, ch: 0 };
        self.top_up();
    }

    /// Backspace. `word_level` (Ctrl/Option held) deletes back to the start of the word.
    /// At the start of a word it steps back into the previous one, but only if that word
    /// is wrong: a correct word is locked in.
    pub fn on_backspace(&mut self, word_level: bool, at: f64) {
        if self.phase != Phase::Running || self.options.no_backspace || self.tick(at) {
            return;
        }
        let w = self.cursor.word;
        let key = if word_level { Key::WordBackspace } else { Key::Backspace };
        if self.cursor.ch == 0 {
            if w == 0 || (self.word_correct(w - 1) && !self.is_zen()) {
                return;
            }
            if self.is_zen() {
                self.words.pop();
                self.input.pop();
            }
            self.cursor = Cursor { word: w - 1, ch: self.input[w - 1].len() };
            self.log(at, key, None, false);
            if word_level {
                self.clear_word(w - 1);
            }
            return;
        }
        self.log(at, key, None, false);
        if word_level {
            self.clear_word(w);
        } else {
            self.input[w].pop();
            if self.is_zen() {
                self.words[w].chars.pop();
            }
            self.cursor.ch -= 1;
        }
    }

    fn clear_word(&mut self, w: usize) {
        self.input[w].clear();
        if self.is_zen() {
            self.words[w].chars.clear();
        }
        self.cursor.ch = 0;
    }

    /// Applies a logged key at `at`, as the matching `on_*` call would.
    pub fn apply(&mut self, key: Key, at: f64) {
        match key {
            Key::Char(c) => self.on_char(c, at),
            Key::Space => self.on_space(at),
            Key::Backspace => self.on_backspace(false, at),
            Key::WordBackspace => self.on_backspace(true, at),
        }
    }

    /// Ends a time test once its limit has passed. Returns whether the test is finished.
    /// The end is computed from timestamps, so a throttled browser tab that ticks late still
    /// records exactly the limit.
    pub fn tick(&mut self, now: f64) -> bool {
        if self.phase == Phase::Running
            && let (Some(limit), Some(start)) = (self.limit(), self.started_at)
            && now - start >= limit
        {
            self.end(start + limit);
        }
        self.phase == Phase::Finished
    }

    /// Ends the test now: how a zen test stops, and how any running test can be cut short.
    pub fn finish(&mut self, at: f64) {
        if self.phase == Phase::Running && !self.tick(at) {
            self.end(at);
        }
    }

    fn end(&mut self, at: f64) {
        self.finished_at = Some(at.max(self.started_at.unwrap_or(at)));
        self.phase = Phase::Finished;
    }

    fn top_up(&mut self) {
        let Some(generator) = self.generator.as_mut() else { return };
        while self.words.len() < self.cursor.word + LOOKAHEAD {
            self.words.push(Word::new(&generator.next_word()));
            self.input.push(Vec::new());
        }
    }

    /// How far through the test the typist is, `0.0..=1.0`: time used in time mode, words
    /// done otherwise. Zen has no end to be a fraction of.
    pub fn progress(&self, now: f64) -> f64 {
        match self.mode {
            Mode::Time(_) => self.limit().map_or(0.0, |limit| self.elapsed(now) / limit),
            Mode::Zen => 0.0,
            _ => (self.cursor.word as f64 / self.words.len() as f64).min(1.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::words::{GenOptions, Generator, WordList};

    fn fixed(text: &str) -> TestSession {
        TestSession::text(Mode::Custom, text, SessionOptions::default())
    }

    fn type_str(s: &mut TestSession, text: &str, at: &mut f64) {
        for c in text.chars() {
            *at += 0.1;
            s.on_char(c, *at);
        }
    }

    fn states(s: &TestSession, i: usize) -> Vec<CharState> {
        s.char_states(i).map(|c| c.state).collect()
    }

    #[test]
    fn the_clock_starts_on_the_first_key() {
        let mut s = fixed("hi there");
        assert_eq!(s.phase, Phase::Idle);
        assert_eq!(s.elapsed(100.0), 0.0);
        s.on_char('h', 5.0);
        assert_eq!(s.phase, Phase::Running);
        assert_eq!(s.started_at, Some(5.0));
        assert!((s.elapsed(7.5) - 2.5).abs() < 1e-9);
    }

    #[test]
    fn correct_and_incorrect_characters_are_tracked_per_cell() {
        let mut s = fixed("cat dog");
        let mut at = 0.0;
        type_str(&mut s, "cxt", &mut at);
        assert_eq!(states(&s, 0), [CharState::Correct, CharState::Incorrect, CharState::Correct]);
        // The incorrect cell keeps the character that should have been typed.
        assert_eq!(s.char_states(0).nth(1).unwrap().ch, 'a');
        assert_eq!(states(&s, 1), [CharState::Untyped; 3]);
    }

    #[test]
    fn extra_characters_show_what_was_typed_and_stop_at_the_cap() {
        let mut s = fixed("ab cd");
        let mut at = 0.0;
        type_str(&mut s, "abxy", &mut at);
        let cells: Vec<CharCell> = s.char_states(0).collect();
        assert_eq!(cells[2], CharCell { ch: 'x', state: CharState::Extra });
        assert_eq!(cells[3], CharCell { ch: 'y', state: CharState::Extra });
        type_str(&mut s, &"z".repeat(40), &mut at);
        assert_eq!(s.input[0].len(), 2 + MAX_EXTRA);
    }

    #[test]
    fn space_advances_and_marks_what_was_left_as_missed() {
        let mut s = fixed("hello world");
        let mut at = 0.0;
        type_str(&mut s, "he ", &mut at);
        assert_eq!(s.cursor, Cursor { word: 1, ch: 0 });
        assert_eq!(states(&s, 0), [CharState::Correct, CharState::Correct, CharState::Missed, CharState::Missed, CharState::Missed]);
        assert!(s.word_has_error(0));
    }

    #[test]
    fn a_word_cannot_be_skipped_whole_unless_allowed() {
        let mut s = fixed("one two");
        s.on_space(1.0);
        assert_eq!(s.cursor.word, 0);
        assert_eq!(s.phase, Phase::Idle, "a refused space doesn't start the clock");
        s.on_char('o', 2.0);
        s.on_space(2.1);
        s.on_space(2.2);
        assert_eq!(s.cursor.word, 1, "the second space has nothing typed before it");

        let mut skip = TestSession::text(Mode::Custom, "one two", SessionOptions { allow_skip: true, ..Default::default() });
        skip.on_space(1.0);
        assert_eq!(skip.cursor.word, 1);
        assert_eq!(states(&skip, 0), [CharState::Missed; 3]);
    }

    #[test]
    fn backspace_deletes_a_character_and_word_backspace_the_word() {
        let mut s = fixed("hello world");
        let mut at = 0.0;
        type_str(&mut s, "hel", &mut at);
        s.on_backspace(false, 1.0);
        assert_eq!(s.input[0], ['h', 'e']);
        assert_eq!(s.cursor.ch, 2);
        s.on_backspace(true, 1.1);
        assert!(s.input[0].is_empty());
        assert_eq!(s.cursor, Cursor::default());
        // Nothing left to delete: no event, no panic.
        let logged = s.events.len();
        s.on_backspace(false, 1.2);
        assert_eq!(s.events.len(), logged);
    }

    #[test]
    fn backspace_steps_back_only_into_a_wrong_word() {
        let mut s = fixed("ab cd ef");
        let mut at = 0.0;
        type_str(&mut s, "ab ", &mut at);
        s.on_backspace(false, 1.0);
        assert_eq!(s.cursor, Cursor { word: 1, ch: 0 }, "a correct word is locked in");
        type_str(&mut s, "cx ", &mut at);
        s.on_backspace(false, 2.0);
        assert_eq!(s.cursor, Cursor { word: 1, ch: 2 }, "a wrong word can be fixed");
        s.on_backspace(false, 2.1);
        s.on_char('d', 2.2);
        assert!(s.word_correct(1));
    }

    #[test]
    fn word_backspace_at_a_word_start_clears_the_previous_wrong_word() {
        let mut s = fixed("ab cd");
        let mut at = 0.0;
        type_str(&mut s, "ax ", &mut at);
        s.on_backspace(true, 1.0);
        assert_eq!(s.cursor, Cursor::default());
        assert!(s.input[0].is_empty());
    }

    #[test]
    fn a_words_test_finishes_on_the_last_correct_character() {
        let mut s = fixed("go on");
        let mut at = 0.0;
        type_str(&mut s, "go on", &mut at);
        assert_eq!(s.phase, Phase::Finished);
        assert!((s.finished_at.unwrap() - 0.5).abs() < 1e-9);
        // Keys after the end change nothing.
        let logged = s.events.len();
        s.on_char('x', 9.0);
        s.on_space(9.1);
        s.on_backspace(false, 9.2);
        assert_eq!(s.events.len(), logged);
    }

    #[test]
    fn a_words_test_with_a_wrong_last_word_finishes_on_space() {
        let mut s = fixed("go on");
        let mut at = 0.0;
        type_str(&mut s, "go ox", &mut at);
        assert_eq!(s.phase, Phase::Running);
        s.on_space(1.0);
        assert_eq!(s.phase, Phase::Finished);
    }

    #[test]
    fn a_short_last_word_reads_as_missed_once_the_test_ends() {
        let mut s = fixed("go home");
        let mut at = 0.0;
        type_str(&mut s, "go ho ", &mut at);
        assert_eq!(s.phase, Phase::Finished);
        assert_eq!(states(&s, 1), [CharState::Correct, CharState::Correct, CharState::Missed, CharState::Missed]);
    }

    fn generator() -> Generator {
        Generator::new(WordList::english_200(), GenOptions::default(), 1)
    }

    #[test]
    fn a_time_test_ends_exactly_at_its_limit_however_late_the_tick() {
        let mut s = TestSession::timed(15, generator(), SessionOptions::default());
        s.on_char('a', 100.0);
        assert!(!s.tick(114.9));
        assert!(s.tick(131.0), "a throttled tab ticks late");
        assert_eq!(s.finished_at, Some(115.0));
        assert_eq!(s.elapsed(500.0), 15.0);
        assert_eq!(s.remaining(500.0), Some(0.0));
    }

    #[test]
    fn a_key_after_the_limit_ends_the_test_and_does_not_count() {
        let mut s = TestSession::timed(15, generator(), SessionOptions::default());
        s.on_char('a', 0.0);
        s.on_char('b', 15.5);
        assert_eq!(s.phase, Phase::Finished);
        assert_eq!(s.events.len(), 1);
        assert_eq!(s.finished_at, Some(15.0));
    }

    #[test]
    fn time_mode_never_runs_out_of_words() {
        let mut s = TestSession::timed(120, generator(), SessionOptions { allow_skip: true, ..Default::default() });
        let mut at = 0.0;
        for _ in 0..500 {
            at += 0.01;
            s.on_char('x', at);
            at += 0.01;
            s.on_space(at);
        }
        assert_eq!(s.cursor.word, 500);
        assert!(s.words.len() >= 500 + LOOKAHEAD);
        assert_eq!(s.words.len(), s.input.len());
    }

    #[test]
    fn words_mode_generates_exactly_the_count() {
        let s = TestSession::words(25, generator(), SessionOptions::default());
        assert_eq!(s.words.len(), 25);
        assert_eq!(s.mode, Mode::Words(25));
    }

    #[test]
    fn zen_accepts_anything_and_ends_when_told() {
        let mut s = TestSession::zen(SessionOptions::default());
        let mut at = 0.0;
        type_str(&mut s, "free typing here", &mut at);
        assert_eq!(s.cursor.word, 2);
        assert_eq!(s.words[0].text(), "free");
        assert!(s.events.iter().all(|e| e.correct));
        s.on_backspace(true, 2.0);
        assert!(s.input[2].is_empty());
        s.on_backspace(false, 2.1);
        assert_eq!(s.cursor, Cursor { word: 1, ch: 6 }, "zen steps back into any word");
        assert_eq!(s.words.len(), 2);
        s.finish(3.0);
        assert_eq!(s.phase, Phase::Finished);
    }

    #[test]
    fn stop_on_error_letter_keeps_a_wrong_key_off_the_page_but_counts_it() {
        let options = SessionOptions { stop_on_error: StopOnError::Letter, ..Default::default() };
        let mut s = TestSession::text(Mode::Custom, "ab cd", options);
        s.on_char('x', 0.0);
        assert!(s.input[0].is_empty());
        assert_eq!(s.events.len(), 1);
        assert!(!s.events[0].correct);
        s.on_char('a', 0.1);
        assert_eq!(s.input[0], ['a']);
    }

    #[test]
    fn stop_on_error_word_holds_the_cursor_until_the_word_is_right() {
        let options = SessionOptions { stop_on_error: StopOnError::Word, ..Default::default() };
        let mut s = TestSession::text(Mode::Custom, "ab cd", options);
        let mut at = 0.0;
        type_str(&mut s, "ax ", &mut at);
        assert_eq!(s.cursor.word, 0);
        s.on_backspace(false, 1.0);
        type_str(&mut s, "b ", &mut at);
        assert_eq!(s.cursor.word, 1);
    }

    #[test]
    fn confidence_mode_ignores_backspace() {
        let options = SessionOptions { no_backspace: true, ..Default::default() };
        let mut s = TestSession::text(Mode::Custom, "ab cd", options);
        s.on_char('x', 0.0);
        s.on_backspace(false, 0.1);
        assert_eq!(s.input[0], ['x']);
    }

    #[test]
    fn the_log_records_expected_characters_and_timestamps() {
        let mut s = fixed("ab cd");
        s.on_char('a', 10.0);
        s.on_char('x', 10.25);
        s.on_space(10.5);
        let e = &s.events;
        assert_eq!((e[0].t_ms, e[0].key, e[0].expected, e[0].correct), (0, Key::Char('a'), Some('a'), true));
        assert_eq!((e[1].t_ms, e[1].key, e[1].expected, e[1].correct), (250, Key::Char('x'), Some('b'), false));
        assert_eq!((e[2].t_ms, e[2].key, e[2].expected, e[2].correct), (500, Key::Space, Some(' '), false));
    }

    #[test]
    fn a_clock_that_steps_back_cannot_reorder_the_log() {
        let mut s = fixed("abc def");
        s.on_char('a', 10.0);
        s.on_char('b', 10.5);
        s.on_char('c', 10.2);
        assert!(s.events.windows(2).all(|w| w[0].t_ms <= w[1].t_ms));
    }

    #[test]
    fn keys_serialize_as_one_character() {
        let stroke = Keystroke { t_ms: 12, key: Key::WordBackspace, expected: None, correct: false };
        let json = serde_json::to_string(&stroke).unwrap();
        assert_eq!(json, r#"{"t":12,"k":"\u0017","ok":false}"#);
        assert_eq!(serde_json::from_str::<Keystroke>(&json).unwrap(), stroke);
        for key in [Key::Char('é'), Key::Space, Key::Backspace] {
            let round: Key = serde_json::from_str(&serde_json::to_string(&key).unwrap()).unwrap();
            assert_eq!(round, key);
        }
    }

    #[test]
    fn expected_names_the_next_character_or_a_space() {
        let mut s = fixed("ab cd");
        assert_eq!(s.expected(), Some('a'));
        s.on_char('a', 0.0);
        s.on_char('b', 0.1);
        assert_eq!(s.expected(), Some(' '));
        s.on_space(0.2);
        assert_eq!(s.expected(), Some('c'));
    }

    #[test]
    fn mode_keys_are_stable() {
        assert_eq!(Mode::Time(30).key(), "time-30");
        assert_eq!(Mode::Words(25).key(), "words-25");
        assert_eq!(Mode::Quote(QuoteLen::Short).key(), "quote-short");
        assert_eq!(Mode::Zen.key(), "zen");
        assert!(Mode::Time(15).ranked() && !Mode::Zen.ranked() && !Mode::Custom.ranked());
        let json = serde_json::to_string(&Mode::Time(60)).unwrap();
        assert_eq!(json, r#"{"kind":"time","value":60}"#);
        assert_eq!(serde_json::from_str::<Mode>(r#"{"kind":"zen"}"#).unwrap(), Mode::Zen);
    }
}
