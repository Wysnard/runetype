use super::*;

#[test]
fn finishing_the_words_shows_the_result() {
    let mut rt = app();
    // A couple of frames a key: about 180 WPM, a pace a person could type.
    for c in "the quick brown fox jumps over the lazy dog".chars() {
        key(&mut rt, Key::Text(c.to_string()));
        settle(&mut rt, 0.05);
    }
    assert_eq!(rt.state.screen, Screen::Results);
    settle(&mut rt, 2.0);
    let outcome = rt.state.outcome.as_ref().expect("a finished test has an outcome");
    assert_eq!(outcome.record.result.accuracy, 100.0);
    assert_eq!(outcome.record.result.chars.correct, 35);
    assert!(has(&rt, keys::WORD_CHART) && has(&rt, &keys::word_bar(0)) && has(&rt, keys::CHART_AVERAGE), "the word chart is there");
    let shown = element(&rt, keys::RESULT_WPM).text.unwrap_or_default();
    assert_eq!(shown, format!("{:.0}", outcome.record.result.wpm.round()));
    assert_eq!(element(&rt, keys::RESULT_MISTAKES).text.as_deref(), Some("0"));
    assert_eq!(rt.state.history.results.len(), 1, "and it is in the history");

    // Pointing at an action names it; moving away clears the name.
    let (x, y) = rt.find(keys::WATCH_REPLAY).expect("the replay action is there");
    rt.pointer_move(x, y);
    settle(&mut rt, 0.1);
    assert_eq!(element(&rt, keys::TOOLTIP_TEXT).text.as_deref(), Some("Watch the replay"));
    rt.pointer_move(1.0, 1.0);
    settle(&mut rt, 0.4);
    assert!(!has(&rt, keys::TOOLTIP), "moving away takes the label down");

    key(&mut rt, Key::Tab);
    settle(&mut rt, 0.1);
    assert_eq!(rt.state.screen, Screen::Results, "tab on the results focuses \"next test\"");
    assert!(element(&rt, keys::NEXT_TEST).focused);
    assert_eq!(element(&rt, keys::TOOLTIP_TEXT).text.as_deref(), Some("Next test"), "the focused icon is named under it");
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.screen, Screen::Typing, "and enter starts the next test");
    assert_eq!(rt.state.session.phase, Phase::Idle);
}

#[test]
fn a_time_test_ends_when_the_clock_runs_out() {
    let mut rt = app_with(|s| s.update_settings(|x| x.set_mode(Mode::Time(15))));
    let first = rt.state.session.words[0].text();
    type_text(&mut rt, &first);
    key(&mut rt, Key::Text(" ".into()));
    assert_eq!(rt.state.timer_text.get().as_ref(), "15");
    settle(&mut rt, 5.0);
    let left: u32 = rt.state.timer_text.get().parse().unwrap();
    assert!((9..=10).contains(&left), "the timer counts down without the view rebuilding: {left}");
    settle(&mut rt, 11.0);
    assert_eq!(rt.state.screen, Screen::Results);
    let result = &rt.state.outcome.as_ref().unwrap().record.result;
    assert_eq!(result.duration, 15.0, "exactly the limit, whenever the last frame came");
    assert_eq!(result.mode, Mode::Time(15));
}

#[test]
fn a_new_best_is_announced() {
    let mut rt = app_with(|s| {
        s.update_settings(|x| x.set_mode(Mode::Words(10)));
        typhra::demo::finish(s, typhra::demo::Typist::flawless(50.0));
        s.new_test();
        typhra::demo::finish(s, typhra::demo::Typist::flawless(90.0));
    });
    settle(&mut rt, 0.2);
    assert!(rt.state.outcome.as_ref().unwrap().pb.is_new_best());
    assert!(has(&rt, keys::PB_BADGE));
    settle(&mut rt, 1.0);
    assert!(element(&rt, keys::PB_UNDERLINE).rect[2] > 40.0);
    assert!(!has(&rt, &keys::spark(0)));
}

