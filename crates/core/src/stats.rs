//! WPM, raw WPM, accuracy and consistency, using the de-facto standard of five characters to
//! a word. Everything here is derived from a [`TestSession`]'s final state and keystroke log,
//! so a stored result can be recomputed (or checked) from its log alone.

use serde::{Deserialize, Serialize};

use crate::engine::{CharState, Key, Keystroke, Mode, Phase, TestSession};

/// Characters to a "word" when turning characters into words per minute.
pub const CHARS_PER_WORD: f64 = 5.0;

/// How the characters of the test ended up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CharCounts {
    pub correct: u32,
    pub incorrect: u32,
    pub extra: u32,
    pub missed: u32,
}

/// Everything the formulas need, counted from the text as it stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    pub chars: CharCounts,
    /// Characters of words typed exactly right, plus the current word while it is still a
    /// correct prefix (so the last, unfinished word of a time test counts).
    pub correct_word_chars: u32,
    /// Spaces that followed a correct word.
    pub correct_spaces: u32,
    /// Every space that advanced a word.
    pub spaces: u32,
}

impl Tally {
    /// What WPM counts: correct characters in correct words, and the spaces after them.
    pub fn net_chars(&self) -> u32 {
        self.correct_word_chars + self.correct_spaces
    }

    /// What raw WPM counts: everything typed and still on the page, right or wrong.
    pub fn raw_chars(&self) -> u32 {
        self.chars.correct + self.chars.incorrect + self.chars.extra + self.spaces
    }
}

/// Counts the session's text as it stands now.
pub fn tally(s: &TestSession) -> Tally {
    let mut t = Tally::default();
    let submitted = s.submitted();
    for i in 0..=s.cursor.word.min(s.words.len() - 1) {
        for cell in s.char_states(i) {
            match cell.state {
                CharState::Correct => t.chars.correct += 1,
                CharState::Incorrect => t.chars.incorrect += 1,
                CharState::Extra => t.chars.extra += 1,
                CharState::Missed => t.chars.missed += 1,
                CharState::Untyped => {}
            }
        }
        if i < submitted {
            if s.word_correct(i) {
                t.correct_word_chars += s.words[i].len() as u32;
            }
        } else if s.word_on_track(i) {
            t.correct_word_chars += s.input[i].len() as u32;
        }
    }
    t.spaces = s.cursor.word as u32;
    t.correct_spaces = (0..s.cursor.word).filter(|&i| s.word_correct(i)).count() as u32;
    t
}

/// Words per minute for `chars` characters typed over `secs` seconds; 0 before any time has passed.
pub fn wpm_for(chars: u32, secs: f64) -> f64 {
    if secs > 0.0 { f64::from(chars) / CHARS_PER_WORD / (secs / 60.0) } else { 0.0 }
}

/// Correct keystrokes over all keystrokes, as a percentage. A mistake that was later fixed
/// still counts as a mistake; deletes are not keystrokes. With nothing typed it is 100.
pub fn accuracy(events: &[Keystroke]) -> f64 {
    let (mut correct, mut total) = (0u32, 0u32);
    for e in events {
        if matches!(e.key, Key::Char(_) | Key::Space) {
            total += 1;
            correct += u32::from(e.correct);
        }
    }
    if total == 0 { 100.0 } else { 100.0 * f64::from(correct) / f64::from(total) }
}

/// How even the typing speed was, 0–100: the coefficient of variation of per-second raw
/// WPM, mapped so that perfectly even typing is 100 and wildly uneven typing tends to 0.
/// The mapping is the one Monkeytype uses ("kogasa"): `100 * (1 - tanh(cv + cv³/3 + cv⁵/5))`.
pub fn consistency(per_second_raw: &[f64]) -> f64 {
    if per_second_raw.is_empty() {
        return 0.0;
    }
    let n = per_second_raw.len() as f64;
    let mean = per_second_raw.iter().sum::<f64>() / n;
    if mean <= 0.0 {
        return 0.0;
    }
    let variance = per_second_raw.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / n;
    let cv = variance.sqrt() / mean;
    let mapped = 100.0 * (1.0 - (cv + cv.powi(3) / 3.0 + cv.powi(5) / 5.0).tanh());
    mapped.clamp(0.0, 100.0)
}

