use super::*;

#[test]
fn settings_change_the_theme_and_persist() {
    let mut rt = app();
    press(&mut rt, keys::NAV_SETTINGS);
    assert_eq!(rt.state.screen, Screen::Settings);
    settle(&mut rt, 0.3);
    press(&mut rt, &keys::theme("paper"));
    settle(&mut rt, 1.0);
    assert_eq!(rt.state.settings.theme, "paper");
    assert!(close(element(&rt, keys::PAGE).fill, rt.state.theme().bg), "the page took the theme's background");
    assert!(!rt.state.theme().dark);
    assert_eq!(rt.state.store.settings().theme, "paper");

    // The rows further down are below the fold: bring them into view as a person would.
    rt.update(|_, tx| tx.scroll_into_view(keys::setting("font-size")));
    settle(&mut rt, 1.0);
    press(&mut rt, keys::FONT_LARGER);
    assert_eq!(rt.state.settings.font_size, 30.0);
    rt.update(|_, tx| tx.scroll_into_view(keys::setting("motion")));
    settle(&mut rt, 1.0);
    press(&mut rt, &keys::option("motion", "off"));
    assert_eq!(rt.state.settings.motion, Motion::Off);

    key(&mut rt, Key::Escape);
    assert_eq!(rt.state.screen, Screen::Typing, "escape goes back to the test");
}

#[test]
fn typing_on_settings_searches_them_and_escape_clears_the_search() {
    let mut rt = app();
    press(&mut rt, keys::NAV_SETTINGS);
    settle(&mut rt, 0.5);
    assert!(has(&rt, &keys::setting("theme")) && has(&rt, &keys::setting("sound")));

    // Typing with nothing focused lands in the search field.
    type_text(&mut rt, "caret");
    settle(&mut rt, 0.3);
    assert_eq!(rt.state.settings_query.text, "caret");
    assert!(element(&rt, keys::SETTINGS_SEARCH).focused, "the search field took the keyboard");
    assert!(has(&rt, &keys::setting("caret")) && has(&rt, &keys::setting("caret-glow")));
    assert!(!has(&rt, &keys::setting("theme")) && !has(&rt, &keys::setting("sound")), "settings that do not match are hidden");
    assert_eq!(rt.state.session.phase, Phase::Idle, "nothing reached the test");

    // An option's label finds its setting, and the section heading comes with it.
    rt.update(|s, _| s.settings_query = rune::TextEdit::new("dvorak"));
    settle(&mut rt, 0.3);
    assert!(has(&rt, &keys::setting("layout")) && !has(&rt, &keys::setting("caret")));

    rt.update(|s, _| s.settings_query = rune::TextEdit::new("zzzz"));
    settle(&mut rt, 0.3);
    assert!(has(&rt, keys::SETTINGS_NONE));

    // Escape clears the search first, then leaves the field, then leaves the screen.
    key(&mut rt, Key::Escape);
    settle(&mut rt, 0.3);
    assert_eq!(rt.state.settings_query.text, "");
    assert!(has(&rt, &keys::setting("theme")));
    assert_eq!(rt.state.screen, Screen::Settings);
    key(&mut rt, Key::Escape);
    key(&mut rt, Key::Escape);
    assert_eq!(rt.state.screen, Screen::Typing);
}

#[test]
fn the_settings_search_spans_the_page_and_stays_put_while_the_list_scrolls() {
    let mut rt = app();
    press(&mut rt, keys::NAV_SETTINGS);
    settle(&mut rt, 1.0);
    let box_before = drawn(&rt, keys::SETTINGS_SEARCH_BOX).0;
    let rule = drawn(&rt, &keys::setting("word-list")).0;
    assert!((box_before[2] - rule[2]).abs() < 1.0, "as wide as the settings: {box_before:?} vs {rule:?}");
    let reset_before = drawn(&rt, &keys::setting("reset")).0;

    rt.update(|_, tx| tx.scroll_into_view(keys::setting("reset")));
    settle(&mut rt, 1.0);
    assert!(drawn(&rt, &keys::setting("reset")).0[1] < reset_before[1] - 100.0, "the list scrolled");
    assert_eq!(drawn(&rt, keys::SETTINGS_SEARCH_BOX).0, box_before, "the search did not move");
}

#[test]
fn leaving_settings_forgets_the_search() {
    let mut rt = app();
    press(&mut rt, keys::NAV_SETTINGS);
    settle(&mut rt, 0.5);
    type_text(&mut rt, "sound");
    press(&mut rt, keys::NAV_STATS);
    assert_eq!(rt.state.settings_query.text, "");
}
