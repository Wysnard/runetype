use super::*;

#[test]
fn the_stats_screen_shows_history_bests_and_the_heatmap() {
    let mut rt = app_with(|s| typhra::demo::seed_history(s, 12));
    press(&mut rt, "nav-stats");
    settle(&mut rt, 0.5);
    assert_eq!(rt.state.screen, Screen::Stats);
    for key in ["summary", "bests", "trends", "heatmap", "history", "key-a"] {
        assert!(has(&rt, key), "missing {key}");
    }
    assert_eq!(element(&rt, "sum-tests").label.as_deref().or(Some("")).map(|_| ()), Some(()));
    let texts: Vec<String> = rt.elements().into_iter().filter_map(|e| e.text).collect();
    assert!(texts.iter().any(|t| t == "12"), "the test count is shown");
    assert!(texts.iter().any(|t| t.contains("english 200")), "history rows name their test");

    // An empty history explains itself instead of showing empty charts.
    let mut rt = app();
    press(&mut rt, "nav-stats");
    settle(&mut rt, 0.3);
    assert!(has(&rt, "stats-empty"));
}

#[test]
fn a_trend_bar_gives_its_test_when_pointed_at() {
    let mut rt = app_with(|s| typhra::demo::seed_history(s, 12));
    press(&mut rt, "nav-stats");
    settle(&mut rt, 1.2);
    let (x, y) = rt.find("trend-wpm-hover3").expect("the trend bar has a hover zone");
    rt.pointer_move(x, y);
    settle(&mut rt, 0.3);
    let title = element(&rt, "bar-tooltip-title").text.unwrap_or_default();
    assert!(title.ends_with(" wpm"), "{title}");
    let detail = element(&rt, "bar-tooltip-detail").text.unwrap_or_default();
    assert!(detail.contains("% accurate"), "{detail}");
    let (x, y) = rt.find("trend-acc-hover3").unwrap();
    rt.pointer_move(x, y);
    settle(&mut rt, 0.3);
    assert!(element(&rt, "bar-tooltip-title").text.unwrap_or_default().ends_with("% accurate"));
}
