use super::*;

#[test]
fn the_command_palette_runs_commands_from_the_keyboard() {
    let mut rt = app();
    command_p(&mut rt);
    assert!(has(&rt, keys::PALETTE));
    assert_eq!(rt.presented_focus_key(), Some(keys::PALETTE_INPUT), "the query field has the keyboard");

    // Typing goes to the query, not to the test underneath.
    type_text(&mut rt, "theme pap");
    assert_eq!(rt.state.palette_query.text, "theme pap");
    assert_eq!(rt.state.session.phase, Phase::Idle);
    assert!(has(&rt, &keys::command("theme: paper")));
    assert!(!has(&rt, &keys::command("theme: slate")));

    key(&mut rt, Key::Enter);
    settle(&mut rt, 0.5);
    assert_eq!(rt.state.settings.theme, "paper");
    assert!(!has(&rt, keys::PALETTE), "running a command closes the palette");

    // And the keyboard is back with the test.
    type_text(&mut rt, "t");
    assert_eq!(rt.state.session.phase, Phase::Running);
}

#[test]
fn the_palette_moves_with_arrows_and_closes_with_escape() {
    let mut rt = app();
    command_p(&mut rt);
    type_text(&mut rt, "mode: time");
    key(&mut rt, Key::Down);
    key(&mut rt, Key::Down);
    assert_eq!(rt.state.palette_index, 2);
    key(&mut rt, Key::Up);
    assert_eq!(rt.state.palette_index, 1);
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.settings.mode, Mode::Time(30), "the second time mode");

    command_p(&mut rt);
    key(&mut rt, Key::Escape);
    settle(&mut rt, 0.5);
    assert!(!has(&rt, keys::PALETTE));
    assert_eq!(rt.state.settings.mode, Mode::Time(30), "escape changes nothing");
}

#[test]
fn custom_text_is_edited_in_a_dialog_and_becomes_the_test() {
    let mut rt = app_with(|_| {});
    press(&mut rt, &keys::mode("custom"));
    press(&mut rt, keys::CUSTOM_EDIT);
    settle(&mut rt, 0.3);
    assert!(has(&rt, keys::CUSTOM_TEXT_DIALOG));
    type_text(&mut rt, "hello brave new world");
    assert_eq!(rt.state.custom_edit.text, "hello brave new world");
    press(&mut rt, keys::CUSTOM_SAVE);
    settle(&mut rt, 0.5);
    assert!(!has(&rt, keys::CUSTOM_TEXT_DIALOG));
    assert_eq!(rt.state.settings.custom_text, "hello brave new world");
    assert_eq!(rt.state.session.words.len(), 4);
    assert_eq!(rt.state.store.settings().custom_text, "hello brave new world");
    type_text(&mut rt, "h");
    assert_eq!(rt.state.session.phase, Phase::Running, "the keyboard went back to the test");
}
