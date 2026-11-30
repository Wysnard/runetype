//! The stats screen: totals, personal bests, trends, the keyboard heatmap and the history.

use std::borrow::Cow;

use rune::time::LocalTime;
use rune::{Align, Cx, El, ScrollSpec, col, el, row, spacer, text};
use rune_kit::{Cell, SortDir, Table, TableColumn, TableStyle};
use runetype_core::{History, Record, WordList};

use crate::state::State;
use crate::ui::Look;
use crate::view::{chart, keyboard};

const WIDTH: f32 = 900.0;
/// How many of the latest results the trend lines cover.
const TREND: usize = 60;

/// `2026-11-30 14:05` in the user's time zone.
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

fn tile(look: &Look, key: &str, caption: &str, value: String) -> El {
    col()
        .key(key.to_owned())
        .grow(1.0)
        .gap(4.0)
        .padding(14.0)
        .radius(10.0)
        .fill(look.t.raised())
        .child(look.caption(caption))
        .child(text(value).font(look.mono_bold(24.0)).color(look.t.text))
}

fn heading(look: &Look, title: &str) -> El {
    text(title).font(look.mono_bold(13.0)).color(look.t.accent).pt(26.0).pb(10.0)
}

fn summary(s: &State, look: &Look) -> El {
    let results = &s.history.results;
    let n = results.len().max(1) as f64;
    let total: f64 = results.iter().map(|r| r.result.duration).sum();
    let best = results.iter().map(|r| r.result.wpm).fold(0.0, f64::max);
    let recent: Vec<&Record> = results.iter().rev().take(10).collect();
    let recent_wpm = recent.iter().map(|r| r.result.wpm).sum::<f64>() / recent.len().max(1) as f64;
    let accuracy = results.iter().map(|r| r.result.accuracy).sum::<f64>() / n;
    row()
        .key("summary")
        .w_full()
        .gap(10.0)
        .child(tile(look, "sum-tests", "tests", results.len().to_string()))
        .child(tile(look, "sum-time", "time typing", duration_label(total)))
        .child(tile(look, "sum-best", "highest wpm", format!("{best:.0}")))
        .child(tile(look, "sum-recent", "last 10 average", format!("{recent_wpm:.0}")))
        .child(tile(look, "sum-acc", "average accuracy", format!("{accuracy:.0}%")))
}

fn bests(s: &State, look: &Look) -> El {
    let t = &look.t;
    let mut grid = row().key("bests").w_full().flex_wrap().gaps(10.0, 10.0);
    for record in s.history.bests() {
        grid = grid.child(
            col()
                .key(format!("best-{}", record.pb_key()))
                .w((WIDTH - 20.0) / 3.0)
                .gap(4.0)
                .padding(14.0)
                .radius(10.0)
                .border(1.0, t.line())
                .child(text(test_label(record)).font(look.mono(12.0)).color(t.sub).truncate())
                .child(
                    row()
                        .items_end()
                        .gap(10.0)
                        .child(text(format!("{:.0}", record.result.wpm)).font(look.mono_bold(28.0)).color(t.accent))
                        .child(text(format!("{:.0}% acc", record.result.accuracy)).font(look.mono(12.0)).color(t.text).pb(5.0)),
                )
                .child(text(date_label(record.ended_at_ms)).font(look.mono(11.0)).color(t.sub)),
        );
    }
    grid
}

fn trends(s: &State, look: &Look) -> El {
    let t = &look.t;
    let recent: Vec<&Record> = s.history.results.iter().rev().take(TREND).rev().collect();
    let wpm: Vec<f64> = recent.iter().map(|r| r.result.wpm).collect();
    let accuracy: Vec<f64> = recent.iter().map(|r| r.result.accuracy).collect();
    let width = (WIDTH - 10.0) / 2.0;
    let panel = |key: &str, caption: &str, values: &[f64], color: rune::Color, unit: &str| {
        let (lo, hi) = values.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| (lo.min(*v), hi.max(*v)));
        let range = if values.is_empty() { String::new() } else { format!("{lo:.0}{unit} – {hi:.0}{unit}") };
        col()
            .key(format!("trend-{key}"))
            .w(width)
            .padding(14.0)
            .gap(6.0)
            .radius(10.0)
            .fill(t.raised())
            .child(row().w_full().child(look.caption(caption)).child(spacer()).child(text(range).font(look.mono(11.0)).color(t.sub)))
            .child(chart::trend(look, &format!("trend-line-{key}"), values, color, width - 28.0, 90.0))
    };
    row()
        .key("trends")
        .w_full()
        .gap(10.0)
        .child(panel("wpm", &format!("wpm, last {} tests", wpm.len()), &wpm, t.accent, ""))
        .child(panel("acc", "accuracy", &accuracy, t.text, "%"))
}

