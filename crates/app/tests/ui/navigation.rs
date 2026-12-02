use super::*;

#[test]
fn the_mode_bar_switches_mode_and_starts_a_new_test() {
    let mut rt = app_with(|_| {});
    assert_eq!(rt.state.settings.mode, Mode::Time(30));
    press(&mut rt, &keys::mode("words"));
    assert_eq!(rt.state.settings.mode, Mode::Words(25));
    assert_eq!(rt.state.session.words.len(), 25);
    press(&mut rt, &keys::words(10));
    assert_eq!(rt.state.session.words.len(), 10);
    press(&mut rt, &keys::mode("time"));
    press(&mut rt, &keys::time(60));
    assert_eq!(rt.state.settings.mode, Mode::Time(60));
    press(&mut rt, keys::OPT_PUNCTUATION);
    assert!(rt.state.settings.punctuation);
    // The choice was saved.
    assert_eq!(rt.state.store.settings().mode, Mode::Time(60));
    assert!(rt.state.store.settings().punctuation);
    // And pressing a control did not steal the keyboard from the test.
    let first = rt.state.session.words[0].text();
    type_text(&mut rt, &first[..1]);
    assert_eq!(rt.state.session.phase, Phase::Running);
}

#[test]
fn the_selection_pill_follows_the_chosen_mode() {
    let mut rt = app_with(|_| {});
    let inside = |rt: &Runtime<State>, pill: &str, chip: &str| {
        let (p, c) = (element(rt, pill).target, element(rt, chip).target);
        (p[0] - c[0]).abs() < 1.0 && (p[2] - c[2]).abs() < 1.0
    };
    assert!(inside(&rt, &keys::selected(keys::MODE_GROUP), "mode-time"));
    assert!(inside(&rt, &keys::selected(keys::PARAM_GROUP), "time-30"));
    press(&mut rt, &keys::mode("words"));
    settle(&mut rt, 1.0);
    assert!(inside(&rt, &keys::selected(keys::MODE_GROUP), "mode-words"), "the pill moved to the new mode");
    assert!(inside(&rt, &keys::selected(keys::PARAM_GROUP), "words-25"));
    // Zen has no parameter to choose, so no second pill.
    press(&mut rt, &keys::mode("zen"));
    settle(&mut rt, 1.0);
    assert!(!has(&rt, &keys::selected(keys::PARAM_GROUP)));
    // The pill is decoration: it never takes the press meant for the chip under it.
    assert!(element(&rt, &keys::selected(keys::MODE_GROUP)).inert);
}

#[test]
fn tab_moves_through_the_controls_and_enter_presses_the_focused_one() {
    let mut rt = app_with(|_| {}); // A time test: in a custom one the decoration toggles are off and skipped.
    assert!(!rt.state.has_focus);
    key(&mut rt, Key::Tab);
    settle(&mut rt, 0.2);
    assert!(rt.state.has_focus, "the first tab focuses the reset button");

    // On from the reset button: the footer's links (GitHub, Email), round to the logo, the menu
    // (Practice, Stats, Settings), then the mode bar.
    for _ in 0..7 {
        key(&mut rt, Key::Tab);
        settle(&mut rt, 0.1);
    }
    assert!(!rt.state.settings.punctuation);
    key(&mut rt, Key::Enter);
    settle(&mut rt, 0.2);
    assert!(rt.state.settings.punctuation, "enter pressed the punctuation toggle");

    // Shift+Tab goes back to the menu; Enter on Settings opens it.
    key_with(&mut rt, Key::Tab, Mods { shift: true, ..Mods::default() });
    settle(&mut rt, 0.1);
    key(&mut rt, Key::Enter);
    settle(&mut rt, 0.2);
    assert_eq!(rt.state.screen, Screen::Settings);
}

#[test]
fn the_logo_takes_you_home_to_practice() {
    let mut rt = app();
    rt.state.go(Screen::Stats);
    settle(&mut rt, 1.0);
    press(&mut rt, keys::LOGO);
    assert_eq!(rt.state.screen, Screen::Typing);
    assert_eq!(element(&rt, keys::LOGO).role, "link");
}

#[test]
fn the_restart_button_starts_a_new_test() {
    let mut rt = app_with(|_| {});
    let words = |rt: &Runtime<State>| -> Vec<String> { rt.state.session.words.iter().take(10).map(|w| w.text()).collect() };
    let first = words(&rt);
    let typed = first[0].clone();
    type_text(&mut rt, &typed);
    // The buttons hide while a test runs; Tab brings them up.
    key(&mut rt, Key::Tab);
    settle(&mut rt, 0.6);
    assert_eq!(element(&rt, keys::RESET).label.as_deref(), Some("Restart"));
    press(&mut rt, keys::RESET);
    assert_eq!(rt.state.session.phase, Phase::Idle);
    assert_ne!(words(&rt), first, "with new words");
}

