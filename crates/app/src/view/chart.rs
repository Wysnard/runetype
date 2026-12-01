//! Bar charts drawn from plain elements: the results screen's word chart (one block per
//! word) and the stats screen's test-by-test trends.

use rune::{Anim, AnimExt, Color, Edge, El, LineCap, Shape, Spring, Transition, canvas, el, text};
use typhra_core::WordSpan;

use crate::keys;
use crate::state::{BarTip, State};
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

/// How a bar answers the pointer: its colour, and the dimming of the others, on this spring.
const HOVER_MOTION: Spring = Spring::new(0.14, 0.0);
/// How a word bar rises once its turn in the reveal comes: quick, with a little overshoot so
/// the row reads as springing up rather than being filled in.
const RISE_MOTION: Spring = Spring::new(0.46, 0.2);
/// The word chart's reveal, in seconds from its start. It waits for the typing screen to fade
/// (`REVEAL_START`), rules the baseline, then sweeps the bars up left to right: a bar starts
/// when the sweep reaches its left edge, so the wave crosses the plot at one speed however
/// wide the words are. The average line is ruled across once the first bars are up, and its
/// label comes last.
const REVEAL_START: f32 = 0.08;
const BASE_MOTION: Spring = Spring::new(0.3, 0.0);
const SWEEP_START: f32 = REVEAL_START + 0.06;
const SWEEP: f32 = 0.34;
const LABEL_AFTER: f32 = 0.22;
const AVERAGE_START: f32 = REVEAL_START + 0.24;
const AVERAGE_MOTION: Spring = Spring::new(0.5, 0.0);
const FADE_MOTION: Spring = Spring::new(0.2, 0.0);
/// The trend charts' entrance: the bars wait for their screen to show (`TREND_START`), then
/// come up one after another over `TREND_SWEEP`, each on `TREND_RISE`.
const TREND_START: f32 = 0.12;
const TREND_SWEEP: f32 = 0.4;
const TREND_RISE: Spring = Spring::new(0.42, 0.16);

/// A bar's colour: its own while nothing in its chart is pointed at, or while it is the one
/// pointed at; faded towards the page otherwise.
fn bar_fill(look: &Look, fill: Color, chart: &str, index: usize, tip: &Option<BarTip>) -> Color {
    if BarTip::on(tip, chart) && !BarTip::is(tip, chart, index) { look.t.bg.mix(fill, 0.3) } else { fill }
}

/// An invisible column over a bar, `left` to `right` and `height` tall, that lights the bar
/// and names it while the pointer is over it. It reaches across the gaps so thin bars are
/// easy to point at, and it ends where the next bar's begins.
fn hover_zone(key: String, tip: BarTip, left: f32, right: f32, height: f32) -> El {
    el().key(key).absolute(left, 0.0).size((right - left).max(1.0), height).transition(Transition::none()).on_hover_change(
        move |s: &mut State, inside, _tx: &mut rune::Tx| {
            if inside {
                s.pointer.bar_tip = Some(tip.clone());
            } else if s.pointer.bar_tip.as_ref().is_some_and(|t| t.anchor == tip.anchor) {
                s.pointer.bar_tip = None;
            }
        },
    )
}

/// "1 mistake", "3 mistakes", "no mistakes".
fn mistakes_label(n: u32) -> String {
    match n {
        0 => "no mistakes".to_owned(),
        1 => "1 mistake".to_owned(),
        n => format!("{n} mistakes"),
    }
}

/// What a word's label says: its speed and time, its slips, and how it stands against the
/// run's average.
pub fn word_detail(span: &WordSpan, average: f64) -> String {
    let delta = span.wpm.round() - average.round();
    let against = if delta.abs() < 1.0 {
        "on your average".to_owned()
    } else if delta > 0.0 {
        format!("{delta:.0} over your average")
    } else {
        format!("{:.0} under your average", -delta)
    };
    format!("{:.0} wpm · {:.2}s · {} · {against}", span.wpm, span.secs, mistakes_label(span.mistakes))
}