fn heatmap(s: &State, look: &Look) -> El {
    let t = &look.t;
    let weakest = s.heatmap.weakest(5);
    let weak_line = if weakest.is_empty() {
        "no weak keys found yet: keep typing".to_owned()
    } else {
        format!("needs practice: {}", weakest.iter().map(|(k, _)| k.to_string()).collect::<Vec<_>>().join("  "))
    };
    col()
        .key("heatmap")
        .w_full()
        .items_center()
        .gap(12.0)
        .padding(18.0)
        .radius(10.0)
        .fill(t.bg.mix(t.text, 0.025))
        .child(keyboard::view(s, look, keyboard::Mode::Heatmap))
        .child(keyboard::inspection(s, look))
        .child(text(weak_line).key("weak-keys").font(look.mono(12.0)).color(t.text))
}

fn history(s: &State, look: &Look) -> El {
    let t = &look.t;
    let column = |id: &str, title: &str, width: f32| TableColumn::new(id, title).width(width).sortable().align(Align::End);
    let mut style = TableStyle::from_kit(&look.k);
    style.font = look.mono(12.0);
    style.header_font = look.mono(11.0);
    let table = Table::new(
        |s: &State| &s.table,
        |s: &mut State| &mut s.table,
        |s: &State| s.table_rows.len(),
        |s: &State, i: usize| Cow::Borrowed(s.history.results[s.table_rows[i]].id.as_str()),
    )
    .name("Results")
    .style(style)
    .column(TableColumn::new("date", "date").width(150.0).sortable())
    .column(TableColumn::new("test", "test").flex(1.0).min(160.0).sortable())
    .column(column("wpm", "wpm", 64.0))
    .column(column("raw", "raw", 64.0))
    .column(column("acc", "acc", 64.0))
    .column(column("consistency", "consistency", 104.0))
    .column(TableColumn::new("chars", "chars").width(120.0).align(Align::End))
    .column(column("time", "time", 64.0))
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
    .zebra(true)
    .build(s, &look.k);
    el().key("history").w_full().h(340.0).radius(10.0).border(1.0, t.line()).clip_rounded(10.0).child(table)
}

pub fn view(s: &State, _cx: &mut Cx<State>, look: &Look) -> El {
    let t = &look.t;
    if s.history.results.is_empty() {
        return col().key("stage").w_full().grow(1.0).min_h(0.0).center().gap(8.0).child(
            col().key("stats-empty").items_center().gap(8.0).child(text("no results yet").font(look.mono_bold(18.0)).color(t.text)).child(
                text("finish a test and it will show up here, with your bests, trends and weak keys").font(look.mono(13.0)).color(t.sub),
            ),
        );
    }
    let body = col()
        .key("stats-body")
        .w(WIDTH)
        .pb(32.0)
        .child(heading(look, "overview"))
        .child(summary(s, look))
        .child(heading(look, "personal bests"))
        .child(bests(s, look))
        .child(heading(look, "trends"))
        .child(trends(s, look))
        .child(heading(look, "keys"))
        .child(heatmap(s, look))
        .child(heading(look, "history"))
        .child(history(s, look));
    col().key("stage").w_full().grow(1.0).min_h(0.0).child(
        col()
            .key("stats")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec { stick_bottom: false })
            .scroll_edge_fade(16.0)
            .child(row().w_full().child(spacer()).child(body).child(spacer())),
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
            x.set_mode(runetype_core::Mode::Words(10));
            x.punctuation = true;
        });
        crate::demo::finish(&mut s, crate::demo::Typist::flawless(60.0));
        assert_eq!(test_label(&s.history.results[0]), "words 10 · english 200 · punctuation");
    }
}