fn hover(rt: &mut Runtime<State>, button: &str) {
    let (x, y) = rt.find(button).unwrap_or_else(|| panic!("no {button}"));
    rt.pointer_move(x, y);
    settle(rt, 0.05);
}

#[test]
fn a_pointed_icon_plays_its_move_and_again_each_time() {
    let mut rt = app();
    settle(&mut rt, 0.5);
    assert!(has(&rt, &keys::icon(keys::NAV_STATS)), "at rest it is the still drawing");
    let place = drawn(&rt, &keys::icon(keys::NAV_STATS)).0;
    hover(&mut rt, keys::NAV_STATS);
    assert!(
        has(&rt, &keys::icon_playing(keys::NAV_STATS, 1)) && !has(&rt, &keys::icon(keys::NAV_STATS)),
        "pointed at, it is the drawing that moves"
    );
    assert_eq!(drawn(&rt, &keys::icon_playing(keys::NAV_STATS, 1)).0, place, "in the same place: the parts move, not the icon");
    assert_eq!(
        rt.presented_pose(&keys::icon_playing(keys::NAV_STATS, 1)).map(|p| (p.scale(), p.rotation())),
        Some((1.0, 0.0)),
        "and neither grown nor turned"
    );
    // Leaving early lets the move finish; the still drawing is back once it has.
    rt.pointer_move(1.0, 1.0);
    settle(&mut rt, 0.05);
    assert!(has(&rt, &keys::icon_playing(keys::NAV_STATS, 1)), "the move is not cut short");
    settle(&mut rt, 1.2);
    hover(&mut rt, keys::NAV_SETTINGS);
    assert!(has(&rt, &keys::icon(keys::NAV_STATS)) && has(&rt, &keys::icon_playing(keys::NAV_SETTINGS, 1)));
    hover(&mut rt, keys::NAV_STATS);
    assert!(has(&rt, &keys::icon_playing(keys::NAV_STATS, 2)), "pointing at it again plays the move again");
}

#[test]
fn with_motion_off_icons_do_not_move() {
    let mut rt = app_with(|s| s.update_settings(|x| x.motion = Motion::Off));
    settle(&mut rt, 0.5);
    hover(&mut rt, keys::NAV_STATS);
    settle(&mut rt, 0.8);
    assert!(has(&rt, &keys::icon(keys::NAV_STATS)) && !has(&rt, &keys::icon_playing(keys::NAV_STATS, 1)));
    assert_eq!(element(&rt, keys::TOOLTIP_TEXT).text.as_deref(), Some("Stats"), "but it is still named");
}

#[test]
fn the_menu_is_icons_named_when_focused() {
    let mut rt = app();
    settle(&mut rt, 0.2);
    assert!(!has(&rt, keys::TOOLTIP), "nothing is named at rest");
    // The reset button, the footer's two links, then the logo, then the menu.
    for _ in 0..5 {
        key(&mut rt, Key::Tab);
    }
    settle(&mut rt, 0.2);
    assert!(element(&rt, keys::NAV_TEST).focused);
    assert_eq!(element(&rt, keys::TOOLTIP_TEXT).text.as_deref(), Some("Practice"));
    key(&mut rt, Key::Tab);
    settle(&mut rt, 0.2);
    assert_eq!(element(&rt, keys::TOOLTIP_TEXT).text.as_deref(), Some("Stats"));
}

#[test]
fn typing_takes_the_keyboard_back_from_a_focused_control() {
    let mut rt = app();
    key(&mut rt, Key::Tab);
    settle(&mut rt, 0.2);
    assert!(rt.state.has_focus);
    type_text(&mut rt, "t");
    settle(&mut rt, 0.2);
    assert_eq!(rt.state.session.phase, Phase::Running);
    assert!(!rt.state.has_focus, "the first letter drops the focus");
}

