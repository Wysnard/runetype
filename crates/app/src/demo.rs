//! Scripted typing for scenes and tests: plays a test through the real engine at a chosen
//! pace, so headless snapshots (`--scene results`) and UI tests show real results rather
//! than hand-made fixtures.

use runetype_core::{Mode, Phase, Rng};

use crate::state::{Screen, State};

/// A simulated typist.
#[derive(Clone, Copy, Debug)]
pub struct Typist {
    /// Target speed in words per minute.
    pub wpm: f64,
    /// Chance of hitting a wrong key instead of the right one, `0.0..1.0`.
    pub error_rate: f64,
    /// Whether a wrong key is noticed and fixed with a backspace.
    pub corrects: bool,
    pub seed: u64,
}

impl Typist {
    pub fn new(wpm: f64) -> Typist {
        Typist { wpm, error_rate: 0.03, corrects: true, seed: 11 }
    }

    pub fn flawless(wpm: f64) -> Typist {
        Typist { wpm, error_rate: 0.0, corrects: true, seed: 11 }
    }
}

/// Types the current test from where it stands until it finishes, or until `stop_after`
/// seconds of typing when given. Time runs on the state's clock, which is advanced past the
/// last key. Returns the clock when it stopped.
pub fn play(s: &mut State, typist: Typist, stop_after: Option<f64>) -> f64 {
    let mut rng = Rng::new(typist.seed);
    let base_gap = 60.0 / (typist.wpm.max(1.0) * 5.0);
    let start = s.clock;
    let mut now = start;
    let key = |s: &mut State, now: &mut f64, rng: &mut Rng| {
        // Uneven gaps, as real typing has: between 60% and 140% of the average.
        *now += base_gap * (0.6 + 0.8 * rng.unit());
        s.clock = *now;
        s.last_key = *now;
    };
    for _ in 0..200_000 {
        if s.session.phase == Phase::Finished || stop_after.is_some_and(|limit| now - start >= limit) {
            break;
        }
        if s.session.tick(now + base_gap) {
            now += base_gap;
            break;
        }
        let Some(expected) = s.session.expected() else {
            // Zen has no target: type a few words and stop.
            for c in "free typing has no target ".chars() {
                key(s, &mut now, &mut rng);
                s.session.on_char(c, now);
            }
            if now - start > 6.0 {
                s.session.finish(now);
            }
            continue;
        };
        if expected != ' ' && rng.chance(typist.error_rate) {
            key(s, &mut now, &mut rng);
            let wrong = if expected == 'x' { 'z' } else { 'x' };
            s.session.on_char(wrong, now);
            if typist.corrects && s.session.phase == Phase::Running {
                key(s, &mut now, &mut rng);
                s.session.on_backspace(false, now);
            } else {
                continue;
            }
        }
        key(s, &mut now, &mut rng);
        s.session.on_char(expected, now);
    }
    s.clock = now;
    now
}

/// Plays the current test to its end and shows the result, as finishing it by hand would.
pub fn finish(s: &mut State, typist: Typist) {
    play(s, typist, None);
    if s.session.phase == Phase::Finished && s.screen == Screen::Typing {
        s.complete();
    }
}

/// Fills the history with a spread of earlier results so the stats screen has something to
/// show: several modes, speeds drifting upward, a few slips.
pub fn seed_history(s: &mut State, tests: usize) {
    let modes = [Mode::Time(15), Mode::Words(25), Mode::Time(30), Mode::Words(10), Mode::Time(15), Mode::Words(50)];
    for i in 0..tests {
        let mode = modes[i % modes.len()];
        s.settings.set_mode(mode);
        s.new_test();
        let wpm = 52.0 + i as f64 * 1.7 + if i % 3 == 0 { 6.0 } else { 0.0 };
        finish(s, Typist { wpm, error_rate: 0.02 + 0.01 * (i % 4) as f64, corrects: i % 5 != 0, seed: 100 + i as u64 });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_simulated_test_lands_near_its_target_speed() {
        let mut s = State::ephemeral(3);
        s.update_settings(|x| x.set_mode(Mode::Words(50)));
        finish(&mut s, Typist::flawless(80.0));
        let r = &s.outcome.as_ref().unwrap().record.result;
        assert!((r.wpm - 80.0).abs() < 8.0, "{}", r.wpm);
        assert_eq!(r.accuracy, 100.0);
        assert_eq!(s.screen, Screen::Results);
    }

    #[test]
    fn a_time_test_plays_to_its_limit() {
        let mut s = State::ephemeral(3);
        s.update_settings(|x| x.set_mode(Mode::Time(15)));
        finish(&mut s, Typist { error_rate: 0.1, ..Typist::new(70.0) });
        let r = &s.outcome.as_ref().unwrap().record.result;
        assert_eq!(r.duration, 15.0);
        assert!(r.accuracy < 100.0 && r.accuracy > 75.0, "{}", r.accuracy);
    }

    #[test]
    fn playing_can_stop_midway() {
        let mut s = State::ephemeral(3);
        play(&mut s, Typist::flawless(60.0), Some(3.0));
        assert_eq!(s.session.phase, Phase::Running);
        assert!(s.session.cursor.word > 0);
    }

    #[test]
    fn seeding_fills_the_history_and_sets_bests() {
        let mut s = State::ephemeral(3);
        seed_history(&mut s, 12);
        assert_eq!(s.history.results.len(), 12);
        assert!(s.history.bests().len() >= 4);
        assert!(!s.heatmap.is_empty());
    }
}
