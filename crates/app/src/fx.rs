//! The motion language's hidden state: *heat*, a flow meter that rises with sustained fast,
//! clean typing and cools when you pause or slip (CONCEPT.md §3). Views read it to scale the
//! caret's glow and, at higher effects levels, the background.

/// Heat loses half its value every this many seconds without a key.
const HALF_LIFE: f64 = 1.2;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Heat {
    value: f32,
    /// When `value` was last written; it has been cooling since.
    at: f64,
}

impl Heat {
    /// The level right now, `0.0..=1.0`. Cooling is exponential, so it never cuts off: the
    /// screen breathes out rather than switching off.
    pub fn level(&self, now: f64) -> f32 {
        let dt = (now - self.at).max(0.0);
        self.value * 0.5f64.powf(dt / HALF_LIFE) as f32
    }

    /// A correct key, `gap` seconds after the previous one. Faster keys add more, so the
    /// level it settles at tracks speed: about 0.25 at 40 WPM and saturating near 100 WPM.
    pub fn on_correct(&mut self, now: f64, gap: f64) {
        let speed = (1.0 - ((gap - 0.08) / 0.32).clamp(0.0, 1.0)) as f32;
        let gain = 0.02 + 0.07 * speed;
        self.set(now, self.level(now) + gain);
    }

    /// A wrong key costs a chunk rather than everything, so one slip dents a streak without
    /// erasing it.
    pub fn on_error(&mut self, now: f64) {
        self.set(now, self.level(now) * 0.55);
    }

    pub fn reset(&mut self) {
        *self = Heat::default();
    }

    fn set(&mut self, now: f64, value: f32) {
        self.value = value.clamp(0.0, 1.0);
        self.at = now;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(gap: f64, keys: usize) -> (Heat, f64) {
        let mut heat = Heat::default();
        let mut now = 0.0;
        for _ in 0..keys {
            now += gap;
            heat.on_correct(now, gap);
        }
        (heat, now)
    }

    #[test]
    fn faster_typing_runs_hotter() {
        // 12 characters a word-minute: 100 WPM is a key every 0.12 s, 40 WPM every 0.3 s.
        let (fast, at_fast) = typed(0.12, 200);
        let (slow, at_slow) = typed(0.3, 200);
        assert!(fast.level(at_fast) > 0.9, "{}", fast.level(at_fast));
        let slow_level = slow.level(at_slow);
        assert!((0.1..0.5).contains(&slow_level), "{slow_level}");
    }

    #[test]
    fn heat_cools_by_half_each_half_life_and_never_goes_negative() {
        let (heat, now) = typed(0.1, 200);
        let hot = heat.level(now);
        assert!((heat.level(now + HALF_LIFE) - hot / 2.0).abs() < 1e-4);
        assert!(heat.level(now + 600.0) >= 0.0);
        assert!(heat.level(now + 600.0) < 1e-6);
        // A clock that steps back doesn't heat things up.
        assert!(heat.level(now - 5.0) <= hot + 1e-6);
    }

    #[test]
    fn an_error_dents_the_streak_without_erasing_it() {
        let (mut heat, now) = typed(0.1, 200);
        let before = heat.level(now);
        heat.on_error(now);
        let after = heat.level(now);
        assert!(after < before * 0.6 && after > before * 0.4, "{before} -> {after}");
    }

    #[test]
    fn the_level_stays_in_range() {
        let (heat, now) = typed(0.01, 5000);
        assert!(heat.level(now) <= 1.0);
        let mut cold = Heat::default();
        cold.on_error(1.0);
        assert_eq!(cold.level(1.0), 0.0);
    }
}