#[test]
fn a_screen_comes_in_from_the_side_it_sits_on_in_the_menu() {
    let mut rt = app();
    settle(&mut rt, 0.2);
    press(&mut rt, keys::NAV_SETTINGS);
    assert_eq!(rt.state.screen, Screen::Settings);
    settle(&mut rt, 0.12);
    // Settings is to the right of Practice: it starts a little to the right and see-through.
    let ([x, ..], opacity) = drawn(&rt, keys::SETTINGS);
    assert!(x > 1.0, "still travelling in from the right: {x}");
    assert!(opacity < 0.9, "still fading in: {opacity}");
    settle(&mut rt, 1.0);
    let ([x, ..], opacity) = drawn(&rt, keys::SETTINGS);
    assert!(x.abs() < 0.5 && opacity > 0.99, "at rest in its place: {x}, {opacity}");
    assert!(!has(&rt, keys::TYPING), "the old screen is gone");

    // Stats is to the left of Settings, so it comes in from the left, with its heading.
    press(&mut rt, keys::NAV_STATS);
    settle(&mut rt, 0.12);
    assert!(drawn(&rt, keys::STATS_EMPTY).0[0] < element(&rt, keys::STATS_EMPTY).target[0] - 1.0);
    assert!(drawn(&rt, keys::TITLE_STATS).1 < 0.9);
    settle(&mut rt, 1.0);
    assert!(drawn(&rt, keys::TITLE_STATS).1 > 0.99);
}

#[test]
fn a_screen_changed_from_the_command_palette_still_comes_in() {
    let mut rt = app();
    settle(&mut rt, 0.2);
    command_p(&mut rt);
    type_text(&mut rt, "settings");
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.screen, Screen::Settings);
    settle(&mut rt, 0.12);
    assert!(drawn(&rt, keys::SETTINGS).1 < 0.9, "fading in, though the palette's commits are instant");
}

#[test]
fn with_motion_off_screens_cut() {
    let mut rt = app_with(|s| s.update_settings(|x| x.motion = Motion::Off));
    settle(&mut rt, 0.2);
    press(&mut rt, keys::NAV_SETTINGS);
    rt.frame(FRAME);
    let ([x, ..], opacity) = drawn(&rt, keys::SETTINGS);
    assert!(x.abs() < 0.5 && opacity > 0.99, "there at once: {x}, {opacity}");
    assert!(rt.presented(keys::TYPING).is_none_or(|(_, opacity)| opacity < 0.01), "and the old screen is not");
}

#[test]
fn the_footer_links_open_github_and_mail() {
    let mut rt = app();
    rt.take_url_requests();
    press(&mut rt, keys::FOOTER_GITHUB);
    press(&mut rt, keys::FOOTER_MAIL);
    assert_eq!(rt.take_url_requests(), vec![typhra::view::GITHUB_URL.to_string(), typhra::view::MAIL_URL.to_string()]);
    assert_eq!(element(&rt, keys::FOOTER_GITHUB).role, "link");
    // Pressing a link does not leave the screen you were on.
    assert_eq!(rt.state.screen, Screen::Typing);
}

#[test]
fn the_footer_icons_are_named_over_them() {
    let mut rt = app();
    rt.state.go(Screen::Stats);
    settle(&mut rt, 1.0);
    hover(&mut rt, keys::FOOTER_MAIL);
    settle(&mut rt, 0.5);
    assert_eq!(element(&rt, keys::TOOLTIP_TEXT).text.as_deref(), Some("Email"));
    assert!(element(&rt, keys::TOOLTIP).target[1] < element(&rt, keys::FOOTER_MAIL).target[1], "the name sits over the icon");
}

#[test]
fn the_mode_bar_fits_what_it_holds_and_stays_centred() {
    let mut rt = app_with(|_| {});
    settle(&mut rt, 1.0);
    let centre = |rt: &Runtime<State>| {
        let bar = element(rt, keys::MODE_BAR).target;
        bar[0] + bar[2] / 2.0
    };
    let middle = centre(&rt);
    let mut widths = Vec::new();
    for family in ["words", "quote", "zen", "custom", "time"] {
        press(&mut rt, &keys::mode(family));
        settle(&mut rt, 1.0);
        let bar = element(&rt, keys::MODE_BAR).target;
        assert!((centre(&rt) - middle).abs() < 0.5, "{family}: the bar left the middle");
        // No empty room at its right end: the last chip ends where the bar's padding starts.
        let right = rt
            .elements()
            .iter()
            .filter(|e| e.role == "button" && (e.target[1] - bar[1]).abs() < bar[3])
            .map(|e| e.target[0] + e.target[2])
            .fold(0.0, f32::max);
        assert!(bar[0] + bar[2] - right < 8.0, "{family}: the bar runs {} past its last chip", bar[0] + bar[2] - right);
        assert_eq!(has(&rt, keys::PARAMS), family != "zen", "{family}: a slot only for a mode with choices");
        widths.push(bar[2]);
    }
    assert!(widths[2] < widths[0], "zen, with no choices, is narrower than words: {widths:?}");
}