#[test]
fn a_replay_types_the_test_again_and_returns_to_the_result() {
    let mut rt = app();
    for c in "the quick brown fox jumps over the lazy dog".chars() {
        key(&mut rt, Key::Text(c.to_string()));
        settle(&mut rt, 0.05);
    }
    settle(&mut rt, 1.5);
    let duration = rt.state.outcome.as_ref().unwrap().record.result.duration;
    press(&mut rt, keys::WATCH_REPLAY);
    assert_eq!(rt.state.screen, Screen::Typing);
    assert!(has(&rt, keys::REPLAY_BAR));
    assert!(rt.state.session.events.len() <= 1, "the text starts over");

    settle(&mut rt, duration * 0.5);
    let midway = rt.state.session.events.len();
    assert!(midway > 5 && midway < 43, "halfway through, about half the keys are in: {midway}");
    press(&mut rt, &keys::replay_speed(4.0));
    settle(&mut rt, duration + 1.5);
    assert_eq!(rt.state.screen, Screen::Results, "it ends back on the result");
    assert!(rt.state.replay.is_none());
    assert_eq!(rt.state.history.results.len(), 1, "and nothing new was recorded");

    // A key during a replay stops it.
    press(&mut rt, keys::WATCH_REPLAY);
    settle(&mut rt, 0.3);
    key(&mut rt, Key::Text("x".into()));
    assert_eq!(rt.state.screen, Screen::Results);
}

#[test]
fn a_new_best_counts_up_before_the_big_celebration() {
    let mut rt = app_with(|s| {
        s.update_settings(|x| {
            x.set_mode(Mode::Words(10));
            x.theme = "rune".into();
            x.show_live_wpm = true;
        });
        typhra::demo::finish(s, typhra::demo::Typist::flawless(50.0));
        s.new_test();
    });
    // Type the second test by hand, faster, so the finish happens in the running app.
    let text: Vec<String> = rt.state.session.words.iter().map(|w| w.text()).collect();
    for c in text.join(" ").chars() {
        key(&mut rt, Key::Text(c.to_string()));
        settle(&mut rt, 0.04);
    }
    assert_eq!(rt.state.screen, Screen::Results);
    assert!(rt.state.outcome.as_ref().unwrap().pb.is_new_best());
    assert_eq!(rt.state.outcome.as_ref().unwrap().stage, 0);
    settle(&mut rt, 0.15);
    let first: u32 = element(&rt, keys::RESULT_WPM).text.unwrap().parse().unwrap();
    settle(&mut rt, 0.25);
    let outcome = rt.state.outcome.as_ref().unwrap();
    let later: u32 = element(&rt, keys::RESULT_WPM).text.unwrap().parse().unwrap();
    assert!(0 < first && first < later && later < outcome.record.result.wpm.round() as u32);
    settle(&mut rt, 0.55);
    assert!(has(&rt, keys::PB_BADGE) && has(&rt, &keys::spark(0)));
    assert!(has(&rt, keys::PB_UNDERLINE));
    settle(&mut rt, 2.0);
    // The headline landed where the results put it, showing the real number.
    let shown = element(&rt, keys::RESULT_WPM);
    assert_eq!(shown.text.unwrap_or_default(), format!("{:.0}", rt.state.outcome.as_ref().unwrap().record.result.wpm.round()));
    assert!((shown.rect[0] - shown.target[0]).abs() < 0.5 && (shown.rect[1] - shown.target[1]).abs() < 0.5);
}

#[test]
fn practise_the_slow_words_starts_a_drill_from_the_last_result() {
    let mut rt = app();
    for c in "the quick brown fox jumps over the lazy dog".chars() {
        key(&mut rt, Key::Text(c.to_string()));
        settle(&mut rt, 0.05);
    }
    settle(&mut rt, 2.0);
    press(&mut rt, keys::PRACTISE_SLOW);
    assert_eq!(rt.state.screen, Screen::Typing);
    assert_eq!(rt.state.session.mode, Mode::Custom, "a drill never counts towards a best");
    let drill: Vec<String> = rt.state.session.words.iter().map(|w| w.text()).collect();
    assert_eq!(drill.len(), 24, "six words, four times each: {drill:?}");
    assert!(drill.iter().all(|w| "the quick brown fox jumps over the lazy dog".split(' ').any(|x| x == w)));
    assert!(drill.windows(2).all(|pair| pair[0] != pair[1]), "no word twice in a row: {drill:?}");
}

#[test]
fn repeat_this_test_on_the_results_loads_the_same_words() {
    let mut rt = app();
    let words = |rt: &Runtime<State>| -> Vec<String> { rt.state.session.words.iter().map(|w| w.text()).collect() };
    let taken = words(&rt);
    for c in "the quick brown fox jumps over the lazy dog".chars() {
        key(&mut rt, Key::Text(c.to_string()));
        settle(&mut rt, 0.05);
    }
    assert_eq!(rt.state.screen, Screen::Results);
    settle(&mut rt, 1.0);
    press(&mut rt, keys::REPEAT_TEST);
    assert_eq!(rt.state.screen, Screen::Typing);
    assert_eq!(rt.state.session.phase, Phase::Idle, "nothing typed yet");
    assert_eq!(words(&rt), taken, "the same words as the test just taken");
}

