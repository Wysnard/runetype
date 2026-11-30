//! Line charts drawn with Rune's vector shapes: the results screen's WPM-over-time chart with
//! error markers, and the stats screen's trend lines.

use rune::tok::motion;
use rune::{Color, El, LineCap, Shape, Transition, canvas, el, text};
use runetype_core::{EffectsLevel, Sample};

use crate::ui::Look;

/// Space around the plot for the axis labels.
const LEFT: f32 = 38.0;
const RIGHT: f32 = 26.0;
const TOP: f32 = 10.0;
const BOTTOM: f32 = 24.0;

/// The largest axis value at or above `max`: a round number of `step`s, at least two.
pub fn nice_ceil(max: f64, step: f64) -> f64 {
    ((max / step).ceil().max(2.0)) * step
}

/// A step for axis ticks that gives at most about `target` labels over `span`.
pub fn tick_step(span: f64, target: usize) -> f64 {
    const STEPS: [f64; 12] = [1.0, 2.0, 5.0, 10.0, 15.0, 20.0, 30.0, 60.0, 120.0, 300.0, 600.0, 1200.0];
    let wanted = span / target.max(1) as f64;
    STEPS.iter().copied().find(|step| *step >= wanted).unwrap_or(span.max(1.0))
}

/// Where everything in a results chart goes, in the chart element's own points.
#[derive(Clone, Debug, PartialEq)]
pub struct Geometry {
    pub width: f32,
    pub height: f32,
    /// The top of the speed axis, in WPM.
    pub y_max: f64,
    /// The end of the time axis, in seconds.
    pub x_max: f64,
    pub wpm: Vec<[f32; 2]>,
    pub raw: Vec<[f32; 2]>,
    /// One marker per sample that had mistakes: its position and how many.
    pub errors: Vec<([f32; 2], u32)>,
    /// The top of the error axis.
    pub error_max: u32,
}

impl Geometry {
    pub fn new(samples: &[Sample], width: f32, height: f32) -> Geometry {
        let x_max = samples.last().map_or(1.0, |s| s.t).max(1.0);
        let peak = samples.iter().fold(0.0f64, |m, s| m.max(s.wpm).max(s.raw));
        let y_max = nice_ceil(peak, 20.0);
        let error_max = samples.iter().map(|s| s.errors).max().unwrap_or(0).max(1);
        let mut g = Geometry { width, height, y_max, x_max, wpm: Vec::new(), raw: Vec::new(), errors: Vec::new(), error_max };
        for s in samples {
            let x = g.x(s.t);
            g.wpm.push([x, g.y(s.wpm)]);
            g.raw.push([x, g.y(s.raw)]);
            if s.errors > 0 {
                let share = s.errors as f32 / error_max as f32;
                g.errors.push(([x, g.bottom() - share * g.plot_height()], s.errors));
            }
        }
        g
    }

    pub fn plot_width(&self) -> f32 {
        (self.width - LEFT - RIGHT).max(1.0)
    }

    pub fn plot_height(&self) -> f32 {
        (self.height - TOP - BOTTOM).max(1.0)
    }

    pub fn bottom(&self) -> f32 {
        TOP + self.plot_height()
    }

    /// The x of a time. The first sample closes at one second, so the axis starts there:
    /// the chart uses its whole width instead of leaving an empty first second.
    pub fn x(&self, t: f64) -> f32 {
        let start = if self.x_max > 1.0 { 1.0 } else { 0.0 };
        let share = ((t - start) / (self.x_max - start).max(1e-9)).clamp(0.0, 1.0);
        LEFT + share as f32 * self.plot_width()
    }

    pub fn y(&self, value: f64) -> f32 {
        let share = (value / self.y_max).clamp(0.0, 1.0);
        self.bottom() - share as f32 * self.plot_height()
    }

    /// Speed-axis gridlines: value and y.
    pub fn y_ticks(&self) -> Vec<(f64, f32)> {
        let step = self.y_max / 4.0;
        (0..=4).map(|i| (step * f64::from(i), self.y(step * f64::from(i)))).collect()
    }

