//! The stats screen: totals, personal bests, trends, the keyboard heatmap and the history.

use std::borrow::Cow;

use rune::time::LocalTime;
use rune::{Align, Cx, El, ScrollSpec, col, el, row, text};
use rune_kit::{Cell, SortDir, Table, TableColumn, TableStyle};
use typhra_core::{History, Record, WordList};

use crate::keys;
use crate::state::State;
use crate::ui::Look;
use crate::view::{chart, keyboard};

/// How many of the latest results the trend lines cover.
const TREND: usize = 60;

/// `2026-11-30 14:05` in the user's time zone, for the history table.
pub fn date_label(ms: u64) -> String {
    let t = LocalTime::at(ms as i64);
    format!("{:04}-{:02}-{:02} {:02}:{:02}", t.year, t.month, t.day, t.hour, t.minute)
}

/// `1h 12m`, `4m 05s`, `37s`.
pub fn duration_label(secs: f64) -> String {
    let total = secs.max(0.0).round() as u64;
    let (h, m, s) = (total / 3600, total % 3600 / 60, total % 60);
    if h > 0 {
        format!("{h}h {m:02}m")
    } else if m > 0 {
        format!("{m}m {s:02}s")
    } else {
        format!("{s}s")
    }
}

/// What kind of test a record was, as shown in tables: `time 30 · english 200 · punctuation`.
pub fn test_label(record: &Record) -> String {
    let mut label = record.result.mode.label();
    if !record.word_list.is_empty() {
        label.push_str(" · ");
        label.push_str(&WordList::display_name(&record.word_list));
    }
    if record.punctuation {
        label.push_str(" · punctuation");
    }
    if record.numbers {
        label.push_str(" · numbers");
    }
    label
}

/// The order history rows are shown in: indices into `history.results`, sorted by `column`.
/// With no sort the newest result comes first.
pub fn sorted_rows(history: &History, sort: Option<(&str, SortDir)>) -> Vec<usize> {
    let mut rows: Vec<usize> = (0..history.results.len()).collect();
    let Some((column, dir)) = sort else {
        rows.reverse();
        return rows;
    };
    let r = |i: usize| &history.results[i];
    rows.sort_by(|&a, &b| {
        let (x, y) = (r(a), r(b));
        let order = match column {
            "wpm" => x.result.wpm.total_cmp(&y.result.wpm),
            "raw" => x.result.raw_wpm.total_cmp(&y.result.raw_wpm),
            "acc" => x.result.accuracy.total_cmp(&y.result.accuracy),
            "consistency" => x.result.consistency.total_cmp(&y.result.consistency),
            "time" => x.result.duration.total_cmp(&y.result.duration),
            "test" => test_label(x).cmp(&test_label(y)),
            _ => x.ended_at_ms.cmp(&y.ended_at_ms),
        };
        // Ties fall back to time, so the order is total and stable from run to run.
        dir.apply(order).then_with(|| y.ended_at_ms.cmp(&x.ended_at_ms))
    });
    rows
}

/// `30 Nov`: a result's day, for the personal bests.
fn day_label(ms: u64) -> String {
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let t = LocalTime::at(ms as i64);
    format!("{} {}", t.day, MONTHS[(t.month as usize).clamp(1, 12) - 1])
}

/// "Time 30": a mode's label with a capital, for a caption.
fn capitalised(label: &str) -> String {
    let mut chars = label.chars();
    chars.next().map_or(String::new(), |first| first.to_uppercase().chain(chars).collect())
}

fn summary(s: &State, look: &Look, width: f32) -> El {
    let results = &s.history.results;
    let n = results.len().max(1) as f64;
    let total: f64 = results.iter().map(|r| r.result.duration).sum();
    let best = results.iter().map(|r| r.result.wpm).fold(0.0, f64::max);
    let recent: Vec<&Record> = results.iter().rev().take(10).collect();
    let recent_wpm = recent.iter().map(|r| r.result.wpm).sum::<f64>() / recent.len().max(1) as f64;
    let accuracy = results.iter().map(|r| r.result.accuracy).sum::<f64>() / n;
    let w = (width / 5.0).floor();
    let figure = |key: &str, caption: &str, value: String| look.figure(key, w, caption, value, 44.0, None);
    row()
        .key(keys::SUMMARY)
        .w_full()
        .pt(12.0)
        .child(figure(keys::SUM_TESTS, "Tests", results.len().to_string()))
        .child(figure(keys::SUM_TIME, "Time typing", duration_label(total)))
        .child(figure(keys::SUM_BEST, "Fastest", format!("{best:.0}")))
        .child(figure(keys::SUM_RECENT, "Last 10 average", format!("{recent_wpm:.0}")))
        .child(figure(keys::SUM_ACC, "Accuracy", format!("{accuracy:.0}%")))
}

