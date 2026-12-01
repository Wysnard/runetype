//! Bar charts drawn from plain elements: the results screen's word chart (one block per
//! word) and the stats screen's test-by-test trends.

use rune::{El, LineCap, Shape, canvas, el, text};
use typhra_core::WordSpan;

use crate::ui::Look;

/// Room under the word chart for the labels of the words worth a look.
pub const WORD_LABELS: f32 = 26.0;
/// Room to the right of the bars for the average line's label.
const AVERAGE_ROOM: f32 = 130.0;

/// Where each bar of the word chart goes: `[x, width, height]` per word, in points, for
/// bars standing on a baseline `height` tall and `width` wide in all. A bar's width is the
/// word's share of the time; its height is its speed against the fastest (or the average,
/// when that is higher).
pub fn word_bars(spans: &[WordSpan], average: f64, width: f32, height: f32) -> Vec<[f32; 3]> {
    let gap = match spans.len() {
        0..=60 => 3.0,
        61..=120 => 2.0,
        _ => 1.0,
    };
    let total: f64 = spans.iter().map(|w| w.secs).sum();
    let top = spans.iter().fold(average, |m, w| m.max(w.wpm)).max(1.0);
    let room = (width - gap * spans.len().saturating_sub(1) as f32).max(1.0);
    let mut x = 0.0;
    let mut bars = Vec::with_capacity(spans.len());
    for span in spans {
        let w = (room * (span.secs / total.max(1e-9)) as f32).max(1.0);
        let h = (height * (span.wpm / top) as f32).clamp(2.0, height);
        bars.push([x, w, h]);
        x += w + gap;
    }
    bars
}

/// The word chart: the run as one block for each word. Wide is slow, tall is fast, and the
/// accent colour marks a word with a mistake in it. A dashed line sits at the run's average.
pub fn words(look: &Look, spans: &[WordSpan], average: f64, width: f32, height: f32, progress: f32) -> El {
    let t = &look.t;
    let plot = (width - AVERAGE_ROOM).max(120.0);
    let bars = word_bars(spans, average, plot, height);
    let top = spans.iter().fold(average, |m, w| m.max(w.wpm)).max(1.0);
    let mut chart = el()
        .key("chart")
        .transition(rune::Transition::none())
        .role("img")
        .label("Each word of the run: wide is slow, tall is fast, the accent colour marks a mistake")
        .size(width, height + WORD_LABELS);
    for (i, (span, [x, w, h])) in spans.iter().zip(&bars).enumerate() {
        let fill = if span.mistakes > 0 { t.accent } else { t.text };
        // Each bar rises in four solid blocks, starting progressively later across the plot.
        let delay = 0.75 * i as f32 / spans.len().saturating_sub(1).max(1) as f32;
        let blocks = (1.0 + (progress - delay) * 16.0).floor().clamp(0.0, 4.0);
        let visible = h * blocks / 4.0;
        let bar = el()
            .key(format!("bar{i}"))
            .absolute(*x, height - visible)
            .size(*w, visible)
            .motion(rune::Spring::NONE)
            .transition(rune::Transition::none())
            .fill(fill);
        chart = chart.child(bar);
    }
    chart = chart.child(el().key("chart-base").transition(rune::Transition::none()).absolute(0.0, height).size(plot, 2.0).fill(t.text));

    // Name the words worth a look: every slip, and the slowest word. A label that would run
    // into the one before it is left out.
    let slowest = spans.iter().enumerate().min_by(|a, b| a.1.wpm.total_cmp(&b.1.wpm)).map(|(i, _)| i);
    let font = look.mono(12.0);
    let mut free_from = 0.0;
    for (i, (span, [x, _, _])) in spans.iter().zip(&bars).enumerate() {
        if span.mistakes == 0 && slowest != Some(i) {
            continue;
        }
        let room = span.word.chars().count() as f32 * 7.4;
        if *x < free_from || x + room > width {
            continue;
        }
        let color = if span.mistakes > 0 { t.accent } else { t.text };
        chart = chart.child(text(span.word.clone()).key(format!("bar-label{i}")).font(font).color(color).absolute(*x, height + 8.0));
        free_from = x + room + 12.0;
    }

    // The average: dashes across the bars and on to its label at the right edge.
    let y = (height - height * (average / top) as f32).round();
    let mut dashes = Shape::new();
    let mut x = 0.0;
    while x < width {
        dashes = dashes.line([x, y], [(x + 6.0).min(width), y], 2.0, LineCap::Butt, t.sub);
        x += 11.0;
    }
    chart.child(canvas(dashes).key("chart-average").transition(rune::Transition::none()).size(width, height).absolute(0.0, 0.0)).child(
        text(format!("your average, {average:.0}"))
            .font(look.ui(12.0))
            .color(t.sub)
            .absolute(width - AVERAGE_ROOM, y - 20.0)
            .w(AVERAGE_ROOM)
            .align(rune::Align::End),
    )
}

