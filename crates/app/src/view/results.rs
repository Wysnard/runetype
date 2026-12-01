//! The results screen: the word chart first, then the numbers in one ruled row, then what
//! to do next as underlined text.

use rune::{Cx, El, Spring, col, el, row, text};
use typhra_core::{EffectsLevel, Mode, PbOutcome, WordList};

use crate::state::{Outcome, State};
use crate::ui::Look;
use crate::view::chart;

/// One column of the ruled row: a caption over a big numeral, with a rule down its left.
fn column(look: &Look, width: f32, caption: El, number: El) -> El {
    col().w(width).gap(2.0).pl(14.0).border_sides([0.0, 0.0, 0.0, 2.0], look.t.text).child(caption).child(number)
}

/// What the result means next to the best of its kind, said in a sentence under the
/// number. A new best is in the accent colour.
fn standing(look: &Look, outcome: &Outcome) -> Option<El> {
    let t = &look.t;
    let quiet = |line: String| Some(text(line).key("pb-line").font(look.ui(14.0)).color(t.sub));
    match outcome.pb {
        PbOutcome::Improved { .. } => {
            Some(text("Your best for this test.").key("pb-badge").role("status").font(look.ui(14.0)).color(t.accent))
        }
        PbOutcome::Below { best } => quiet(format!("Your best is {best:.0}.")),
        PbOutcome::First => quiet("Your first result for this test.".to_owned()),
        PbOutcome::Unranked => None,
    }
}

