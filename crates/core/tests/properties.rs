//! Property tests: whatever keys arrive, in whatever order and at whatever times, the engine
//! stays consistent and the stats stay in range.

use proptest::prelude::*;
use typhra_core::stats::{self, tally};
use typhra_core::{GenOptions, Generator, Key, Mode, Phase, SessionOptions, StopOnError, TestResult, TestSession, WordList};

#[derive(Clone, Debug)]
enum Action {
    /// A key, and how long after the previous action it lands (milliseconds).
    Press(Key, u32),
    Tick(u32),
}

fn key() -> impl Strategy<Value = Key> {
    prop_oneof![
        // Mostly letters, weighted toward ones the lists use so tests make real progress.
        6 => prop::sample::select(vec!['a', 'e', 't', 'o', 'h', 'n', 's', 'x', 'q', 'A', '1', ',', 'é']).prop_map(Key::Char),
        3 => Just(Key::Space),
        2 => Just(Key::Backspace),
        1 => Just(Key::WordBackspace),
    ]
}

fn action() -> impl Strategy<Value = Action> {
    prop_oneof![
        9 => (key(), 0u32..900).prop_map(|(k, dt)| Action::Press(k, dt)),
        1 => (0u32..4000).prop_map(Action::Tick),
    ]
}

fn options() -> impl Strategy<Value = SessionOptions> {
    (any::<bool>(), prop::sample::select(StopOnError::ALL.to_vec()), any::<bool>())
        .prop_map(|(allow_skip, stop_on_error, no_backspace)| SessionOptions { allow_skip, stop_on_error, no_backspace })
}

fn session() -> impl Strategy<Value = TestSession> {
    (0u8..5, any::<u64>(), options(), any::<bool>(), any::<bool>(), any::<bool>()).prop_map(
        |(kind, seed, options, punctuation, capitals, numbers)| {
            let generator = Generator::new(WordList::english_200(), GenOptions { punctuation, capitals, numbers }, seed);
            match kind {
                0 => TestSession::timed(15, generator, options),
                1 => TestSession::words(10, generator, options),
                2 => TestSession::text(Mode::Custom, "the quick brown fox jumps", options),
                3 => TestSession::text(Mode::Custom, "a", options),
                _ => TestSession::zen(options),
            }
        },
    )
}

fn run(session: &mut TestSession, actions: &[Action]) -> f64 {
    let mut now = 1000.0;
    for action in actions {
        match *action {
            Action::Press(key, dt) => {
                now += f64::from(dt) / 1000.0;
                session.apply(key, now);
            }
            Action::Tick(dt) => {
                now += f64::from(dt) / 1000.0;
                session.tick(now);
            }
        }
    }
    now
}

fn check_invariants(s: &TestSession) -> Result<(), TestCaseError> {
    prop_assert_eq!(s.words.len(), s.input.len());
    prop_assert!(s.cursor.word < s.words.len(), "the cursor never points past the words");
    prop_assert_eq!(s.cursor.ch, s.input[s.cursor.word].len(), "the cursor sits at the end of the typed word");
    prop_assert!(s.events.windows(2).all(|w| w[0].t_ms <= w[1].t_ms), "the log is in time order");
    for i in s.cursor.word + 1..s.words.len() {
        prop_assert!(s.input[i].is_empty(), "nothing is typed ahead of the cursor");
    }
    match s.phase {
        Phase::Idle => prop_assert!(s.started_at.is_none() && s.events.is_empty()),
        Phase::Running => prop_assert!(s.started_at.is_some() && s.finished_at.is_none()),
        Phase::Finished => prop_assert!(s.finished_at >= s.started_at),
    }
    Ok(())
}