    /// Time-axis labels: second and x.
    pub fn x_ticks(&self) -> Vec<(f64, f32)> {
        let step = tick_step(self.x_max, 8);
        let mut ticks = Vec::new();
        let mut t = if self.x_max > 1.0 { 1.0 } else { 0.0 };
        if step > 1.0 {
            ticks.push((t, self.x(t)));
            t = step;
        }
        while t <= self.x_max + 1e-9 {
            ticks.push((t, self.x(t)));
            t += step;
        }
        ticks
    }
}

fn line(points: &[[f32; 2]], width: f32, color: Color) -> Shape {
    match points {
        [] => Shape::new(),
        // A single sample has no line to draw; a dot shows it was measured.
        [p] => Shape::new().line(*p, *p, width * 2.0, LineCap::Round, color),
        _ => Shape::new().stroke(points.to_vec(), width, color),
    }
}

/// The results chart: WPM (accent) and per-second raw speed (quiet) over time, with a marker
/// for each second that had mistakes, read against the axis on the right.
pub fn results(look: &Look, samples: &[Sample], width: f32, height: f32) -> El {
    let t = &look.t;
    let g = Geometry::new(samples, width, height);
    let label = look.mono(10.0);
    let mut chart = el().key("chart").role("img").label("Words per minute over time").size(width, height);

    let mut grid = Shape::new();
    for (value, y) in g.y_ticks() {
        grid = grid.line([LEFT, y], [width - RIGHT, y], 1.0, LineCap::Butt, t.text.alpha(if value == 0.0 { 0.16 } else { 0.07 }));
        chart =
            chart.child(text(format!("{value:.0}")).font(label).color(t.sub).absolute(0.0, y - 7.0).w(LEFT - 8.0).align(rune::Align::End));
    }
    chart = chart.child(canvas(grid).key("chart-grid").size(width, height).absolute(0.0, 0.0));
    for (second, x) in g.x_ticks() {
        chart = chart.child(
            text(format!("{second:.0}")).font(label).color(t.sub).absolute(x - 14.0, g.bottom() + 6.0).w(28.0).align(rune::Align::Center),
        );
    }

    // At `Off` the chart is simply there; otherwise the lines draw themselves in.
    let draws = look.effects != EffectsLevel::Off;
    let traced = |e: El| if draws { e.transition(Transition::draw()).transition_motion(motion::DRIFT, motion::SNAP_EXIT) } else { e };
    chart = chart.child(traced(canvas(line(&g.raw, 1.5, t.sub.alpha(0.9))).key("chart-raw").size(width, height).absolute(0.0, 0.0)));
    chart = chart.child(traced(canvas(line(&g.wpm, 2.5, t.accent)).key("chart-wpm").size(width, height).absolute(0.0, 0.0)));

    if !g.errors.is_empty() {
        let mut marks = Shape::new();
        for ([x, y], _) in &g.errors {
            let r = 3.0;
            marks = marks.line([x - r, y - r], [x + r, y + r], 1.6, LineCap::Round, t.error).line(
                [x - r, y + r],
                [x + r, y - r],
                1.6,
                LineCap::Round,
                t.error,
            );
        }
        chart = chart.child(canvas(marks).key("chart-errors").size(width, height).absolute(0.0, 0.0));
        // The error axis: its top value at the plot's top right, zero at the bottom.
        chart = chart
            .child(text(g.error_max.to_string()).font(label).color(t.error).absolute(width - RIGHT + 8.0, TOP - 7.0))
            .child(text("0").font(label).color(t.error).absolute(width - RIGHT + 8.0, g.bottom() - 7.0));
    }
    chart
}