/// The word chart: the run as one block for each word. Wide is slow, tall is fast, and the
/// accent colour marks a word with a mistake in it. A dashed line sits at the run's average.
///
/// Nothing is drawn while `progress` is 0; once it leaves 0 the reveal plays through on its
/// own clock (see `REVEAL_START`), and at 1 the chart is simply there. Point at a bar and the
/// others dim while a label over it gives the word's numbers.
#[allow(clippy::too_many_arguments)]
pub fn words(s: &State, look: &Look, spans: &[WordSpan], average: f64, width: f32, height: f32, progress: f32) -> El {
    const CHART: &str = keys::WORD_CHART;
    let t = &look.t;
    let plot = (width - AVERAGE_ROOM).max(120.0);
    let bars = word_bars(spans, average, plot, height);
    let top = spans.iter().fold(average, |m, w| m.max(w.wpm)).max(1.0);
    let mut chart = el()
        .key(CHART)
        .transition(Transition::none())
        .role("img")
        .label("Each word of the run: wide is slow, tall is fast, the accent colour marks a mistake")
        .size(width, height + WORD_LABELS);
    let last = spans.len().saturating_sub(1);
    // Every piece has two states, absent and there, and one commit takes them all from the
    // first to the second: each then starts after its own delay. Once the reveal is over the
    // delays are dropped, so a later change (a resized window) is not staggered.
    let there = progress > 0.0;
    let revealing = progress < 1.0;
    let after = |spring: Spring, delay: f32| -> Anim {
        let spring = look.spring(spring);
        if revealing { spring.delay(delay) } else { spring.into() }
    };
    let turn = |x: f32| SWEEP_START + SWEEP * (x / plot).clamp(0.0, 1.0);
    for (i, (span, [x, w, h])) in spans.iter().zip(&bars).enumerate() {
        let fill = if span.mistakes > 0 { t.accent } else { t.text };
        // The bar springs to its full height, its foot staying on the baseline.
        let visible = if there { *h } else { 0.0 };
        let bar = el()
            .key(keys::word_bar(i))
            .absolute(*x, height - visible)
            .size(*w, visible)
            .motion(look.spring(HOVER_MOTION))
            .frame_motion(after(RISE_MOTION, turn(*x)))
            .transition(Transition::none())
            .fill(bar_fill(look, fill, CHART, i, &s.pointer.bar_tip))
            .inert();
        chart = chart.child(bar);

        // The zone splits each gap between neighbours and covers the labels under the bars.
        let left = if i == 0 { 0.0 } else { (bars[i - 1][0] + bars[i - 1][1] + x) / 2.0 };
        let right = if i == last { x + w } else { (x + w + bars[i + 1][0]) / 2.0 };
        let tip = BarTip {
            chart: CHART.to_owned(),
            index: i,
            anchor: keys::word_bar_hover(i),
            title: span.word.clone(),
            detail: word_detail(span, average),
        };
        chart = chart.child(hover_zone(keys::word_bar_hover(i), tip, left, right, height + WORD_LABELS));
    }
    chart = chart.child(
        el().key(keys::CHART_BASE)
            .transition(Transition::none())
            .absolute(0.0, height)
            .size(if there { plot } else { 0.0 }, 2.0)
            .frame_motion(after(BASE_MOTION, REVEAL_START))
            .fill(t.text)
            .inert(),
    );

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
        // It comes in as its bar gets near its height.
        chart = chart.child(
            text(span.word.clone())
                .key(keys::word_bar_label(i))
                .font(font)
                .color(color)
                .absolute(*x, height + 8.0)
                .transition(Transition::none())
                .opacity(if there { 1.0 } else { 0.0 })
                .opacity_motion(after(FADE_MOTION, turn(*x) + LABEL_AFTER))
                .inert(),
        );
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
    // The line is ruled from the left: a window over the dashes widens to show them.
    let ruled = el()
        .key(keys::CHART_AVERAGE)
        .transition(Transition::none())
        .absolute(0.0, 0.0)
        .size(if there { width } else { 0.0 }, height)
        .frame_motion(after(AVERAGE_MOTION, AVERAGE_START))
        .clip_rounded(0.0)
        .inert()
        .child(canvas(dashes).transition(Transition::none()).size(width, height).absolute(0.0, 0.0));
    chart.child(ruled).child(
        text(format!("your average, {average:.0}"))
            .key(keys::CHART_AVERAGE_LABEL)
            .font(look.ui(12.0))
            .color(t.sub)
            .absolute(width - AVERAGE_ROOM, y - 20.0)
            .w(AVERAGE_ROOM)
            .align(rune::Align::End)
            .transition(Transition::none())
            .opacity(if there { 1.0 } else { 0.0 })
            .opacity_motion(after(FADE_MOTION, AVERAGE_START + AVERAGE_MOTION.duration * 0.7))
            .inert(),
    )
}

