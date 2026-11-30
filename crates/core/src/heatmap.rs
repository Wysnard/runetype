//! Per-key statistics built from keystroke logs: which keys are missed most and which are
//! slowest. Feeds the stats page's keyboard heatmap and the weak-keys practice generator.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::engine::{Key, Keystroke};

/// A pause longer than this is the typist thinking (or away), not the key being slow, so it
/// is left out of the timing average.
const MAX_INTERVAL_MS: u32 = 2000;

/// What is known about one key.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyStat {
    /// Times the key was wanted and typed right.
    pub hits: u32,
    /// Times the key was wanted and something else was typed.
    pub misses: u32,
    /// Sum of the gaps before correct presses, for the average.
    pub total_ms: u64,
    /// How many gaps are in `total_ms`.
    pub timed: u32,
}

impl KeyStat {
    pub fn presses(&self) -> u32 {
        self.hits + self.misses
    }

    /// Share of presses that were wrong, `0.0..=1.0`.
    pub fn error_rate(&self) -> f64 {
        if self.presses() == 0 { 0.0 } else { f64::from(self.misses) / f64::from(self.presses()) }
    }

    /// Average milliseconds from the previous key to a correct press of this one.
    pub fn avg_ms(&self) -> Option<f64> {
        (self.timed > 0).then(|| self.total_ms as f64 / f64::from(self.timed))
    }

    fn add(&mut self, other: &KeyStat) {
        self.hits += other.hits;
        self.misses += other.misses;
        self.total_ms += other.total_ms;
        self.timed += other.timed;
    }
}

/// Per-key stats, keyed by the lowercased character that was *wanted*.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Heatmap {
    pub keys: BTreeMap<char, KeyStat>,
}

impl Heatmap {
    /// Stats from one keystroke log.
    pub fn from_log(log: &[Keystroke]) -> Heatmap {
        let mut map = Heatmap::default();
        map.add_log(log);
        map
    }

    /// Adds one keystroke log.
    pub fn add_log(&mut self, log: &[Keystroke]) {
        let mut previous: Option<u32> = None;
        for stroke in log {
            if !matches!(stroke.key, Key::Char(_) | Key::Space) {
                // A delete breaks the rhythm: the next key's gap isn't a clean interval.
                previous = None;
                continue;
            }
            let Some(expected) = stroke.expected else {
                previous = Some(stroke.t_ms);
                continue;
            };
            let key = expected.to_lowercase().next().unwrap_or(expected);
            let stat = self.keys.entry(key).or_default();
            if stroke.correct {
                stat.hits += 1;
                if let Some(before) = previous {
                    let gap = stroke.t_ms.saturating_sub(before);
                    if gap <= MAX_INTERVAL_MS {
                        stat.total_ms += u64::from(gap);
                        stat.timed += 1;
                    }
                }
            } else {
                stat.misses += 1;
            }
            previous = Some(stroke.t_ms);
        }
    }

    pub fn merge(&mut self, other: &Heatmap) {
        for (key, stat) in &other.keys {
            self.keys.entry(*key).or_default().add(stat);
        }
    }

    pub fn get(&self, key: char) -> KeyStat {
        self.keys.get(&key).copied().unwrap_or_default()
    }

    pub fn is_empty(&self) -> bool {
        self.keys.values().all(|s| s.presses() == 0)
    }

    /// The average gap over every timed key: the baseline "slow" is measured against.
    pub fn mean_ms(&self) -> Option<f64> {
        let (total, timed) = self.keys.values().fold((0u64, 0u32), |(t, n), s| (t + s.total_ms, n + s.timed));
        (timed > 0).then(|| total as f64 / f64::from(timed))
    }

    /// How much a key needs practice, `0.0..=1.0`: mostly its error rate, plus how much slower
    /// than the typist's average it is. A key pressed fewer than five times says too little
    /// to judge and scores 0.
    pub fn weakness(&self, key: char) -> f64 {
        let stat = self.get(key.to_lowercase().next().unwrap_or(key));
        if stat.presses() < 5 {
            return 0.0;
        }
        // An error rate of 20% is already "very weak"; scale so that saturates the term.
        let errors = (stat.error_rate() / 0.2).min(1.0);
        let slow = match (stat.avg_ms(), self.mean_ms()) {
            (Some(avg), Some(mean)) if mean > 0.0 => ((avg / mean - 1.0) / 0.5).clamp(0.0, 1.0),
            _ => 0.0,
        };
        (0.7 * errors + 0.3 * slow).clamp(0.0, 1.0)
    }

