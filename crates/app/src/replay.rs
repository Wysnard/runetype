//! Replaying a finished test from its keystroke log: the same words, the same keys at the
//! same moments (or 2× / 4× faster), through the same code path as live typing, so every
//! effect and sound plays as it did. Nothing is recorded while a replay runs.

use std::time::Duration;

use rune::Tx;
use runetype_core::{Keystroke, Mode, TestSession};

use crate::state::{Screen, State};

/// Speeds the replay bar offers.
pub const SPEEDS: [f64; 3] = [1.0, 2.0, 4.0];
/// How long the finished text stays on screen before the results come back.
const LINGER: f64 = 0.8;

#[derive(Clone, Debug)]
pub struct Replay {
    events: Vec<Keystroke>,
    /// The next event to apply.
    next: usize,
    /// The test's own length, in seconds.
    duration: f64,
    pub speed: f64,
    /// The frame clock at which test time was `offset`: changing speed re-anchors here so
    /// the replay carries on from where it is instead of jumping.
    anchor: f64,
    offset: f64,
    /// Set on the first `step`, when the frame clock is known.
    started: bool,
}

impl Replay {
    /// How far into the recorded test the replay is, in seconds of test time.
    pub fn time(&self, clock: f64) -> f64 {
        if self.started { self.offset + (clock - self.anchor) * self.speed } else { 0.0 }
    }

    /// `0.0..=1.0` through the recording.
    pub fn progress(&self, clock: f64) -> f64 {
        if self.duration > 0.0 { (self.time(clock) / self.duration).clamp(0.0, 1.0) } else { 1.0 }
    }
}

/// Starts replaying the last result at `speed` times real time. Does nothing when there is
/// no result or its keystroke log was not kept.
pub fn start(s: &mut State, speed: f64) {
    let Some(outcome) = &s.outcome else { return };
    let result = &outcome.record.result;
    if result.keystrokes.is_empty() {
        return;
    }
    let session = match result.mode {
        Mode::Zen => TestSession::zen(outcome.options),
        mode => TestSession::text(mode, &result.text, outcome.options),
    };
    let replay = Replay {
        events: result.keystrokes.clone(),
        next: 0,
        duration: result.duration,
        speed,
        anchor: s.clock,
        offset: 0.0,
        started: false,
    };
    s.session = session;
    s.screen = Screen::Typing;
    s.heat.reset();
    s.shake = None;
    s.zap = None;
    s.flash = None;
    s.chrome_hidden = false;
    s.replay = Some(replay);
    s.refresh_live(true);
}

/// Changes the speed of a running replay without losing its place.
pub fn set_speed(s: &mut State, speed: f64) {
    let clock = s.clock;
    if let Some(replay) = &mut s.replay {
        replay.offset = replay.time(clock);
        replay.anchor = clock;
        replay.speed = speed;
    }
}

/// Stops a replay and goes back to the result it was replaying.
pub fn stop(s: &mut State) {
    if s.replay.take().is_some() {
        s.screen = Screen::Results;
        s.heat.reset();
        s.shake = None;
        s.zap = None;
        s.flash = None;
    }
}

/// Advances a running replay to the frame clock, applying every key that is due. Returns
/// whether the view must rebuild.
pub fn step(s: &mut State, clock: f64, tx: &mut Tx) -> bool {
    let Some(mut replay) = s.replay.take() else { return false };
    if s.screen != Screen::Typing {
        // The user went elsewhere: the replay is over.
        return true;
    }
    if !replay.started {
        replay.started = true;
        replay.anchor = clock;
    }
    let now = replay.time(clock);
    let mut changed = false;
    while let Some(event) = replay.events.get(replay.next).copied() {
        let at = f64::from(event.t_ms) / 1000.0;
        if at > now {
            break;
        }
        crate::input::feed(s, event.key, at, tx);
        replay.next += 1;
        changed = true;
    }
    if replay.next >= replay.events.len() && now >= replay.duration + LINGER * replay.speed {
        s.replay = Some(replay);
        stop(s);
        return true;
    }
    s.replay = Some(replay);
    s.refresh_live(false);
    if s.settings.effects == runetype_core::EffectsLevel::Off && changed {
        tx.instant();
    }
    // A frame's worth: the replay is smooth without waking faster than the display.
    tx.wake_after(Duration::from_millis(8));
    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::{Typist, finish};

    #[test]
    fn a_replay_time_follows_the_clock_at_its_speed_and_survives_a_speed_change() {
        let mut replay = Replay { events: Vec::new(), next: 0, duration: 10.0, speed: 2.0, anchor: 100.0, offset: 0.0, started: true };
        assert_eq!(replay.time(101.0), 2.0);
        assert_eq!(replay.progress(102.5), 0.5);
        // Re-anchor as `set_speed` does.
        replay.offset = replay.time(102.0);
        replay.anchor = 102.0;
        replay.speed = 1.0;
        assert_eq!(replay.time(102.0), 4.0, "no jump at the change");
        assert_eq!(replay.time(103.0), 5.0);
        assert_eq!(replay.progress(500.0), 1.0);
    }

    #[test]
    fn starting_needs_a_result_with_a_log() {
        let mut s = State::ephemeral(2);
        start(&mut s, 1.0);
        assert!(s.replay.is_none());
        finish(&mut s, Typist::flawless(70.0));
        s.outcome.as_mut().unwrap().record.result.keystrokes.clear();
        start(&mut s, 1.0);
        assert!(s.replay.is_none());
        assert_eq!(s.screen, Screen::Results);
    }

    #[test]
    fn starting_resets_the_text_and_stopping_returns_to_the_result() {
        let mut s = State::ephemeral(2);
        s.update_settings(|x| x.set_mode(Mode::Words(10)));
        finish(&mut s, Typist::new(70.0));
        let typed = s.outcome.as_ref().unwrap().record.result.text.clone();
        let stored = s.history.results.len();
        start(&mut s, 2.0);
        assert_eq!(s.screen, Screen::Typing);
        assert!(s.session.events.is_empty());
        let target: Vec<String> = s.session.words.iter().map(|w| w.text()).collect();
        assert_eq!(target.join(" "), typed);
        stop(&mut s);
        assert_eq!(s.screen, Screen::Results);
        assert_eq!(s.history.results.len(), stored, "a replay is never recorded");
    }
}
