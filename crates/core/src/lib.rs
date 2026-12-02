//! typhra's typing engine: the test state machine, the stats, the word generators and the
//! settings and history models. There is no UI dependency here, so everything is unit- and
//! property-tested, and the same code could drive a TUI or validate results on a server.
//!
//! Time is a plain `f64` of seconds on any monotonic clock the caller owns (the app passes
//! Rune's frame clock). `std::time::Instant` is deliberately not used: it panics on
//! `wasm32-unknown-unknown`, and a plain number keeps tests and replays deterministic.

#![forbid(unsafe_code)]

pub mod config;
pub mod engine;
pub mod heatmap;
pub mod history;
pub mod rng;
pub mod stats;
pub mod words;

pub use config::{
    CaretStyle, Counter, Funbox, IconStyle, KeyboardLayout, Motion, Settings, SoundPack, StopOnError, TIME_RANGE, WORDS_RANGE,
    parse_seconds, parse_word_count,
};
pub use engine::{CharCell, CharState, Cursor, Key, Keystroke, Mode, Phase, QuoteLen, SessionOptions, TestSession, Word};
pub use heatmap::{Heatmap, KeyStat};
pub use history::{History, PbOutcome, Record, pb_key_for};
pub use rng::Rng;
pub use stats::{CharCounts, Sample, TestResult, WordSpan};
pub use words::{GenOptions, Generator, Quote, WordList};