fn check_result(s: &TestSession, r: &TestResult) -> Result<(), TestCaseError> {
    for (name, value) in [("wpm", r.wpm), ("raw", r.raw_wpm), ("accuracy", r.accuracy), ("consistency", r.consistency)] {
        prop_assert!(value.is_finite() && value >= 0.0, "{} is {}", name, value);
    }
    prop_assert!(r.accuracy <= 100.0, "accuracy {}", r.accuracy);
    prop_assert!(r.consistency <= 100.0, "consistency {}", r.consistency);
    prop_assert!(r.wpm <= r.raw_wpm + 1e-9, "wpm {} above raw {}", r.wpm, r.raw_wpm);
    prop_assert!(r.duration >= 0.0);
    if let Some(limit) = s.limit() {
        prop_assert!(r.duration <= limit + 1e-9, "a time test never runs past its limit");
    }
    // Samples are in order, end at the duration, and the last one agrees with the result:
    // the replay rebuilt exactly the text the live session ended with.
    prop_assert!(r.samples.windows(2).all(|w| w[0].t < w[1].t));
    if let Some(last) = r.samples.last() {
        prop_assert!((last.t - r.duration).abs() < 1e-9);
        prop_assert!((last.wpm - r.wpm).abs() < 1e-6, "replayed wpm {} vs {}", last.wpm, r.wpm);
    }
    let wrong_keys = r.keystrokes.iter().filter(|k| matches!(k.key, Key::Char(_) | Key::Space) && !k.correct).count() as u32;
    prop_assert_eq!(r.samples.iter().map(|x| x.errors).sum::<u32>(), if r.samples.is_empty() { 0 } else { wrong_keys });
    for sample in &r.samples {
        prop_assert!(sample.wpm.is_finite() && sample.wpm >= 0.0 && sample.raw.is_finite() && sample.raw >= 0.0);
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(400))]

    #[test]
    fn the_engine_stays_consistent_under_any_input(mut s in session(), actions in prop::collection::vec(action(), 0..160)) {
        let now = run(&mut s, &actions);
        check_invariants(&s)?;
        let live = s.live_wpm(now);
        prop_assert!(live.is_finite() && live >= 0.0);
        let t = tally(&s);
        prop_assert!(t.net_chars() <= t.raw_chars());
        // Force an end so every case also exercises the result.
        s.finish(now + 0.25);
        s.tick(now + 60.0);
        if s.phase == Phase::Finished {
            let r = s.result().expect("a finished test has a result");
            check_result(&s, &r)?;
            let json = serde_json::to_string(&r).unwrap();
            prop_assert_eq!(serde_json::from_str::<TestResult>(&json).unwrap(), r);
        } else {
            prop_assert_eq!(s.phase, Phase::Idle, "only a test that never started can still be unfinished");
        }
    }

    #[test]
    fn replaying_the_log_rebuilds_the_text(mut s in session(), actions in prop::collection::vec(action(), 0..160)) {
        run(&mut s, &actions);
        prop_assume!(s.phase != Phase::Idle);
        // A fresh session over the same target, fed the log, ends on the same text.
        let mut replay = match s.mode {
            Mode::Zen => TestSession::zen(s.options),
            _ => {
                let text = s.words.iter().map(|w| w.text()).collect::<Vec<_>>().join(" ");
                let mut fresh = TestSession::text(s.mode, &text, s.options);
                fresh.mode = s.mode;
                fresh
            }
        };
        for e in &s.events {
            replay.apply(e.key, f64::from(e.t_ms) / 1000.0);
        }
        prop_assert_eq!(&replay.input[..=s.cursor.word.min(replay.input.len() - 1)], &s.input[..=s.cursor.word]);
        prop_assert_eq!(replay.cursor, s.cursor);
        prop_assert_eq!(tally(&replay), tally(&s));
    }

    #[test]
    fn typing_the_target_exactly_is_a_perfect_run(seed in any::<u64>(), count in 1u32..40, gap_ms in 20u32..400) {
        let generator = Generator::new(WordList::english_1k(), GenOptions::default(), seed);
        let mut s = TestSession::words(count, generator, SessionOptions::default());
        let text = s.words.iter().map(|w| w.text()).collect::<Vec<_>>().join(" ");
        let mut now = 0.0;
        for c in text.chars() {
            s.on_char(c, now);
            now += f64::from(gap_ms) / 1000.0;
        }
        prop_assert_eq!(s.phase, Phase::Finished);
        let r = s.result().unwrap();
        prop_assert!((r.accuracy - 100.0).abs() < 1e-9);
        prop_assert!((r.wpm - r.raw_wpm).abs() < 1e-9);
        prop_assert_eq!(r.chars.incorrect + r.chars.extra + r.chars.missed, 0);
        prop_assert_eq!(r.chars.correct as usize, text.chars().filter(|c| *c != ' ').count());
        // Evenly spaced keys are as consistent as typing gets.
        if r.samples.len() >= 3 && gap_ms <= 200 {
            prop_assert!(r.consistency > 80.0, "consistency {}", r.consistency);
        }
        prop_assert_eq!(r.text, text);
    }

    #[test]
    fn accuracy_is_the_share_of_correct_keys(flags in prop::collection::vec(any::<bool>(), 0..200)) {
        let log: Vec<_> = flags.iter().enumerate().map(|(i, &correct)| typhra_core::Keystroke {
            t_ms: i as u32, key: Key::Char('a'), expected: Some('a'), correct,
        }).collect();
        let accuracy = stats::accuracy(&log);
        prop_assert!((0.0..=100.0).contains(&accuracy));
        if !flags.is_empty() {
            let share = 100.0 * flags.iter().filter(|f| **f).count() as f64 / flags.len() as f64;
            prop_assert!((accuracy - share).abs() < 1e-9);
        }
    }

    #[test]
    fn consistency_is_always_in_range(raws in prop::collection::vec(0.0f64..400.0, 0..120)) {
        let c = stats::consistency(&raws);
        prop_assert!((0.0..=100.0).contains(&c), "{}", c);
    }
}