/// One point of the results chart.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sample {
    /// Seconds into the test this sample closes at.
    pub t: f64,
    /// WPM for the whole test up to `t`.
    pub wpm: f64,
    /// Raw WPM for just the slice ending at `t` (one second, except possibly the last).
    pub raw: f64,
    /// Wrong keys pressed in the slice.
    pub errors: u32,
}

/// A finished test.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TestResult {
    pub mode: Mode,
    pub wpm: f64,
    pub raw_wpm: f64,
    /// 0–100.
    pub accuracy: f64,
    /// 0–100.
    pub consistency: f64,
    pub chars: CharCounts,
    /// Seconds from the first key to the end.
    pub duration: f64,
    pub samples: Vec<Sample>,
    /// The target text that was reached, words joined by single spaces. With `keystrokes`
    /// it is enough to replay the test.
    pub text: String,
    pub keystrokes: Vec<Keystroke>,
}

/// One word of a finished test, for the results screen's word chart.
#[derive(Clone, Debug, PartialEq)]
pub struct WordSpan {
    pub word: String,
    /// Seconds spent on the word and the space after it, corrections included.
    pub secs: f64,
    /// Estimated words a minute, with short bursts smoothed towards the usual pace.
    pub wpm: f64,
    /// Wrong keys pressed while on the word.
    pub mistakes: u32,
}

impl TestResult {
    /// The run word by word, rebuilt by replaying the keystroke log under the rules the test
    /// ran with. Each key's time since the key before it is charged to the word the cursor
    /// was on. Empty when the log was not kept.
    pub fn word_spans(&self, options: crate::SessionOptions) -> Vec<WordSpan> {
        let mut session = match self.mode {
            Mode::Zen => TestSession::zen(options),
            mode => TestSession::text(mode, &self.text, options),
        };
        // Per word: seconds, keys that typed something, wrong keys.
        let mut per: Vec<(f64, u32, u32)> = Vec::new();
        let mut before = 0.0;
        for stroke in &self.keystrokes {
            let at = f64::from(stroke.t_ms) / 1000.0;
            let w = session.cursor.word;
            if per.len() <= w {
                per.resize(w + 1, (0.0, 0, 0));
            }
            per[w].0 += (at - before).max(0.0);
            if matches!(stroke.key, crate::Key::Char(_) | crate::Key::Space) {
                per[w].1 += 1;
                per[w].2 += u32::from(!stroke.correct);
            }
            before = at;
            session.apply(stroke.key, at);
        }
        // A single quick space can dominate a short word. Use the median gap as a
        // reference so a long pause elsewhere cannot drag the whole chart down.
        let mut gaps: Vec<_> =
            self.keystrokes.windows(2).map(|pair| pair[1].t_ms.saturating_sub(pair[0].t_ms)).filter(|&ms| ms > 0).collect();
        let middle = gaps.len() / 2;
        let typical = if gaps.is_empty() { 0.0 } else { f64::from(*gaps.select_nth_unstable(middle).1) / 1000.0 };
        let mut spans = Vec::new();
        for (w, (secs, keys, mistakes)) in per.into_iter().enumerate() {
            if secs <= 0.0 || keys == 0 || w >= session.words.len() {
                continue;
            }
            // Zen has no target: the word is what was typed.
            let word: String =
                if self.mode == Mode::Zen { session.char_states(w).map(|cell| cell.ch).collect() } else { session.words[w].text() };
            // The word and its space, or fewer when the test ended part-way through it.
            let chars = (word.chars().count() as u32 + 1).min(keys);
            // The first key starts the clock, so only subsequent keys have a measured gap.
            let timed = chars - u32::from(w == 0);
            // Give fast bursts one standard word of evidence. Keep genuine slowdowns
            // intact so the chart and the slow-word drill still flag difficult words.
            let padding = 5_u32.saturating_sub(timed);
            let wpm = wpm_for(timed, secs).min(wpm_for(timed + padding, secs + f64::from(padding) * typical));
            spans.push(WordSpan { word, secs, wpm, mistakes });
        }
        spans
    }
}

impl TestSession {
    /// WPM right now, for the live readout.
    pub fn live_wpm(&self, now: f64) -> f64 {
        wpm_for(tally(self).net_chars(), self.elapsed(now))
    }