fn bests(s: &State, look: &Look, width: f32) -> El {
    let mut grid = row().key(keys::BESTS).w_full().pt(12.0).flex_wrap().gaps(18.0, 0.0);
    for record in s.history.bests() {
        let mut caption = capitalised(&record.result.mode.label());
        for (on, name) in [(record.punctuation, "punctuation"), (record.numbers, "numbers")] {
            if on {
                caption.push_str(&format!(" · {name}"));
            }
        }
        grid = grid.child(look.figure(
            &keys::best(&record.pb_key()),
            (width / 5.0).floor(),
            &caption,
            format!("{:.0}", record.result.wpm),
            36.0,
            Some(format!("{:.0}% accurate · {}", record.result.accuracy, day_label(record.ended_at_ms))),
        ));
    }
    grid
}

fn trends(s: &State, look: &Look, width: f32) -> El {
    let recent: Vec<&Record> = s.history.results.iter().rev().take(TREND).rev().collect();
    let wpm: Vec<f64> = recent.iter().map(|r| r.result.wpm).collect();
    let accuracy: Vec<f64> = recent.iter().map(|r| r.result.accuracy).collect();
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len().max(1) as f64;
    // Each bar's label: the number, then when and what the test was.
    let when = |r: &Record| format!("{} · {}", day_label(r.ended_at_ms), test_label(r));
    let wpm_tips: Vec<(String, String)> =
        recent.iter().map(|r| (format!("{:.0} wpm", r.result.wpm), format!("{:.0}% accurate · {}", r.result.accuracy, when(r)))).collect();
    let accuracy_tips: Vec<(String, String)> =
        recent.iter().map(|r| (format!("{:.0}% accurate", r.result.accuracy), format!("{:.0} wpm · {}", r.result.wpm, when(r)))).collect();
    let gap = 44.0;
    let wide = ((width - gap) * 2.0 / 3.0).floor();
    let narrow = width - gap - wide;
    let top = wpm.iter().copied().fold(0.0, f64::max);
    let low = accuracy.iter().copied().fold(100.0, f64::min);
    let floor = (low - 5.0).max(0.0);
    row()
        .key(keys::TRENDS)
        .w_full()
        .gap(gap)
        .child(
            col()
                .w(wide)
                .child(look.section("Speed", &format!("last {} tests · average {:.0}", wpm.len(), mean(&wpm))))
                .child(chart::bars(s, look, keys::TREND_WPM, &wpm, &wpm_tips, (top * 0.3, top * 1.08), mean(&wpm), true, wide, 110.0)),
        )
        .child(
            col()
                .w(narrow)
                .child(look.section("Accuracy", &format!("{low:.0}% to {:.0}%", accuracy.iter().copied().fold(0.0, f64::max))))
                .child(chart::bars(
                    s,
                    look,
                    keys::TREND_ACC,
                    &accuracy,
                    &accuracy_tips,
                    (floor, 100.0),
                    mean(&accuracy),
                    false,
                    narrow,
                    110.0,
                )),
        )
}

fn heatmap(s: &State, look: &Look) -> El {
    let t = &look.t;
    let weakest = s.heatmap.weakest(5);
    let mut side = col().gap(4.0).child(text("Needs practice").font(look.ui(14.0)).color(t.sub));
    side = if weakest.is_empty() {
        side.child(text("No weak keys found yet: keep typing.").key(keys::WEAK_KEYS).font(look.ui(16.0)).color(t.text))
    } else {
        let keys = weakest.iter().map(|(k, _)| k.to_uppercase().to_string()).collect::<Vec<_>>().join(" ");
        side.child(text(keys).key(keys::WEAK_KEYS).font(look.numeral(44.0).tracking(3.0)).color(t.accent))
    };
    if !weakest.is_empty() {
        // Turns on weak keys practice and goes to a test drawn towards these keys.
        side = side.child(look.link(s, keys::PRACTISE_KEYS, "Practise these keys").self_start().mt(8.0).on_press(|s: &mut State| {
            s.update_settings(|x| x.weak_keys = true);
            s.go(crate::state::Screen::Typing);
        }));
    }
    side = side.child(keyboard::inspection(s, look).pt(10.0));
    row().key(keys::HEATMAP).w_full().pt(16.0).gap(56.0).items_center().child(keyboard::view(s, look, keyboard::Mode::Heatmap)).child(side)
}