/// The stats screen's trends: one bar per test, oldest first, between `lo` and `hi`, with
/// a dashed line at `average`. With `mark_best` the tallest bar is in the accent colour and
/// named.
#[allow(clippy::too_many_arguments)]
pub fn bars(look: &Look, key: &str, values: &[f64], lo: f64, hi: f64, average: f64, mark_best: bool, width: f32, height: f32) -> El {
    let t = &look.t;
    let gap = if values.len() > 40 { 2.0 } else { 4.0 };
    let n = values.len().max(1) as f32;
    let w = ((width - gap * (n - 1.0)) / n).max(1.0);
    let span = (hi - lo).max(1e-9);
    let rise = |v: f64| (height * ((v - lo) / span).clamp(0.02, 1.0) as f32).round();
    let best = values.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).map(|(i, _)| i).filter(|_| mark_best);
    // Room above the bars for the best one's label.
    let head = 20.0;
    let mut chart = el().key(key.to_owned()).size(width, height + head + 2.0);
    for (i, v) in values.iter().enumerate() {
        let (x, h) = (i as f32 * (w + gap), rise(*v));
        let fill = if best == Some(i) { t.accent } else { t.text };
        chart = chart.child(el().key(format!("{key}-bar{i}")).absolute(x, head + height - h).size(w, h).fill(fill));
        if best == Some(i) {
            let label = format!("your best, {v:.0}");
            let room = 110.0;
            chart = chart.child(
                text(label)
                    .font(look.ui(12.0))
                    .color(t.accent)
                    .absolute((x + w - room).max(0.0), head + height - h - 19.0)
                    .w(room)
                    .align(if x + w >= room { rune::Align::End } else { rune::Align::Start }),
            );
        }
    }
    let y = head + height - rise(average);
    let mut dashes = Shape::new();
    let mut x = 0.0;
    while x < width {
        dashes = dashes.line([x, y], [(x + 6.0).min(width), y], 2.0, LineCap::Butt, t.sub);
        x += 11.0;
    }
    chart
        .child(el().absolute(0.0, head + height).size(width, 2.0).fill(t.text))
        .child(canvas(dashes).size(width, head + height).absolute(0.0, 0.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn span(secs: f64, wpm: f64, mistakes: u32) -> WordSpan {
        WordSpan { word: "word".into(), secs, wpm, mistakes }
    }

    #[test]
    fn a_slow_word_is_wide_and_a_fast_word_is_tall() {
        let bars = word_bars(&[span(1.0, 60.0, 0), span(3.0, 20.0, 1)], 40.0, 403.0, 100.0);
        // 400 points of bars and a 3-point gap: a quarter and three quarters of the time.
        assert_eq!(bars[0], [0.0, 100.0, 100.0]);
        assert_eq!(bars[1][0], 103.0);
        assert!((bars[1][1] - 300.0).abs() < 0.01);
        assert!((bars[1][2] - 100.0 / 3.0).abs() < 0.01);
    }

    #[test]
    fn bars_never_vanish_or_overshoot() {
        // The average can be higher than every word; a very slow word still shows.
        let bars = word_bars(&[span(1.0, 1.0, 0), span(1.0, 50.0, 0)], 100.0, 200.0, 80.0);
        assert!(bars.iter().all(|[_, w, h]| *w >= 1.0 && *h >= 2.0 && *h <= 80.0), "{bars:?}");
        assert!(word_bars(&[], 60.0, 200.0, 80.0).is_empty());
    }
}
