//! The history table on the stats screen, apart from how it is drawn: what kind of test each
//! row was and the order the rows come in. The state keeps the order up to date, so it lives
//! here rather than in the view.

use rune_kit::SortDir;
use typhra_core::{History, Record, WordList};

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::State;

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
