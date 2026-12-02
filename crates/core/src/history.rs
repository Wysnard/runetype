//! Stored results and personal bests.
//!
//! The format is sync-ready from day one (PLAN.md §6): every record has a UUID v7 id, a UTC
//! timestamp, a schema version and the raw keystroke log, so histories from several devices
//! can later be merged by id without renumbering or recomputing anything.

use serde::{Deserialize, Serialize};

use crate::heatmap::Heatmap;
use crate::rng::{Rng, uuid_v7};
use crate::stats::TestResult;
use crate::words::GenOptions;

/// Bumped when a stored field changes meaning. Version 2: `punctuation` no longer brings
/// capitals with it; they are `capitals`, and older records had both or neither.
pub const SCHEMA_VERSION: u32 = 2;

/// One finished test as stored.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Record {
    pub schema: u32,
    /// UUID v7: unique across devices and sortable by time.
    pub id: String,
    /// When the test ended, in Unix milliseconds (UTC).
    pub ended_at_ms: u64,
    /// Which word list the words came from (empty for quote, zen and custom tests).
    #[serde(default)]
    pub word_list: String,
    #[serde(default)]
    pub punctuation: bool,
    #[serde(default)]
    pub capitals: bool,
    #[serde(default)]
    pub numbers: bool,
    #[serde(flatten)]
    pub result: TestResult,
}

impl Record {
    pub fn new(result: TestResult, ended_at_ms: u64, word_list: &str, decorations: GenOptions, rng: &mut Rng) -> Record {
        let GenOptions { punctuation, capitals, numbers } = decorations;
        Record {
            schema: SCHEMA_VERSION,
            id: uuid_v7(ended_at_ms, rng),
            ended_at_ms,
            word_list: word_list.to_owned(),
            punctuation,
            capitals,
            numbers,
            result,
        }
    }

    /// What the generator added to the words of this test.
    pub fn decorations(&self) -> GenOptions {
        GenOptions { punctuation: self.punctuation, capitals: self.capitals, numbers: self.numbers }
    }

    /// What a personal best is a best *of*: the mode, and for generated tests the word list
    /// and decorations, since 30 seconds of the 200 commonest words is a different test from
    /// 30 seconds of punctuated 1k.
    pub fn pb_key(&self) -> String {
        pb_key_for(self.result.mode, &self.word_list, self.decorations())
    }
}

/// The personal-best key for a kind of test, before any result of it exists: what a new test
/// will be compared against. `word_list` and the decorations only matter for generated tests
/// (time and words); pass them as they are set and they are ignored for the other modes.
pub fn pb_key_for(mode: crate::Mode, word_list: &str, decorations: GenOptions) -> String {
    let mut key = mode.key();
    if !matches!(mode, crate::Mode::Time(_) | crate::Mode::Words(_)) {
        return key;
    }
    if !word_list.is_empty() {
        key.push('|');
        key.push_str(word_list);
    }
    if decorations.punctuation {
        key.push_str("|punct");
    }
    if decorations.capitals {
        key.push_str("|caps");
    }
    if decorations.numbers {
        key.push_str("|num");
    }
    key
}

/// What adding a result did to the personal best for its kind of test.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PbOutcome {
    /// The mode has no personal bests (zen, custom).
    Unranked,
    /// The first result of its kind: it is the best by default, with nothing to celebrate.
    First,
    /// A new personal best, beating `previous` WPM.
    Improved { previous: f64 },
    /// Not a best; `best` WPM still stands.
    Below { best: f64 },
}

impl PbOutcome {
    /// Whether this is a best worth celebrating: beating an earlier one.
    pub fn is_new_best(self) -> bool {
        matches!(self, PbOutcome::Improved { .. })
    }
}

/// Every stored result, oldest first.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct History {
    pub schema: u32,
    pub results: Vec<Record>,
}

impl History {
    pub fn new() -> History {
        History { schema: SCHEMA_VERSION, results: Vec::new() }
    }

    /// Parses a stored history; anything unreadable gives an empty one. Records from before
    /// capitals were their own choice had them exactly when they had punctuation, and say so
    /// once read, so their bests stay bests of the same kind of test.
    pub fn from_json(json: &str) -> History {
        let mut history: History = serde_json::from_str(json).unwrap_or_default();
        history.schema = SCHEMA_VERSION;
        for record in &mut history.results {
            if record.schema < 2 {
                record.capitals = record.punctuation;
                record.schema = SCHEMA_VERSION;
            }
        }
        history
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("history is plain data")
    }

    /// The best stored result for a kind of test (see [`Record::pb_key`]).
    pub fn best(&self, pb_key: &str) -> Option<&Record> {
        self.results.iter().filter(|r| r.pb_key() == pb_key).max_by(|a, b| a.result.wpm.total_cmp(&b.result.wpm))
    }