/// The burst around the WPM number on a new personal best: sparks that fly out and fade, and
/// at `Unhinged` a ring that expands through them. Each piece simply has a different resting
/// place per stage and a spring to get there.
fn burst(look: &Look, stage: u8) -> Vec<El> {
    let t = &look.t;
    let (count, reach, size) = match look.effects {
        EffectsLevel::Off | EffectsLevel::Subtle => return Vec::new(),
        EffectsLevel::Full => (8, 62.0, 4.0),
        EffectsLevel::Unhinged => (22, 140.0, 6.0),
    };
    let (out, alpha) = match stage {
        0 => (0.0, 0.0),
        1 => (1.0, 1.0),
        _ => (1.15, 0.0),
    };
    let centre = [100.0, 84.0];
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
    if look.effects == EffectsLevel::Unhinged {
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
    let r = &record.result;
    let mut parts = vec![r.mode.label()];
    if !record.word_list.is_empty() {
        parts.push(WordList::display_name(&record.word_list));
    }
    if record.punctuation {
        parts.push("punctuation".to_owned());
    }
    if record.numbers {
        parts.push("numbers".to_owned());
    }
    if s.settings.blind {
        parts.push("blind".to_owned());
    }
    parts.push(format!("raw {:.0}", r.raw_wpm));
    parts.push(format!("{:.0}s", r.duration));
    parts.join(" · ")
}

pub fn view(s: &State, cx: &mut Cx<State>, look: &Look) -> El {
    let Some(outcome) = &s.outcome else { return col().key("results").grow(1.0) };
    let t = &look.t;
    let r = &outcome.record.result;
    let shown = outcome.stage >= 1;
    let width = (cx.layout_size("stage").map_or(960.0, |[w, _]| w) - 2.0 * look.gutter).max(320.0);
    let spans = &outcome.word_spans;

    // The ruled row: words a minute (largest), accuracy, consistency, mistakes.
    let unit = width / 4.5;
    let caption = |label: &str| text(label).font(look.ui(14.0)).color(t.sub);
    let progress =
        if shown || look.effects == EffectsLevel::Off { 1.0 } else { f64::from(outcome.build_step) / f64::from(Outcome::BUILD_STEPS) };
    let progress = progress * (0.75 + 0.25 * progress);
    let wpm = text(format!("{:.0}", r.wpm.round() * progress)).key("result-wpm").font(look.numeral(104.0)).color(t.text);
    let mut first = column(look, unit * 1.5, caption("Words a minute"), wpm).key("headlines");
    if let Some(standing) = standing(look, outcome) {
        // Under the number, like the line under a personal best on the Stats screen.
        first = first.child(standing);
    }
    if outcome.pb.is_new_best() {
        if look.effects == EffectsLevel::Subtle {
            first = first.child(
                el().key("pb-underline").size(if shown { 42.0 } else { 0.0 }, 2.0).fill(t.accent).motion(Spring::new(0.18, 0.0)).inert(),
            );
        }
        first = first.children(burst(look, outcome.stage));
        if look.effects == EffectsLevel::Unhinged && outcome.stage == 1 {
            // GPU sparkles around the number, on top of the spring burst.
            first =
                first.child(crate::gfx::sparkles(t.accent, outcome.stage_at).key("pb-sparkles").absolute(10.0, 30.0).size(170.0, 110.0));
        }
    }
    let plain = |key: &str, value: String| text(value).key(key.to_owned()).font(look.numeral(52.0)).color(t.text);
    let numbers = row()
        .key("numbers")
        .w(width)
        .items_start()
        .child(first)
        .child(column(look, unit, caption("Accuracy"), plain("result-acc", format!("{:.0}%", r.accuracy.round()))))
        .child(column(look, unit, caption("Consistency"), plain("result-consistency", format!("{:.0}%", r.consistency))))
        .child(column(look, unit, caption("Mistakes"), plain("result-mistakes", outcome.mistakes.to_string())));

    // What to do next, as a centred row of icons, each named by a label when pointed at or
    // focused. Tab focuses the first; Enter presses it.
    let exporting = if s.export.is_some() { "Rendering the video…" } else { "Export a video" };
    let button = |key: &str, glyph, label: &str| look.icon_button(s, key, glyph, label, t.text, (40.0, 22.0));
    let mut actions = row().key("actions").items_center().gap(4.0);
    actions = actions.child(button("next-test", &crate::icons::NEXT, "Next test").on_press_tx(|s: &mut State, tx| {
        s.new_test();
        tx.instant();
        tx.blur();
    }));
    actions = actions.child(button("repeat-test", &crate::icons::REPEAT, "Repeat this test").on_press_tx(|s: &mut State, tx| {
        s.restart();
        tx.instant();
        tx.blur();
    }));
    if !spans.is_empty() {
        actions = actions.child(
            button("practise-slow", &crate::icons::SLOW_WORDS, "Practise the slow words").on_press(|s: &mut State| s.practise_slow_words()),
        );
    }
    if !r.keystrokes.is_empty() {
        actions = actions.child(
            button("watch-replay", &crate::icons::REPLAY, "Watch the replay").on_press(|s: &mut State| crate::replay::start(s, 1.0)),
        );
        if cfg!(not(target_arch = "wasm32")) {
            actions = actions.child(button("export-video", &crate::icons::EXPORT, exporting).on_press(crate::export::start));
        }
    }

    // One quiet line: which test this was, and anything worth saying about it.
    let mut notes = vec![test_label(s, outcome)];
    if let Some(source) = &outcome.source {
        notes.push(format!("— {source}"));
    }
    if !outcome.kept {
        notes.push("Too short to count: this result was not saved.".to_owned());
    } else if r.mode == Mode::Zen {
        notes.push("Zen tests are saved but have no personal best.".to_owned());
    }
    let notes = text(notes.join("   ")).key("result-note").font(look.ui(13.0)).color(t.sub);

    let mut column = col().key("results").w_full().px(look.gutter).gap(30.0).pb(16.0).transition(rune::Transition::none());
    if !spans.is_empty() {
        column = column.child(chart::words(look, spans, r.wpm, width, 220.0, progress as f32));
    }
    column = column.child(numbers).child(col().w(width).gap(14.0).items_center().child(actions).child(notes));
    col().key("stage").w_full().grow(1.0).min_h(0.0).justify_center().child(column)
}