fn history(s: &State, look: &Look) -> El {
    let column = |id: &str, title: &str, width: f32| TableColumn::new(id, title).width(width).sortable().align(Align::End);
    let mut style = TableStyle::from_kit(&look.k);
    style.font = look.ui(14.0).features("'tnum' 1");
    style.header_font = look.ui(13.0);
    style.rule = look.rule_color();
    let table = Table::new(
        |s: &State| &s.table,
        |s: &mut State| &mut s.table,
        |s: &State| s.table_rows.len(),
        |s: &State, i: usize| Cow::Borrowed(s.history.results[s.table_rows[i]].id.as_str()),
    )
    .name("Results")
    .style(style)
    .column(TableColumn::new("date", "Date").width(150.0).sortable())
    .column(TableColumn::new("test", "Test").flex(1.0).min(160.0).sortable())
    .column(column("wpm", "Words a minute", 124.0))
    .column(column("raw", "Raw", 64.0))
    .column(column("acc", "Accuracy", 84.0))
    .column(column("consistency", "Consistency", 104.0))
    .column(TableColumn::new("chars", "Characters").width(120.0).align(Align::End))
    .column(column("time", "Time", 64.0))
    .cell(|s: &State, i: usize, column: &str| {
        let record = &s.history.results[s.table_rows[i]];
        let r = &record.result;
        match column {
            "date" => Cell::text(date_label(record.ended_at_ms)).muted(),
            "test" => Cell::text(test_label(record)),
            "wpm" => Cell::text(format!("{:.0}", r.wpm)),
            "raw" => Cell::text(format!("{:.0}", r.raw_wpm)).muted(),
            "acc" => Cell::text(format!("{:.0}%", r.accuracy)),
            "consistency" => Cell::text(format!("{:.0}%", r.consistency)).muted(),
            "chars" => Cell::text(format!("{}/{}/{}/{}", r.chars.correct, r.chars.incorrect, r.chars.extra, r.chars.missed)).muted(),
            _ => Cell::text(format!("{:.0}s", r.duration)).muted(),
        }
    })
    .on_sort(|s: &mut State, column: &str, dir: SortDir, _| {
        s.table.set_sort(column, dir);
        s.resort_table();
    })
    .build(s, &look.k);
    el().key(keys::HISTORY).w_full().h(340.0).mt(6.0).child(table)
}

pub fn view(s: &State, cx: &mut Cx<State>, look: &Look) -> El {
    let t = &look.t;
    if s.history.results.is_empty() {
        return col().key(keys::STAGE).w_full().grow(1.0).min_h(0.0).px(look.gutter).justify_center().child(
            look.screen(col())
                .key(keys::STATS_EMPTY)
                .gap(8.0)
                .pl(14.0)
                .border_sides([0.0, 0.0, 0.0, 2.0], t.text)
                .child(text("No results yet").font(look.numeral(44.0)).color(t.text))
                .child(
                    text("Finish a test and it will show up here, with your bests, trends and weak keys.").font(look.ui(15.0)).color(t.sub),
                ),
        );
    }
    let width = (cx.layout_size(keys::STAGE).map_or(960.0, |[w, _]| w) - 2.0 * look.gutter).max(480.0);
    let lists: Vec<String> = {
        let mut names: Vec<String> =
            s.history.bests().iter().map(|r| WordList::display_name(&r.word_list)).filter(|n| !n.is_empty()).collect();
        names.dedup();
        names
    };
    let body = col()
        .key(keys::STATS_BODY)
        .w(width)
        .pb(32.0)
        .child(look.section("Overview", "").mt(0.0))
        .child(summary(s, look, width))
        .child(look.section("Personal bests", &lists.join(", ")))
        .child(bests(s, look, width))
        .child(trends(s, look, width))
        .child(look.section("Keys", "highlighted keys need practice"))
        .child(heatmap(s, look))
        .child(look.section("History", &format!("{} tests", s.history.results.len())))
        .child(history(s, look));
    col().key(keys::STAGE).w_full().grow(1.0).min_h(0.0).child(
        look.screen(col())
            .key(keys::STATS)
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec { stick_bottom: false })
            .scroll_edge_fade(16.0)
            .child(row().w_full().px(look.gutter).child(body)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations_read_naturally() {
        assert_eq!(duration_label(37.2), "37s");
        assert_eq!(duration_label(245.0), "4m 05s");
        assert_eq!(duration_label(4320.0), "1h 12m");
        assert_eq!(duration_label(-3.0), "0s");
    }

    #[test]
    fn history_rows_default_to_newest_first_and_sort_by_column() {
        let mut s = State::ephemeral(5);
        crate::demo::seed_history(&mut s, 8);
        let newest_first = sorted_rows(&s.history, None);
        assert_eq!(newest_first, (0..8).rev().collect::<Vec<_>>());

        let by_wpm = sorted_rows(&s.history, Some(("wpm", SortDir::Descending)));
        let speeds: Vec<f64> = by_wpm.iter().map(|&i| s.history.results[i].result.wpm).collect();
        assert!(speeds.windows(2).all(|w| w[0] >= w[1]), "{speeds:?}");
        let slowest_first = sorted_rows(&s.history, Some(("wpm", SortDir::Ascending)));
        assert_eq!(slowest_first.first(), by_wpm.last());
    }

    #[test]
    fn test_labels_name_the_mode_list_and_decorations() {
        let mut s = State::ephemeral(5);
        s.update_settings(|x| {
            x.set_mode(typhra_core::Mode::Words(10));
            x.punctuation = true;
        });
        crate::demo::finish(&mut s, crate::demo::Typist::flawless(60.0));
        assert_eq!(test_label(&s.history.results[0]), "words 10 · english 200 · punctuation");
    }
}