    /// Stores a result and says how it compares with the best of its kind before it.
    pub fn add(&mut self, record: Record) -> PbOutcome {
        let outcome = if !record.result.mode.ranked() {
            PbOutcome::Unranked
        } else {
            match self.best(&record.pb_key()) {
                None => PbOutcome::First,
                Some(best) if record.result.wpm > best.result.wpm => PbOutcome::Improved { previous: best.result.wpm },
                Some(best) => PbOutcome::Below { best: best.result.wpm },
            }
        };
        self.results.push(record);
        outcome
    }

    /// The best result of each kind of test, in a stable order.
    pub fn bests(&self) -> Vec<&Record> {
        let mut keys: Vec<String> = self.results.iter().filter(|r| r.result.mode.ranked()).map(Record::pb_key).collect();
        keys.sort();
        keys.dedup();
        keys.iter().filter_map(|k| self.best(k)).collect()
    }

    /// Per-key stats over every stored keystroke log.
    pub fn heatmap(&self) -> Heatmap {
        let mut map = Heatmap::default();
        for record in &self.results {
            map.add_log(&record.result.keystrokes);
        }
        map
    }

    /// Drops the keystroke logs of all but the newest `keep` results, so a small store (the
    /// browser's `localStorage`) holds a long history. Stats, samples and text stay, so old
    /// results still chart; they just can't be replayed or add to the heatmap.
    pub fn trim_logs(&mut self, keep: usize) {
        let cut = self.results.len().saturating_sub(keep);
        for record in &mut self.results[..cut] {
            record.result.keystrokes = Vec::new();
        }
    }