    /// Accuracy right now, 0–100.
    pub fn live_accuracy(&self) -> f64 {
        accuracy(&self.events)
    }

    /// Seconds from the first key to the end, once finished.
    pub fn duration(&self) -> Option<f64> {
        match (self.phase, self.started_at, self.finished_at) {
            (Phase::Finished, Some(start), Some(end)) => Some((end - start).max(0.0)),
            _ => None,
        }
    }

    /// The result, once the test has finished.
    pub fn result(&self) -> Option<TestResult> {
        let duration = self.duration()?;
        let t = tally(self);
        let samples = self.samples(duration);
        let raws: Vec<f64> = samples.iter().map(|s| s.raw).collect();
        let reached = (self.cursor.word + 1).min(self.words.len());
        let text = self.words[..reached].iter().map(|w| w.text()).collect::<Vec<_>>().join(" ");
        Some(TestResult {
            mode: self.mode,
            wpm: wpm_for(t.net_chars(), duration),
            raw_wpm: wpm_for(t.raw_chars(), duration),
            accuracy: accuracy(&self.events),
            consistency: consistency(&raws),
            chars: t.chars,
            duration,
            samples,
            text: text.trim_end().to_owned(),
            keystrokes: self.events.clone(),
        })
    }

    /// Per-second samples, rebuilt by replaying the keystroke log onto a blank copy of the
    /// test. A trailing slice shorter than half a second is folded into the sample before
    /// it, so a 30.2 s test doesn't end on a point computed from two keystrokes.
    fn samples(&self, duration: f64) -> Vec<Sample> {
        if duration <= 0.0 {
            return Vec::new();
        }
        let whole = duration.floor() as usize;
        let rest = duration - whole as f64;
        let mut bounds: Vec<f64> = (1..=whole).map(|s| s as f64).collect();
        if rest >= 0.5 || bounds.is_empty() {
            bounds.push(duration);
        } else if let Some(last) = bounds.last_mut() {
            *last = duration;
        }

        let mut replay = self.blank();
        let mut next = 0;
        let mut samples = Vec::with_capacity(bounds.len());
        let mut from = 0.0;
        for (i, &bound) in bounds.iter().enumerate() {
            let last = i + 1 == bounds.len();
            let (mut typed, mut errors) = (0u32, 0u32);
            while let Some(e) = self.events.get(next) {
                let at = f64::from(e.t_ms) / 1000.0;
                if at >= bound && !last {
                    break;
                }
                replay.apply(e.key, at);
                if matches!(e.key, Key::Char(_) | Key::Space) {
                    typed += 1;
                    errors += u32::from(!e.correct);
                }
                next += 1;
            }
            samples.push(Sample { t: bound, wpm: wpm_for(tally(&replay).net_chars(), bound), raw: wpm_for(typed, bound - from), errors });
            from = bound;
        }
        samples
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::SessionOptions;

    fn fixed(text: &str) -> TestSession {
        TestSession::text(Mode::Custom, text, SessionOptions::default())
    }

    /// Types `keys` (with `<` as backspace) one key every `step` seconds, starting at 0.
    fn run(s: &mut TestSession, keys: &str, step: f64) {
        for (i, c) in keys.chars().enumerate() {
            let at = i as f64 * step;
            if c == '<' { s.on_backspace(false, at) } else { s.on_char(c, at) }
        }
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6
    }

    #[test]
    fn word_spans_keep_a_steady_pace_across_word_lengths() {
        for text in ["a lengthy i", "to go further", "typing a word", "a b"] {
            for step in [0.05, 0.2, 0.5] {
                let mut s = fixed(text);
                run(&mut s, text, step);
                let result = s.result().unwrap();
                let spans = result.word_spans(SessionOptions::default());
                assert_eq!(spans.len(), text.split_whitespace().count());
                assert!(close(spans.iter().map(|w| w.secs).sum(), result.duration));
                for span in spans {
                    assert!(close(span.wpm, 12.0 / step), "{span:?}");
                }
            }
        }
    }

    #[test]
    fn word_spans_dampen_a_short_burst_but_keep_a_pause() {
        let mut s = fixed("a lengthy i");
        s.on_char('a', 0.0);
        s.on_space(0.02);
        for (i, c) in "lengthy ".chars().enumerate() {
            s.on_char(c, 0.22 + i as f64 * 0.2);
        }
        s.on_char('i', 2.62);
        let spans = s.result().unwrap().word_spans(SessionOptions::default());
        assert!(close(spans[0].secs, 0.02));
        assert!(close(spans[0].wpm, 60.0 / 0.82));
        assert!(close(spans[1].wpm, 60.0));
        assert!(close(spans[2].wpm, 12.0));
    }

    #[test]
    fn word_spans_charge_time_and_mistakes_to_the_word_being_typed() {
        let mut s = fixed("ab cd ef");
        // Five keys a second, with one wrong key in the second word, fixed before moving on.
        let mut at = 0.0;
        for key in ["a", "b", " ", "c", "x", "<", "d", " ", "e", "f"] {
            let key = match key {
                " " => Key::Space,
                "<" => Key::Backspace,
                c => Key::Char(c.chars().next().unwrap()),
            };
            s.apply(key, at);
            at += 0.2;
        }
        let spans = s.result().unwrap().word_spans(SessionOptions::default());
        assert_eq!(spans.iter().map(|w| w.word.as_str()).collect::<Vec<_>>(), ["ab", "cd", "ef"]);
        assert_eq!(spans.iter().map(|w| w.mistakes).collect::<Vec<_>>(), [0, 1, 0]);
        // The slip cost the second word two extra keys' worth of time.
        assert!(close(spans[1].secs, 1.0), "{}", spans[1].secs);
        assert!(spans[1].wpm < spans[2].wpm);
    }

    #[test]
    fn a_perfect_run_counts_every_character_and_space() {
        let mut s = fixed("the quick fox");
        run(&mut s, "the quick fox", 0.5);
        let r = s.result().unwrap();
        assert_eq!(r.chars, CharCounts { correct: 11, incorrect: 0, extra: 0, missed: 0 });
        // 13 keys, the last at 6.0 s: 11 characters and 2 spaces over a tenth of a minute.
        assert!(close(r.duration, 6.0));
        assert!(close(r.wpm, 13.0 / 5.0 / 0.1));
        assert!(close(r.raw_wpm, r.wpm));
        assert!(close(r.accuracy, 100.0));
        assert_eq!(r.text, "the quick fox");
    }

    #[test]
    fn a_wrong_word_earns_no_wpm_but_still_counts_as_raw() {
        let mut s = fixed("cat dog");
        run(&mut s, "cxt dog", 1.0);
        let r = s.result().unwrap();
        assert_eq!(r.chars, CharCounts { correct: 5, incorrect: 1, extra: 0, missed: 0 });
        // Only "dog" is a correct word, and the space before it followed a wrong one.
        assert!(close(r.wpm, wpm_for(3, 6.0)));
        assert!(close(r.raw_wpm, wpm_for(7, 6.0)));
        assert!(r.wpm < r.raw_wpm);
    }

    #[test]
    fn a_corrected_mistake_still_costs_accuracy() {
        let mut s = fixed("ab");
        run(&mut s, "x<ab", 1.0);
        let r = s.result().unwrap();
        assert_eq!(r.chars, CharCounts { correct: 2, incorrect: 0, extra: 0, missed: 0 });
        assert!(close(r.accuracy, 100.0 * 2.0 / 3.0));
    }

    #[test]
    fn extra_and_missed_characters_are_counted() {
        let mut s = fixed("ab cd ef");
        run(&mut s, "abx c ef", 1.0);
        let r = s.result().unwrap();
        assert_eq!(r.chars, CharCounts { correct: 5, incorrect: 0, extra: 1, missed: 1 });
    }

    #[test]
    fn the_unfinished_word_of_a_time_test_counts_while_it_is_on_track() {
        use crate::words::{GenOptions, Generator, WordList};
        let generator = Generator::new(WordList::english_200(), GenOptions::default(), 3);
        let mut s = TestSession::timed(15, generator, SessionOptions::default());
        let first = s.words[0].text();
        let second = s.words[1].text();
        let mut at = 0.0;
        for c in first.chars().chain([' ']).chain(second.chars().take(1)) {
            s.on_char(c, at);
            at += 0.1;
        }
        assert!(s.tick(20.0));
        let r = s.result().unwrap();
        let expected = first.chars().count() as u32 + 1 + 1;
        assert!(close(r.wpm, wpm_for(expected, 15.0)));
        assert_eq!(r.chars.missed, 0, "a time test's last word isn't missed, just unfinished");
        assert!(close(r.duration, 15.0));
        assert_eq!(r.text, format!("{first} {second}"));
    }

    #[test]
    fn samples_cover_each_second_and_end_at_the_duration() {
        let mut s = fixed("aaaa bbbb cccc dddd");
        // 19 keys, one every 0.25 s: the last lands at 4.5 s.
        run(&mut s, "aaaa bbbb cccc dddd", 0.25);
        let r = s.result().unwrap();
        let times: Vec<f64> = r.samples.iter().map(|x| x.t).collect();
        assert_eq!(times, [1.0, 2.0, 3.0, 4.0, 4.5]);
        // Four keys a second is 48 raw WPM in every full slice.
        for sample in &r.samples[..4] {
            assert!(close(sample.raw, 48.0), "{sample:?}");
        }
        assert!(close(r.samples.last().unwrap().wpm, r.wpm));
        assert_eq!(r.samples.iter().map(|x| x.errors).sum::<u32>(), 0);
    }

    #[test]
    fn a_short_tail_folds_into_the_last_sample() {
        let mut s = fixed("abcdefghi");
        // 9 keys every 0.275 s: the last at 2.2 s.
        run(&mut s, "abcdefghi", 0.275);
        let r = s.result().unwrap();
        let times: Vec<f64> = r.samples.iter().map(|x| x.t).collect();
        assert_eq!(times.len(), 2);
        assert!(close(times[1], 2.2));
    }

    #[test]
    fn errors_land_in_the_second_they_were_typed() {
        let mut s = fixed("abcd efgh");
        run(&mut s, "abxd efgh", 0.5);
        let r = s.result().unwrap();
        // 'x' is the third key, at 1.0 s: the second slice.
        assert_eq!(r.samples[0].errors, 0);
        assert_eq!(r.samples[1].errors, 1);
    }

    #[test]
    fn consistency_is_100_for_even_typing_and_falls_as_it_varies() {
        assert!(close(consistency(&[60.0, 60.0, 60.0]), 100.0));
        let uneven = consistency(&[20.0, 100.0, 40.0, 120.0]);
        let wild = consistency(&[0.0, 300.0, 0.0, 0.0]);
        assert!(uneven < 100.0 && wild < uneven, "{uneven} {wild}");
        assert_eq!(consistency(&[]), 0.0);
        assert_eq!(consistency(&[0.0, 0.0]), 0.0);
    }

    #[test]
    fn accuracy_with_nothing_typed_is_100() {
        assert_eq!(accuracy(&[]), 100.0);
    }

    #[test]
    fn an_instant_test_has_zero_wpm_rather_than_infinity() {
        let mut s = fixed("a");
        s.on_char('a', 3.0);
        let r = s.result().unwrap();
        assert_eq!(r.duration, 0.0);
        assert_eq!(r.wpm, 0.0);
        assert!(r.samples.is_empty());
        assert_eq!(r.consistency, 0.0);
    }

    #[test]
    fn there_is_no_result_before_the_end() {
        let mut s = fixed("ab cd");
        assert!(s.result().is_none());
        s.on_char('a', 0.0);
        assert!(s.result().is_none());
    }

    #[test]
    fn live_wpm_follows_the_clock() {
        let mut s = fixed("hello there friend");
        run(&mut s, "hello ", 0.2);
        // 6 net characters by 1.0 s; at 6.0 s on the clock that is 12 WPM.
        assert!(close(s.live_wpm(6.0), 12.0));
        assert!(close(s.live_accuracy(), 100.0));
    }

    #[test]
    fn a_result_survives_a_json_round_trip() {
        let mut s = fixed("ab cd");
        run(&mut s, "ab cx<d", 0.3);
        let r = s.result().unwrap();
        let json = serde_json::to_string(&r).unwrap();
        assert_eq!(serde_json::from_str::<TestResult>(&json).unwrap(), r);
    }
}