/// The stats screen's trends: one bar per test, oldest first, between `lo` and `hi`, with
/// a dashed line at `average`. With `mark_best` the tallest bar is in the accent colour and
/// named. `tips` holds each bar's label, (title, detail), shown over it while pointed at.
///
/// The bars come up from the baseline one after another, oldest first, as the screen comes in.
#[allow(clippy::too_many_arguments)]
pub fn bars(
    s: &State,
    look: &Look,
    key: &str,
    values: &[f64],
    tips: &[(String, String)],
    (lo, hi): (f64, f64),
    average: f64,
    mark_best: bool,
    width: f32,
    height: f32,
) -> El {
    let t = &look.t;
    let gap = if values.len() > 40 { 2.0 } else { 4.0 };
    let n = values.len().max(1) as f32;
    let w = ((width - gap * (n - 1.0)) / n).max(1.0);
    let span = (hi - lo).max(1e-9);
    let rise = |v: f64| (height * ((v - lo) / span).clamp(0.02, 1.0) as f32).round();
    let best = values.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).map(|(i, _)| i).filter(|_| mark_best);
    let last = values.len().saturating_sub(1);
    // Room above the bars for the best one's label.
    let head = 20.0;
    let mut chart = el().key(key.to_owned()).size(width, height + head + 2.0);
    // The bars stand in a window that ends at the baseline, so one coming up from below
    // shows a clean top edge the whole way.
    let mut plot = el().absolute(0.0, 0.0).size(width, head + height).clip_rounded(0.0).inert();
    let turn = |i: usize| TREND_START + TREND_SWEEP * i as f32 / last.max(1) as f32;
    for (i, v) in values.iter().enumerate() {
        let (x, h) = (i as f32 * (w + gap), rise(*v));
        let fill = if best == Some(i) { t.accent } else { t.text };
        let mut bar = el()
            .key(keys::trend_bar(key, i))
            .absolute(x, head + height - h)
            .size(w, h)
            .fill(bar_fill(look, fill, key, i, &s.pointer.bar_tip))
            .motion(look.spring(HOVER_MOTION))
            .inert();
        if look.moves() {
            // It slides up whole from under the baseline, where the plot's clip hides it.
            bar = bar
                .transition(Transition::asymmetric(Transition::move_edge(Edge::Bottom), Transition::opacity()))
                .transition_motion(look.spring(TREND_RISE), look.spring(Spring::new(0.12, 0.0)))
                .enter_delay(turn(i));
        }
        plot = plot.child(bar);
        if let Some((title, detail)) = tips.get(i) {
            let tip =
                BarTip { chart: key.to_owned(), index: i, anchor: keys::trend_hover(key, i), title: title.clone(), detail: detail.clone() };
            let left = if i == 0 { 0.0 } else { x - gap / 2.0 };
            let right = if i == last { x + w } else { x + w + gap / 2.0 };
            chart = chart.child(hover_zone(keys::trend_hover(key, i), tip, left, right, head + height + 2.0));
        }
        if best == Some(i) {
            let label = format!("your best, {v:.0}");
            let room = 110.0;
            // Named once its bar is up.
            chart = chart.child(
                text(label)
                    .font(look.ui(12.0))
                    .color(t.accent)
                    .absolute((x + w - room).max(0.0), head + height - h - 19.0)
                    .w(room)
                    .align(if x + w >= room { rune::Align::End } else { rune::Align::Start })
                    .transition(Transition::opacity())
                    .enter_delay(if look.moves() { turn(i) + TREND_RISE.duration * 0.6 } else { 0.0 })
                    .inert(),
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
    let mut average = canvas(dashes).size(width, head + height).absolute(0.0, 0.0).inert();
    if look.moves() {
        // The line is drawn across, dash by dash, as the bars come up under it.
        average = average
            .transition(Transition::asymmetric(Transition::draw(), Transition::opacity()))
            .transition_motion(look.spring(Spring::new(TREND_SWEEP + TREND_RISE.duration, 0.0)), look.spring(Spring::new(0.12, 0.0)))
            .enter_delay(TREND_START);
    }
    chart.child(plot).child(el().absolute(0.0, head + height).size(width, 2.0).fill(t.text).inert()).child(average)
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