    /// Merges another device's history: records are matched by id, new ones are added, and
    /// the whole is kept in time order. The groundwork for sync.
    pub fn merge(&mut self, other: &History) {
        let known: std::collections::HashSet<String> = self.results.iter().map(|r| r.id.clone()).collect();
        self.results.extend(other.results.iter().filter(|r| !known.contains(&r.id)).cloned());
        self.results.sort_by(|a, b| a.ended_at_ms.cmp(&b.ended_at_ms).then_with(|| a.id.cmp(&b.id)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{Mode, SessionOptions, TestSession};

    fn result(mode: Mode, wpm: f64) -> TestResult {
        // Typed as fixed text so it ends by itself, then relabelled as the mode under test.
        let mut s = TestSession::text(Mode::Custom, "ab cd", SessionOptions::default());
        for (i, c) in "ab cd".chars().enumerate() {
            s.on_char(c, i as f64 * 0.2);
        }
        TestResult { wpm, mode, ..s.result().unwrap() }
    }

    fn record(mode: Mode, wpm: f64, at: u64, rng: &mut Rng) -> Record {
        Record::new(result(mode, wpm), at, "english_200", GenOptions::default(), rng)
    }

    #[test]
    fn the_first_result_is_not_a_celebrated_best_but_beating_it_is() {
        let mut rng = Rng::new(1);
        let mut h = History::new();
        assert_eq!(h.add(record(Mode::Time(30), 60.0, 1, &mut rng)), PbOutcome::First);
        assert_eq!(h.add(record(Mode::Time(30), 55.0, 2, &mut rng)), PbOutcome::Below { best: 60.0 });
        let outcome = h.add(record(Mode::Time(30), 72.5, 3, &mut rng));
        assert_eq!(outcome, PbOutcome::Improved { previous: 60.0 });
        assert!(outcome.is_new_best());
        assert_eq!(h.best("time-30|english_200").unwrap().result.wpm, 72.5);
        // A tie is not an improvement.
        assert_eq!(h.add(record(Mode::Time(30), 72.5, 4, &mut rng)), PbOutcome::Below { best: 72.5 });
    }

    #[test]
    fn bests_are_kept_per_kind_of_test() {
        let mut rng = Rng::new(2);
        let mut h = History::new();
        h.add(record(Mode::Time(30), 80.0, 1, &mut rng));
        assert_eq!(h.add(record(Mode::Time(60), 50.0, 2, &mut rng)), PbOutcome::First);
        assert_eq!(h.add(record(Mode::Words(25), 90.0, 3, &mut rng)), PbOutcome::First);
        let punct = GenOptions { punctuation: true, ..GenOptions::default() };
        let punctuated = Record::new(result(Mode::Time(30), 40.0), 4, "english_200", punct, &mut rng);
        assert_eq!(punctuated.pb_key(), "time-30|english_200|punct");
        assert_eq!(h.add(punctuated), PbOutcome::First, "punctuation is its own kind of test");
        let caps = GenOptions { capitals: true, ..punct };
        let capitalised = Record::new(result(Mode::Time(30), 40.0), 5, "english_200", caps, &mut rng);
        assert_eq!(capitalised.pb_key(), "time-30|english_200|punct|caps");
        assert_eq!(h.add(capitalised), PbOutcome::First, "and so are capitals");
        assert_eq!(h.bests().len(), 5);
    }

    #[test]
    fn the_key_for_a_test_about_to_start_matches_the_key_its_result_gets() {
        let mut rng = Rng::new(8);
        let plain = record(Mode::Time(30), 50.0, 1, &mut rng);
        assert_eq!(pb_key_for(Mode::Time(30), "english_200", GenOptions::default()), plain.pb_key());
        let all = GenOptions { punctuation: true, capitals: true, numbers: true };
        let decorated = Record::new(result(Mode::Words(25), 40.0), 2, "english_1k", all, &mut rng);
        assert_eq!(pb_key_for(Mode::Words(25), "english_1k", all), decorated.pb_key());
        // A quote ignores the word list and decorations the settings happen to hold.
        let quote = Record::new(result(Mode::Quote(crate::QuoteLen::Short), 40.0), 3, "", GenOptions::default(), &mut rng);
        assert_eq!(pb_key_for(Mode::Quote(crate::QuoteLen::Short), "english_1k", all), quote.pb_key());
    }

    #[test]
    fn zen_and_custom_have_no_bests() {
        let mut rng = Rng::new(3);
        let mut h = History::new();
        assert_eq!(h.add(record(Mode::Zen, 100.0, 1, &mut rng)), PbOutcome::Unranked);
        assert_eq!(h.add(record(Mode::Custom, 100.0, 2, &mut rng)), PbOutcome::Unranked);
        assert!(h.bests().is_empty());
        assert_eq!(h.results.len(), 2, "they are still stored");
    }

    #[test]
    fn a_history_survives_a_json_round_trip() {
        let mut rng = Rng::new(4);
        let mut h = History::new();
        h.add(record(Mode::Time(15), 61.25, 1_700_000_000_000, &mut rng));
        h.add(record(Mode::Quote(crate::QuoteLen::Short), 48.0, 1_700_000_100_000, &mut rng));
        let json = h.to_json();
        assert_eq!(History::from_json(&json), h);
        // Flattened: the result's fields sit beside the id, as a sync API would want them.
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        let first = &value["results"][0];
        assert!(first["id"].is_string() && first["wpm"].is_number() && first["keystrokes"].is_array());
        assert_eq!(first["schema"], SCHEMA_VERSION);
    }

    #[test]
    fn an_older_punctuated_record_had_capitals_too() {
        let mut rng = Rng::new(9);
        let mut h = History::new();
        let punct = GenOptions { punctuation: true, ..GenOptions::default() };
        h.add(Record::new(result(Mode::Time(30), 40.0), 1, "english_200", punct, &mut rng));
        h.add(record(Mode::Time(30), 50.0, 2, &mut rng));
        let mut value: serde_json::Value = serde_json::from_str(&h.to_json()).unwrap();
        for record in value["results"].as_array_mut().unwrap() {
            record["schema"] = 1.into();
            record.as_object_mut().unwrap().remove("capitals");
        }
        let read = History::from_json(&value.to_string());
        assert_eq!(read.results[0].pb_key(), "time-30|english_200|punct|caps");
        assert!(!read.results[1].capitals, "a plain record stays plain");
        assert!(read.results.iter().all(|r| r.schema == SCHEMA_VERSION));
        // Read again, a new punctuated record without capitals keeps them off.
        assert!(!History::from_json(&h.to_json()).results[0].capitals);
    }

    #[test]
    fn unreadable_history_is_empty_rather_than_fatal() {
        assert_eq!(History::from_json("{{{").results.len(), 0);
        assert_eq!(History::from_json("{}").schema, SCHEMA_VERSION);
    }

    #[test]
    fn trimming_drops_old_logs_but_keeps_the_numbers() {
        let mut rng = Rng::new(5);
        let mut h = History::new();
        for i in 0..5 {
            h.add(record(Mode::Time(30), 50.0 + i as f64, i, &mut rng));
        }
        h.trim_logs(2);
        assert!(h.results[..3].iter().all(|r| r.result.keystrokes.is_empty()));
        assert!(h.results[3..].iter().all(|r| !r.result.keystrokes.is_empty()));
        assert_eq!(h.best("time-30|english_200").unwrap().result.wpm, 54.0);
        assert!(!h.results[0].result.samples.is_empty());
    }

    #[test]
    fn merging_adds_only_unknown_records_in_time_order() {
        let mut rng = Rng::new(6);
        let mut a = History::new();
        a.add(record(Mode::Time(30), 50.0, 10, &mut rng));
        a.add(record(Mode::Time(30), 51.0, 30, &mut rng));
        let mut b = a.clone();
        b.add(record(Mode::Time(30), 52.0, 20, &mut rng));
        a.merge(&b);
        assert_eq!(a.results.iter().map(|r| r.ended_at_ms).collect::<Vec<_>>(), [10, 20, 30]);
        a.merge(&b);
        assert_eq!(a.results.len(), 3, "merging twice changes nothing");
    }

    #[test]
    fn the_heatmap_covers_every_stored_log() {
        let mut rng = Rng::new(7);
        let mut h = History::new();
        h.add(record(Mode::Time(30), 50.0, 1, &mut rng));
        h.add(record(Mode::Time(30), 50.0, 2, &mut rng));
        assert_eq!(h.heatmap().get('a').hits, 2);
    }
}