#[test]
fn the_timed_result_is_stationary_while_the_chart_reveals() {
    let mut rt = app_with(|s| s.update_settings(|x| x.set_mode(Mode::Time(15))));
    let words = rt.state.session.words.iter().take(4).map(|w| w.text()).collect::<Vec<_>>();
    type_text(&mut rt, &words.join(" "));
    while rt.state.screen == Screen::Typing && rt.state.clock < 16.0 {
        rt.frame(FRAME);
    }
    assert_eq!(rt.state.screen, Screen::Results);
    settle(&mut rt, 0.05);
    let ([_, y, ..], opacity) = drawn(&rt, keys::RESULTS);
    assert!((y - element(&rt, keys::RESULTS).target[1]).abs() < 0.5 && opacity > 0.99);
    // The chart waits for the typing screen to go, then its bars come up left to right.
    let height = |rt: &Runtime<State>, key: &str| drawn(rt, key).0[3];
    assert_eq!(height(&rt, &keys::word_bar(0)), 0.0);
    settle(&mut rt, 0.17);
    assert!(height(&rt, &keys::word_bar(0)) > 0.0, "the first bar is on its way up");
    assert_eq!(height(&rt, &keys::word_bar(3)), 0.0, "the last has not started");
    let (x, y) = rt.find(keys::NEXT_TEST).unwrap();
    rt.pointer_move(x, y);
    settle(&mut rt, 0.3);
    assert_eq!(element(&rt, keys::TOOLTIP_TEXT).text.as_deref(), Some("Next test"), "pointing at an action names it mid-reveal");
    settle(&mut rt, 0.8);
    for bar in [keys::word_bar(0), keys::word_bar(3)] {
        assert!((height(&rt, &bar) - element(&rt, &bar).target[3]).abs() < 0.5, "{bar} settles at its height");
    }
    let average = drawn(&rt, keys::CHART_AVERAGE).0[2];
    assert!((average - element(&rt, keys::WORD_CHART).target[2]).abs() < 0.5, "the average line is ruled all the way across");
    assert!(drawn(&rt, keys::CHART_AVERAGE_LABEL).1 > 0.99);
    press(&mut rt, keys::NEXT_TEST);
    let first_key = rt.state.session.expected().unwrap();
    key(&mut rt, Key::Text(first_key.to_string()));
    assert_eq!(rt.state.session.phase, Phase::Running);
}

#[test]
fn a_word_bar_springs_up_and_names_its_word_when_pointed_at() {
    let mut rt = app();
    for c in "the quick brown fox jumps over the lazy dog".chars() {
        key(&mut rt, Key::Text(c.to_string()));
        settle(&mut rt, 0.05);
    }
    assert_eq!(rt.state.screen, Screen::Results);
    // The first bar's turn comes once the typing screen has gone, and then it is on its way
    // up, not there in one jump.
    settle(&mut rt, 0.24);
    let ([_, _, _, h], _) = drawn(&rt, &keys::word_bar(0));
    let full = element(&rt, &keys::word_bar(0)).target[3];
    assert!(full > 0.0 && h > 0.0 && h < full - 0.5, "mid-rise: drawn {h} of {full}");
    settle(&mut rt, 1.5);
    let ([_, _, _, h], _) = drawn(&rt, &keys::word_bar(0));
    assert!((h - element(&rt, &keys::word_bar(0)).target[3]).abs() < 0.5, "and it settles at its height");

    // Pointing at a bar names its word over it; the next bar along takes over the label.
    let (x, y) = rt.find(&keys::word_bar_hover(1)).expect("the bar has a hover zone");
    rt.pointer_move(x, y);
    settle(&mut rt, 0.3);
    assert_eq!(element(&rt, keys::BAR_TOOLTIP_TITLE).text.as_deref(), Some("quick"));
    let detail = element(&rt, keys::BAR_TOOLTIP_DETAIL).text.unwrap_or_default();
    assert!(detail.contains("wpm") && detail.contains("no mistakes"), "{detail}");
    let (x, y) = rt.find(&keys::word_bar_hover(2)).unwrap();
    rt.pointer_move(x, y);
    settle(&mut rt, 0.3);
    assert_eq!(element(&rt, keys::BAR_TOOLTIP_TITLE).text.as_deref(), Some("brown"));
    assert!(rt.state.pointer.bar_tip.as_ref().is_some_and(|t| t.index == 2));
    rt.pointer_move(1.0, 1.0);
    settle(&mut rt, 0.4);
    assert!(rt.state.pointer.bar_tip.is_none() && !has(&rt, keys::BAR_TOOLTIP), "moving away takes the label down");
}