/// A small trend line for the stats screen: `values` in order, oldest first.
pub fn trend(look: &Look, key: &str, values: &[f64], color: Color, width: f32, height: f32) -> El {
    let t = &look.t;
    let pad = 6.0;
    let (lo, hi) = values.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| (lo.min(*v), hi.max(*v)));
    let span = (hi - lo).max(1.0);
    let n = values.len().max(2) as f32 - 1.0;
    let points: Vec<[f32; 2]> = values
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let x = pad + (width - 2.0 * pad) * i as f32 / n;
            let y = height - pad - (height - 2.0 * pad) * ((v - lo) / span) as f32;
            [x, y]
        })
        .collect();
    let baseline = Shape::new().line([pad, height - pad], [width - pad, height - pad], 1.0, LineCap::Butt, t.text.alpha(0.10));
    el().key(key.to_owned())
        .size(width, height)
        .child(canvas(baseline).size(width, height).absolute(0.0, 0.0))
        .child(canvas(line(&points, 2.0, color)).size(width, height).absolute(0.0, 0.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn samples(points: &[(f64, f64, f64, u32)]) -> Vec<Sample> {
        points.iter().map(|&(t, wpm, raw, errors)| Sample { t, wpm, raw, errors }).collect()
    }

    #[test]
    fn the_axis_tops_out_at_a_round_number_above_the_peak() {
        assert_eq!(nice_ceil(97.0, 20.0), 100.0);
        assert_eq!(nice_ceil(100.0, 20.0), 100.0);
        assert_eq!(nice_ceil(101.0, 20.0), 120.0);
        assert_eq!(nice_ceil(0.0, 20.0), 40.0, "an empty chart still has an axis");
    }

    #[test]
    fn tick_steps_keep_the_labels_few() {
        assert_eq!(tick_step(15.0, 8), 2.0);
        assert_eq!(tick_step(30.0, 8), 5.0);
        assert_eq!(tick_step(120.0, 8), 15.0);
        assert_eq!(tick_step(4.0, 8), 1.0);
    }

    #[test]
    fn points_stay_inside_the_plot_and_run_left_to_right() {
        let g = Geometry::new(
            &samples(&[(1.0, 40.0, 60.0, 0), (2.0, 55.0, 72.0, 2), (3.0, 61.0, 48.0, 0), (3.6, 63.0, 80.0, 1)]),
            600.0,
            200.0,
        );
        assert_eq!(g.y_max, 80.0);
        assert_eq!(g.x_max, 3.6);
        for p in g.wpm.iter().chain(&g.raw) {
            assert!(p[0] >= LEFT - 0.01 && p[0] <= 600.0 - RIGHT + 0.01, "{p:?}");
            assert!(p[1] >= TOP - 0.01 && p[1] <= g.bottom() + 0.01, "{p:?}");
        }
        assert!(g.wpm.windows(2).all(|w| w[0][0] < w[1][0]));
        assert_eq!(g.wpm[0][0], LEFT, "the first second sits on the left edge");
        assert!((g.wpm[3][0] - (600.0 - RIGHT)).abs() < 0.01, "the last sample sits on the right edge");
        // Faster is higher on screen: a smaller y.
        assert!(g.wpm[3][1] < g.wpm[0][1]);
    }

    #[test]
    fn errors_mark_only_the_seconds_that_had_them() {
        let g = Geometry::new(&samples(&[(1.0, 40.0, 60.0, 0), (2.0, 55.0, 72.0, 2), (3.0, 61.0, 48.0, 1)]), 600.0, 200.0);
        assert_eq!(g.errors.len(), 2);
        assert_eq!(g.error_max, 2);
        assert_eq!(g.errors[0].1, 2);
        // The second with the most mistakes reaches the top of the plot.
        assert!((g.errors[0].0[1] - TOP).abs() < 0.01);
        assert!(g.errors[1].0[1] > g.errors[0].0[1]);
    }

    #[test]
    fn a_chart_with_no_samples_is_still_well_formed() {
        let g = Geometry::new(&[], 400.0, 160.0);
        assert!(g.wpm.is_empty() && g.errors.is_empty());
        assert_eq!(g.y_ticks().len(), 5);
        assert!(g.x_ticks().iter().all(|(_, x)| x.is_finite()));
    }

    #[test]
    fn time_ticks_are_in_range_and_ascending() {
        for duration in [0.6, 1.0, 4.5, 15.0, 30.0, 60.0, 120.0, 600.0] {
            let g = Geometry::new(&samples(&[(duration, 50.0, 50.0, 0)]), 700.0, 220.0);
            let ticks = g.x_ticks();
            assert!(!ticks.is_empty() && ticks.len() <= 16, "{duration}: {}", ticks.len());
            assert!(ticks.windows(2).all(|w| w[0].0 < w[1].0 && w[0].1 <= w[1].1), "{duration}: {ticks:?}");
            assert!(ticks.iter().all(|(t, _)| *t <= duration.max(1.0) + 1e-9));
        }
    }
}
