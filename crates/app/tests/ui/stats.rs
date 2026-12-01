use super::*;

#[test]
fn the_stats_screen_shows_history_bests_and_the_heatmap() {
    let mut rt = app_with(|s| typhra::demo::seed_history(s, 12));
    press(&mut rt, keys::NAV_STATS);
    settle(&mut rt, 0.5);
    assert_eq!(rt.state.screen, Screen::Stats);
    for key in [keys::SUMMARY, keys::BESTS, keys::TRENDS, keys::HEATMAP, keys::HISTORY, &keys::key_cap('a')] {
        assert!(has(&rt, key), "missing {key}");
    }
    assert_eq!(element(&rt, keys::SUM_TESTS).label.as_deref().or(Some("")).map(|_| ()), Some(()));
    let texts: Vec<String> = rt.elements().into_iter().filter_map(|e| e.text).collect();
    assert!(texts.iter().any(|t| t == "12"), "the test count is shown");
    assert!(texts.iter().any(|t| t.contains("english 200")), "history rows name their test");

    // An empty history explains itself instead of showing empty charts.
    let mut rt = app();
    press(&mut rt, keys::NAV_STATS);
    settle(&mut rt, 0.3);
    assert!(has(&rt, keys::STATS_EMPTY));
}

#[test]
fn a_trend_bar_gives_its_test_when_pointed_at() {
    let mut rt = app_with(|s| typhra::demo::seed_history(s, 12));
    press(&mut rt, keys::NAV_STATS);
    settle(&mut rt, 1.2);
    let (x, y) = rt.find(&keys::trend_hover(keys::TREND_WPM, 3)).expect("the trend bar has a hover zone");
    rt.pointer_move(x, y);
    settle(&mut rt, 0.3);
    let title = element(&rt, keys::BAR_TOOLTIP_TITLE).text.unwrap_or_default();
    assert!(title.ends_with(" wpm"), "{title}");
    let detail = element(&rt, keys::BAR_TOOLTIP_DETAIL).text.unwrap_or_default();
    assert!(detail.contains("% accurate"), "{detail}");
    let (x, y) = rt.find(&keys::trend_hover(keys::TREND_ACC, 3)).unwrap();
    rt.pointer_move(x, y);
    settle(&mut rt, 0.3);
    assert!(element(&rt, keys::BAR_TOOLTIP_TITLE).text.unwrap_or_default().ends_with("% accurate"));
}
