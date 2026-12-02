//! Links and the browser's history, on the state alone: what opening a link does, and when the
//! address bar gets a new entry (`State::sync_link`). Reading and writing the real address bar is
//! wasm and is not reached here.

use typhra::state::{Screen, State};
use typhra_core::config::DEFAULT_WORD_LIST;
use typhra_core::{Mode, QuoteLen};

/// What `sync_link` would write to an address bar that takes everything.
fn sync(s: &mut State) -> Option<(String, bool)> {
    let mut written = None;
    let retry = s.sync_link(|query, push| {
        written = Some((query.to_owned(), push));
        true
    });
    assert!(!retry);
    written
}

#[test]
fn a_link_sets_up_the_test_it_names() {
    let mut s = State::ephemeral(1);
    s.open_link("?mode=words-50&list=english_1k&punct=1&numbers=1");
    assert_eq!(s.settings.mode, Mode::Words(50));
    assert_eq!(s.settings.word_list, "english_1k");
    assert!(s.settings.punctuation && s.settings.numbers);
    assert_eq!(s.session.mode, Mode::Words(50), "a new test was started for it");
    assert_eq!(s.screen, Screen::Typing);

    s.open_link("?mode=quote-short");
    assert_eq!(s.settings.mode, Mode::Quote(QuoteLen::Short));
    assert_eq!(s.settings.word_list, "english_1k", "a quote has no word list: the choice is left alone");
}

#[test]
fn what_a_link_does_not_say_is_left_alone() {
    let mut s = State::ephemeral(1);
    s.update_settings(|x| {
        x.word_list = "english_1k".into();
        x.punctuation = true;
    });
    s.open_link("?mode=time-60");
    assert_eq!(s.settings.mode, Mode::Time(60));
    assert_eq!(s.settings.word_list, "english_1k");
    assert!(s.settings.punctuation);
    s.open_link("?mode=time-60&punct=0");
    assert!(!s.settings.punctuation);
}

#[test]
fn opening_a_link_does_not_save_over_your_own_setup() {
    let mut s = State::ephemeral(1);
    s.update_settings(|x| {
        x.set_mode(Mode::Words(50));
        x.punctuation = true;
    });
    s.open_link("?mode=time-15&list=english_1k&punct=0&caps=0&numbers=0");
    assert_eq!(s.settings.mode, Mode::Time(15), "the link's test is the one on screen");
    let saved = s.store.settings();
    assert_eq!(saved.mode, Mode::Words(50));
    assert!(saved.punctuation);
    assert_eq!(saved.word_list, DEFAULT_WORD_LIST);
}

#[test]
fn a_link_to_a_screen_opens_it() {
    let mut s = State::ephemeral(1);
    s.open_link("?screen=stats");
    assert_eq!(s.screen, Screen::Stats);
    s.open_link("?screen=settings");
    assert_eq!(s.screen, Screen::Settings);
    s.open_link("");
    assert_eq!(s.screen, Screen::Typing, "a bare address is the typing screen");
}

#[test]
fn a_link_cannot_make_the_app_lie_about_what_it_has() {
    let mut s = State::ephemeral(1);
    s.open_link("?mode=time-30&list=a_list_nobody_has");
    assert_eq!(s.settings.word_list, DEFAULT_WORD_LIST);
    s.open_link("?mode=time-999999");
    assert_eq!(s.settings.mode, Mode::Time(3600), "out-of-range lengths are brought back into range");
    s.open_link("?mode=banana&screen=nowhere&x=y");
    assert_eq!(s.screen, Screen::Typing);
}

#[test]
fn an_address_the_app_could_not_follow_is_rewritten_to_what_it_shows() {
    for query in [
        "?mode=time-30&list=a_list_nobody_has&punct=0&numbers=0",
        "?mode=time-999999&list=english_200&punct=0&numbers=0",
        "?mode=time-30",
        "?numbers=0&punct=0&list=english_200&mode=time-30",
        "?mode=time-30&list=english_200&punct=0&numbers=0&utm_source=x",
        "?utm_source=x",
        "",
    ] {
        let mut s = State::ephemeral(1);
        s.open_link(query);
        let (written, push) = sync(&mut s).unwrap_or_else(|| panic!("{query:?} was left in the address"));
        assert_eq!(written, s.link_now().query());
        assert!(!push, "{query:?}: the entry is rewritten, not added to");
    }
    // An address the app wrote itself is left as it is.
    let mut s = State::ephemeral(1);
    s.open_link("?mode=time-30&list=english_200&punct=0&caps=0&numbers=0");
    assert_eq!(sync(&mut s), None);
}

