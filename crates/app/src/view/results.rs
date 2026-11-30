//! The results screen: the big numbers, the WPM chart, the detail row and what to do next.

use rune::tok::motion;
use rune::{Cx, El, Spring, Transition, col, el, row, text};
use rune_kit::RollingText;
use runetype_core::{EffectsLevel, Mode, PbOutcome, WordList};

use crate::state::{Outcome, Screen, State};
use crate::ui::Look;
use crate::view::chart;

/// One of the two headline numbers. It mounts showing zero and rolls up to its value when
/// the outcome's stage advances, like an odometer.
fn headline(look: &Look, key: &str, caption: &str, value: f64, suffix: &str, shown: bool, color: rune::Color) -> El {
    let font = look.mono_bold(64.0).lh(70.0);
    let now = if shown { value.round() } else { 0.0 };
    let label = format!("{now:.0}{suffix}");
    let number = if look.effects == EffectsLevel::Off {
        text(label).key(key.to_owned()).font(font).color(color)
    } else {
        RollingText::new(key, label).value(now).font(font).color(color).spring(Spring::new(0.55, 0.0)).stagger(0.03).build(&look.k)
    };
    col().gap(0.0).child(look.caption(caption)).child(number)
}

fn detail(look: &Look, key: &str, caption: &str, value: String, help: &str) -> El {
    col()
        .key(key.to_owned())
        .gap(2.0)
        .label(format!("{caption}: {value}. {help}"))
        .child(look.caption(caption))
        .child(text(value).font(look.mono(20.0)).color(look.t.text))
}

/// What the result means next to the best of its kind: a celebrated badge for a new best, a
/// quiet line otherwise.
fn standing(look: &Look, outcome: &Outcome) -> Option<El> {
    let t = &look.t;
    match outcome.pb {
        PbOutcome::Improved { previous } => {
            let gain = outcome.record.result.wpm - previous;
            let mut badge = row().key("pb-badge").role("status").px(12.0).h(26.0).center_y().radius(13.0).self_start();
            let mut ink = t.bg;
            if look.effects >= EffectsLevel::Full {
                // Liquid gold that flows for a moment and sets.
                badge = badge
                    .child(crate::gfx::metal(outcome.stage_at).key("pb-gold").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).radius(13.0));
                ink = rune::Color::BLACK.alpha(0.9);
            } else {
                badge = badge.fill(t.accent);
            }
            let badge = badge.child(text(format!("new best  +{gain:.1}")).font(look.mono_bold(12.0)).color(ink));
            Some(if look.effects == EffectsLevel::Off {
                badge
            } else {
                badge.transition(Transition::scale(0.6).combined(Transition::opacity())).transition_motion(motion::POP, motion::SNAP_EXIT)
            })
        }
        PbOutcome::Below { best } => Some(text(format!("best {best:.0}")).key("pb-line").font(look.mono(12.0)).color(t.sub)),
        PbOutcome::First => Some(text("first result for this test").key("pb-line").font(look.mono(12.0)).color(t.sub)),
        PbOutcome::Unranked => None,
    }
}

/// The burst around the WPM number on a new personal best: sparks that fly out and fade, and
/// at `Full` a ring that expands through them. Each piece simply has a different resting
/// place per stage and a spring to get there.
fn burst(look: &Look, stage: u8) -> Vec<El> {
    let t = &look.t;
    let (count, reach, size) = match look.effects {
        EffectsLevel::Off => return Vec::new(),
        EffectsLevel::Subtle => (8, 74.0, 4.0),
        EffectsLevel::Full => (14, 104.0, 5.0),
        EffectsLevel::Unhinged => (22, 140.0, 6.0),
    };
    let (out, alpha) = match stage {
        0 => (0.0, 0.0),
        1 => (1.0, 1.0),
        _ => (1.15, 0.0),
    };
    let centre = [86.0, 62.0];
    let mut pieces = Vec::new();
    for i in 0..count {
        let angle = i as f32 / count as f32 * std::f32::consts::TAU + 0.3;
        // Alternate lengths so the burst reads as sparks, not a dotted circle.
        let r = reach * if i % 2 == 0 { 1.0 } else { 0.68 } * out;
        pieces.push(
            el().key(format!("spark{i}"))
                .size(size, size)
                .radius(size / 2.0)
                .fill(t.accent)
                .absolute(centre[0] + angle.cos() * r - size / 2.0, centre[1] + angle.sin() * r - size / 2.0)
                .opacity(alpha)
                .motion(Spring::new(0.5, 0.18))
                .opacity_motion(Spring::new(if stage == 1 { 0.12 } else { 0.5 }, 0.0))
                .inert(),
        );
    }
    if look.effects >= EffectsLevel::Full {
        let d = if stage == 0 { 24.0 } else { reach * 2.6 };
        pieces.push(
            el().key("shockwave")
                .size(d, d)
                .radius(d / 2.0)
                .border(2.0, t.accent)
                .absolute(centre[0] - d / 2.0, centre[1] - d / 2.0)
                .opacity(if stage == 1 { 0.55 } else { 0.0 })
                .motion(Spring::new(0.7, 0.0))
                .opacity_motion(Spring::new(0.6, 0.0))
                .inert(),
        );
    }
    pieces
}