    /// The keys most in need of practice, weakest first, leaving out those with no weakness.
    pub fn weakest(&self, n: usize) -> Vec<(char, f64)> {
        let mut scored: Vec<(char, f64)> =
            self.keys.keys().filter(|k| **k != ' ').map(|&k| (k, self.weakness(k))).filter(|(_, w)| *w > 0.0).collect();
        scored.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        scored.truncate(n);
        scored
    }

    /// A sampling weight for a word: 1 for a word made of strong keys, rising with each weak
    /// key it holds. Used by [`crate::Generator::weighted`] for weak-keys practice.
    pub fn word_weight(&self, word: &str) -> f64 {
        1.0 + 12.0 * word.chars().map(|c| self.weakness(c)).sum::<f64>()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{Mode, SessionOptions, TestSession};

    fn log_of(target: &str, typed: &str, step: f64) -> Vec<Keystroke> {
        let mut s = TestSession::text(Mode::Custom, target, SessionOptions::default());
        for (i, c) in typed.chars().enumerate() {
            let at = i as f64 * step;
            if c == '<' { s.on_backspace(false, at) } else { s.on_char(c, at) }
        }
        s.events
    }

    #[test]
    fn a_miss_is_charged_to_the_key_that_was_wanted() {
        let map = Heatmap::from_log(&log_of("cat", "cxt", 0.1));
        assert_eq!(map.get('a'), KeyStat { hits: 0, misses: 1, total_ms: 0, timed: 0 });
        assert_eq!(map.get('x'), KeyStat::default(), "the key pressed by mistake isn't blamed");
        assert_eq!(map.get('c').hits, 1);
        assert_eq!(map.get('t').hits, 1);
    }

    #[test]
    fn timing_averages_the_gap_before_correct_presses() {
        let map = Heatmap::from_log(&log_of("abab", "abab", 0.2));
        // 'a' is first (no gap) then third (200 ms); 'b' twice at 200 ms.
        assert_eq!(map.get('a').avg_ms(), Some(200.0));
        assert_eq!(map.get('b').avg_ms(), Some(200.0));
        assert_eq!(map.get('a').timed, 1);
        assert_eq!(map.mean_ms(), Some(200.0));
    }

    #[test]
    fn long_pauses_and_deletes_do_not_count_as_slow_keys() {
        let map = Heatmap::from_log(&log_of("ab", "ab", 5.0));
        assert_eq!(map.get('b').timed, 0, "a 5 s gap is a pause, not a slow key");
        let map = Heatmap::from_log(&log_of("ab", "ax<b", 0.1));
        assert_eq!(map.get('b').hits, 1);
        assert_eq!(map.get('b').timed, 0, "the gap after a delete isn't a clean interval");
    }

    #[test]
    fn space_and_capitals_are_tracked_under_their_key() {
        let map = Heatmap::from_log(&log_of("Ab cd", "Ab cd", 0.1));
        assert_eq!(map.get('a').hits, 1, "capitals count for the letter key");
        assert_eq!(map.get(' ').hits, 1);
    }

    #[test]
    fn merging_adds_counts() {
        let mut a = Heatmap::from_log(&log_of("aa", "aa", 0.1));
        a.merge(&Heatmap::from_log(&log_of("ab", "xb", 0.1)));
        assert_eq!(a.get('a'), KeyStat { hits: 2, misses: 1, total_ms: 100, timed: 1 });
    }

    #[test]
    fn weakness_needs_evidence_and_ranks_the_worst_key_first() {
        let mut map = Heatmap::default();
        map.keys.insert('q', KeyStat { hits: 1, misses: 2, total_ms: 100, timed: 1 });
        assert_eq!(map.weakness('q'), 0.0, "three presses prove nothing");
        map.keys.insert('z', KeyStat { hits: 10, misses: 10, total_ms: 3000, timed: 10 });
        map.keys.insert('e', KeyStat { hits: 100, misses: 0, total_ms: 10000, timed: 100 });
        map.keys.insert('p', KeyStat { hits: 40, misses: 2, total_ms: 6000, timed: 40 });
        assert!(map.weakness('z') > map.weakness('p'));
        assert!(map.weakness('p') > map.weakness('e'));
        assert_eq!(map.weakest(2).iter().map(|(k, _)| *k).collect::<Vec<_>>(), ['z', 'p']);
        assert!(map.word_weight("zap") > map.word_weight("see"));
        assert_eq!(map.word_weight("see"), 1.0);
    }

    #[test]
    fn a_heatmap_survives_a_json_round_trip() {
        let map = Heatmap::from_log(&log_of("the cat", "the cxt", 0.15));
        let json = serde_json::to_string(&map).unwrap();
        assert_eq!(serde_json::from_str::<Heatmap>(&json).unwrap(), map);
    }
}