#[test]
fn the_address_follows_the_app() {
    let mut s = State::ephemeral(1);
    // Nothing written yet: the first look rewrites the entry the page loaded with.
    assert_eq!(sync(&mut s), Some(("?mode=time-30&list=english_200&punct=0&caps=0&numbers=0".to_owned(), false)));
    assert_eq!(sync(&mut s), None, "nothing changed, nothing to write");

    // Another test setup: the same page, so the current entry is rewritten.
    s.update_settings(|x| x.set_mode(Mode::Words(25)));
    assert_eq!(sync(&mut s), Some(("?mode=words-25&list=english_200&punct=0&caps=0&numbers=0".to_owned(), false)));

    // Another screen: a new entry, so Back has somewhere to go.
    s.go(Screen::Stats);
    assert_eq!(sync(&mut s), Some(("?screen=stats".to_owned(), true)));
    s.go(Screen::Settings);
    assert_eq!(sync(&mut s), Some(("?screen=settings".to_owned(), true)));
}

#[test]
fn settings_a_test_does_not_use_change_nothing_in_the_address() {
    let mut s = State::ephemeral(1);
    s.update_settings(|x| x.set_mode(Mode::Quote(QuoteLen::Short)));
    sync(&mut s);
    s.update_settings(|x| x.punctuation = true);
    s.update_settings(|x| x.word_list = "english_1k".into());
    assert_eq!(sync(&mut s), None);
}

#[test]
fn a_refused_write_is_tried_again() {
    let mut s = State::ephemeral(1);
    sync(&mut s);
    s.go(Screen::Stats);
    assert!(s.sync_link(|_, _| false), "the browser refused: try again");
    assert_eq!(sync(&mut s), Some(("?screen=stats".to_owned(), true)), "still a new entry the second time");
    assert_eq!(sync(&mut s), None);
}

#[test]
fn going_back_does_not_write_the_address_again() {
    let mut s = State::ephemeral(1);
    s.update_settings(|x| x.set_mode(Mode::Words(50)));
    let (typing, _) = sync(&mut s).unwrap();
    s.go(Screen::Stats);
    sync(&mut s);

    // The browser went Back: it is the one that changed the address, the app only follows.
    s.open_link(&typing);
    assert_eq!(s.screen, Screen::Typing);
    assert_eq!(sync(&mut s), None);
    // And Forward again.
    s.open_link("?screen=stats");
    assert_eq!(s.screen, Screen::Stats);
    assert_eq!(sync(&mut s), None);
}

#[test]
fn finishing_a_test_does_not_add_an_entry() {
    let mut s = State::ephemeral(1);
    s.update_settings(|x| x.set_mode(Mode::Words(10)));
    sync(&mut s);
    typhra::demo::finish(&mut s, typhra::demo::Typist::new(70.0));
    assert_eq!(s.screen, Screen::Results);
    assert_eq!(sync(&mut s), None, "a result is not a place to link to");
    s.new_test();
    assert_eq!(sync(&mut s), None);
}

#[test]
fn the_settings_search_is_in_the_address_without_adding_entries() {
    let mut s = State::ephemeral(1);
    sync(&mut s);
    s.go(Screen::Settings);
    assert_eq!(sync(&mut s), Some(("?screen=settings".to_owned(), true)));
    for typed in ["c", "ca", "car", "caret"] {
        s.settings_query = rune::TextEdit::new(typed);
        assert_eq!(sync(&mut s), Some((format!("?screen=settings&q={typed}"), false)), "each letter rewrites the entry");
    }

    // Back to typing (a new entry), then Forward: the search comes back with the screen.
    s.go(Screen::Typing);
    assert_eq!(s.settings_query.text, "", "leaving the settings clears the search");
    sync(&mut s);
    s.open_link("?screen=settings&q=caret");
    assert_eq!(s.screen, Screen::Settings);
    assert_eq!(s.settings_query.text, "caret");
    assert_eq!(sync(&mut s), None);

    // A link to the settings without a search clears one.
    s.open_link("?screen=settings");
    assert_eq!(s.settings_query.text, "");
}

#[test]
fn the_search_field_holds_no_more_than_a_link_can() {
    let mut s = State::ephemeral(1);
    s.go(Screen::Settings);
    s.settings_query = rune::TextEdit::new("x".repeat(150));
    s.cap_search();
    assert_eq!(s.settings_query.text.chars().count(), typhra::route::MAX_SEARCH);
    let (query, _) = sync(&mut s).unwrap();
    s.go(Screen::Typing);
    s.open_link(&query);
    assert_eq!(s.settings_query.text, "x".repeat(typhra::route::MAX_SEARCH), "it comes back whole");
}

#[test]
fn the_link_of_a_shared_address_is_the_address_the_app_writes() {
    let mut s = State::ephemeral(1);
    s.open_link("?mode=time-60&list=english_1k&punct=0&caps=0&numbers=1");
    assert_eq!(s.link_now().query(), "?mode=time-60&list=english_1k&punct=0&caps=0&numbers=1");
}