fn test_label(s: &State, outcome: &Outcome) -> String {
    let record = &outcome.record;
    let mut label = record.result.mode.label();
    if !record.word_list.is_empty() {
        label.push_str(&format!("  {}", WordList::display_name(&record.word_list)));
    }
    if record.punctuation {
        label.push_str("  punctuation");
    }
    if record.numbers {
        label.push_str("  numbers");
    }
    if s.settings.blind {
        label.push_str("  blind");
    }
    label
}

pub fn view(s: &State, cx: &mut Cx<State>, look: &Look) -> El {
    let Some(outcome) = &s.outcome else { return col().key("results").grow(1.0) };
    let t = &look.t;
    let r = &outcome.record.result;
    let shown = outcome.stage >= 1;
    let available = cx.layout_size("stage").map_or(960.0, |[w, _]| w);
    let chart_width = (available - 64.0 - 220.0).clamp(280.0, 760.0);

    let mut numbers = col().key("headlines").w(196.0).gap(14.0);
    let mut wpm = headline(look, "result-wpm", "wpm", r.wpm, "", shown, t.accent);
    if look.effects >= EffectsLevel::Full {
        // The live WPM readout flies here and grows into the result.
        wpm = wpm.matched("wpm-flight");
    }
    numbers = numbers.child(wpm).child(headline(look, "result-acc", "acc", r.accuracy, "%", shown, t.accent));
    if let Some(standing) = standing(look, outcome) {
        numbers = numbers.child(standing);
    }
    if outcome.pb.is_new_best() {
        numbers = numbers.children(burst(look, outcome.stage));
        if look.effects >= EffectsLevel::Full && outcome.stage >= 1 {
            // GPU sparkles around the number, on top of the spring burst.
            numbers =
                numbers.child(crate::gfx::sparkles(t.accent, outcome.stage_at).key("pb-sparkles").absolute(0.0, 18.0).size(150.0, 76.0));
        }
    }

    let top = row().items_center().gap(28.0).child(numbers).child(chart::results(look, &r.samples, chart_width, 230.0));

    let c = r.chars;
    let details = row()
        .key("details")
        .gap(44.0)
        .child(detail(look, "detail-test", "test", test_label(s, outcome), ""))
        .child(detail(look, "detail-raw", "raw", format!("{:.0}", r.raw_wpm), "Speed counting every key, right or wrong."))
        .child(detail(
            look,
            "detail-chars",
            "characters",
            format!("{}/{}/{}/{}", c.correct, c.incorrect, c.extra, c.missed),
            "Correct, incorrect, extra and missed.",
        ))
        .child(detail(look, "detail-consistency", "consistency", format!("{:.0}%", r.consistency), "How even your speed was."))
        .child(detail(look, "detail-time", "time", format!("{:.0}s", r.duration), ""));

    let mut actions = row().key("actions").gap(8.0).pt(6.0);
    actions = actions
        .child(look.chip("next-test", "next test", false).on_press(|s: &mut State| s.new_test()))
        .child(look.chip("repeat-test", "repeat test", false).on_press(|s: &mut State| s.restart()));
    if !r.keystrokes.is_empty() {
        actions = actions.child(look.chip("watch-replay", "watch replay", false).on_press(|s: &mut State| crate::replay::start(s, 1.0)));
        if cfg!(not(target_arch = "wasm32")) {
            let label = if s.export.is_some() { "rendering video…" } else { "export video" };
            actions = actions.child(look.chip("export-video", label, s.export.is_some()).on_press(crate::export::start));
        }
    }
    actions = actions.child(look.chip("see-stats", "all results", false).on_press(|s: &mut State| s.go(Screen::Stats)));

    let mut column = col().key("results").items_start().gap(26.0).child(top).child(details);
    if let Some(source) = &outcome.source {
        column = column.child(text(format!("— {source}")).key("quote-source").font(look.mono(12.0)).color(t.sub));
    }
    if r.mode == Mode::Zen || !outcome.kept {
        let note =
            if outcome.kept { "zen tests are saved but have no personal best" } else { "too short to count: this result was not saved" };
        column = column.child(text(note).key("result-note").font(look.mono(12.0)).color(t.sub));
    }
    column = column.child(actions);
    col().key("stage").w_full().grow(1.0).min_h(0.0).center().child(column)
}