#[test]
fn the_mode_bar_eases_to_its_new_width() {
    let mut rt = app_with(|_| {});
    settle(&mut rt, 1.0);
    let from = rt.presented(keys::MODE_BAR).expect("the bar is drawn").0[2];
    press(&mut rt, &keys::mode("zen"));
    settle(&mut rt, 1.0);
    let to = rt.presented(keys::MODE_BAR).expect("the bar is drawn").0[2];
    press(&mut rt, &keys::mode("time"));
    rt.frame(0.03);
    let between = rt.presented(keys::MODE_BAR).expect("the bar is drawn").0[2];
    assert!(between > to + 1.0 && between < from - 1.0, "part way from {to} back to {from}: {between}");
}

#[test]
fn custom_sets_a_time_or_word_count_of_your_own() {
    let mut rt = app_with(|_| {});
    press(&mut rt, &keys::custom_amount("time"));
    settle(&mut rt, 0.3);
    assert!(has(&rt, keys::AMOUNT_DIALOG));
    // Something it can't read keeps the dialog open and says why.
    rt.state.amount_edit = rune::TextEdit::new("soon");
    press(&mut rt, keys::AMOUNT_SAVE);
    assert!(has(&rt, keys::AMOUNT_ERROR));
    assert_eq!(rt.state.settings.mode, Mode::Time(30));

    rt.state.amount_edit = rune::TextEdit::new("1m30s");
    press(&mut rt, keys::AMOUNT_SAVE);
    settle(&mut rt, 0.3);
    assert!(!has(&rt, keys::AMOUNT_DIALOG));
    assert_eq!(rt.state.settings.mode, Mode::Time(90));
    assert_eq!(rt.state.store.settings().mode, Mode::Time(90), "saved");
    // A length of your own is selected under custom, and switching away and back keeps it.
    let selected = element(&rt, &keys::selected(keys::PARAM_GROUP)).target;
    assert!((selected[0] - element(&rt, &keys::custom_amount("time")).target[0]).abs() < 1.0);
    press(&mut rt, &keys::mode("words"));
    press(&mut rt, &keys::mode("time"));
    assert_eq!(rt.state.settings.mode, Mode::Time(90));

    // Words, with Enter in the field.
    press(&mut rt, &keys::mode("words"));
    press(&mut rt, &keys::custom_amount("words"));
    settle(&mut rt, 0.3);
    rt.state.amount_edit = rune::TextEdit::new("37");
    key(&mut rt, Key::Enter);
    settle(&mut rt, 0.3);
    assert_eq!(rt.state.settings.mode, Mode::Words(37));
    assert_eq!(rt.state.session.words.len(), 37);
    assert!(!has(&rt, keys::AMOUNT_DIALOG));
}

#[test]
fn capitals_are_a_choice_of_their_own() {
    let mut rt = app_with(|_| {});
    press(&mut rt, keys::OPT_PUNCTUATION);
    assert!(rt.state.settings.punctuation && !rt.state.settings.capitals);
    let text = |rt: &Runtime<State>| rt.state.session.words.iter().map(|w| w.text()).collect::<Vec<_>>().join(" ");
    assert!(!text(&rt).chars().any(char::is_uppercase), "punctuation alone brings no capitals");
    press(&mut rt, keys::OPT_CAPITALS);
    assert!(rt.state.settings.capitals);
    assert!(rt.state.store.settings().capitals, "saved");
    assert!(text(&rt).starts_with(char::is_uppercase), "the first sentence opens with a capital");
}

#[test]
fn a_quote_is_typed_as_written_whatever_the_decorations() {
    let mut rt = app_with(|s| s.update_settings(|x| (x.punctuation, x.capitals, x.numbers) = (true, true, true)));
    press(&mut rt, &keys::mode("quote"));
    for chip in [keys::OPT_PUNCTUATION, keys::OPT_CAPITALS, keys::OPT_NUMBERS] {
        assert!(!element(&rt, chip).focusable, "{chip} can't be reached in a quote");
        press(&mut rt, chip);
    }
    assert!(rt.state.settings.punctuation && rt.state.settings.capitals && rt.state.settings.numbers, "pressing changed nothing");
    // The choices come back with a generated test.
    press(&mut rt, &keys::mode("time"));
    press(&mut rt, keys::OPT_NUMBERS);
    assert!(!rt.state.settings.numbers);
}
