use super::*;

#[test]
fn a_theme_can_be_imported_from_json_and_bad_json_says_why() {
    let mut rt = app();
    press(&mut rt, keys::NAV_SETTINGS);
    settle(&mut rt, 0.3);
    rt.update(|_, tx| tx.scroll_into_view(keys::THEME_IMPORT));
    settle(&mut rt, 1.0);
    press(&mut rt, keys::THEME_IMPORT);
    settle(&mut rt, 0.3);
    type_text(&mut rt, "{ nope");
    press(&mut rt, keys::IMPORT_SAVE);
    assert!(has(&rt, keys::THEME_IMPORT_ERROR));
    assert!(has(&rt, keys::THEME_IMPORT_DIALOG), "the dialog stays open on an error");

    rt.update(|s, _| {
        s.import_edit = rune::TextEdit::new(r##"{"name":"Mint","light":{"bg":"#f2fbf6","text":"#10231a","accent":"#0f9d68"}}"##)
    });
    rt.frame(FRAME);
    press(&mut rt, keys::IMPORT_SAVE);
    settle(&mut rt, 0.8);
    assert!(!has(&rt, keys::THEME_IMPORT_DIALOG));
    assert_eq!(rt.state.settings.theme, "mint");
    assert!(has(&rt, &keys::theme("mint")));
    assert!(rt.state.store.custom_themes().is_some_and(|json| json.contains("Mint")), "and it is saved");

    press(&mut rt, &keys::theme_remove("mint"));
    settle(&mut rt, 0.5);
    assert_eq!(rt.state.settings.theme, "navy", "removing the active theme falls back to the default");
    assert!(!has(&rt, &keys::theme("mint")));
}

#[test]
fn keycaps_are_plastic_on_a_theme_that_says_so() {
    let keyboard = |theme: &'static str| {
        app_with(move |s| {
            s.update_settings(|x| {
                x.show_keyboard = true;
                x.theme = theme.into();
            })
        })
    };
    let rt = keyboard("rune");
    assert!(has(&rt, &keys::plastic('a')) && has(&rt, &keys::plastic(' ')));
    let rt = keyboard("navy");
    assert!(has(&rt, &keys::key_cap('a')) && !has(&rt, &keys::plastic('a')));
}

#[test]
fn changing_a_built_in_theme_makes_an_edited_copy() {
    let mut rt = app_with(|s| s.update_settings(|x| x.theme = "rune".into()));
    press(&mut rt, keys::NAV_SETTINGS);
    settle(&mut rt, 0.5);
    rt.update(|_, tx| tx.scroll_into_view(keys::setting("typed-letters")));
    settle(&mut rt, 1.0);

    // Choosing what the preset already has changes nothing.
    press(&mut rt, &keys::option("ignition", "glow"));
    assert_eq!(rt.state.settings.theme, "rune");

    press(&mut rt, &keys::option("ignition", "plain"));
    assert_eq!(rt.state.settings.theme, "rune-edited", "the change went to a copy");
    assert_eq!(rt.state.theme().name, "Rune (edited)");
    assert_eq!(rt.state.theme().ignition, Ignition::Plain);
    let rune = rt.state.themes.iter().find(|t| t.id == "rune").unwrap();
    assert_eq!(rune.ignition, Ignition::Glow, "the preset is as it was");

    // The next change edits the same copy, and it is all saved.
    rt.update(|_, tx| tx.scroll_into_view(keys::setting("mistakes")));
    settle(&mut rt, 1.0);
    press(&mut rt, &keys::option("mistakes", "underline"));
    assert_eq!(rt.state.theme().error_fx, ErrorFx::Underline);
    assert_eq!(rt.state.settings.theme, "rune-edited");
    assert_eq!(rt.state.themes.iter().filter(|t| t.custom).count(), 1);
    let stored = Theme::custom_from_json(&rt.state.store.custom_themes().unwrap(), &Theme::builtin());
    assert_eq!(stored.len(), 1);
    assert_eq!((stored[0].ignition, stored[0].error_fx), (Ignition::Plain, ErrorFx::Underline));
    assert_eq!(stored[0].surface, Surface::Grain, "what was not changed is kept");

    // A colour opens a picker; it changes the copy too.
    rt.update(|_, tx| tx.scroll_into_view(keys::setting("colours")));
    settle(&mut rt, 1.0);
    press(&mut rt, &keys::colour("accent"));
    assert!(has(&rt, keys::COLOR_PICKER));
    rt.state.tweak_theme(Tweak::Color(typhra::theme::ColorSlot::Accent, rune::oklch(0.6, 0.2, 260.0)));
    rt.frame(FRAME);
    assert_eq!(rt.state.settings.theme, "rune-edited");
    assert!(has(&rt, keys::COLOR_PICKER), "the picker stays open while you edit");
}

#[test]
fn glass_gets_a_mesh_background_and_a_frosted_mode_bar() {
    let themed = |theme: &'static str| app_with(move |s| s.update_settings(|x| x.theme = theme.into()));
    let rt = themed("glass");
    assert!(has(&rt, keys::MESH));
    assert!(element(&rt, keys::MODE_BAR).backdrop_blur > 1.0, "the mode bar frosts what is behind it");

    // With GPU effects paused there is nothing behind it to frost, and on a flat theme never.
    let mut rt = themed("glass");
    rt.update(|s, _| s.gpu_paused = true);
    rt.frame(FRAME);
    assert!(!has(&rt, keys::MESH));
    assert_eq!(element(&rt, keys::MODE_BAR).backdrop_blur, 0.0);
    let rt = themed("slate");
    assert!(!has(&rt, keys::MESH));
    assert_eq!(element(&rt, keys::MODE_BAR).backdrop_blur, 0.0);
}

#[test]
fn the_theme_sound_setting_follows_the_theme() {
    use typhra_core::SoundPack;
    let mut s = State::ephemeral(3);
    assert_eq!(s.sound_pack(), SoundPack::Off, "sound is off by default");
    s.update_settings(|x| x.sound = SoundPack::Theme);
    assert_eq!(s.sound_pack(), SoundPack::Thock, "slate thocks");
    s.update_settings(|x| x.theme = "rune".into());
    assert_eq!(s.sound_pack(), SoundPack::Stone);
    s.update_settings(|x| x.theme = "neon".into());
    assert_eq!(s.sound_pack(), SoundPack::Synth);
    // A pack chosen by name wins over the theme.
    s.update_settings(|x| x.sound = SoundPack::Typewriter);
    assert_eq!(s.sound_pack(), SoundPack::Typewriter);
}

#[test]
fn choosing_a_theme_sets_its_font() {
    let mut s = State::ephemeral(3);
    s.update_settings(|x| x.theme = "terminal".into());
    assert_eq!(s.font_family(), "VT323", "a theme is a preset: it brings its font");
    assert_eq!(s.store.settings().font_family, "VT323", "and the font setting says so");
    s.fonts_dirty = false;
    s.update_settings(|x| x.theme = "rune".into());
    assert_eq!(s.font_family(), "Crimson Text");
    assert!(s.fonts_dirty, "a theme with another font swaps the slots");
    // Editing the theme makes a copy, which keeps the theme's font.
    s.tweak_theme(typhra::theme::Tweak::Caret(typhra::theme::CaretGlow::Plain));
    assert!(s.theme().custom);
    assert_eq!(s.font_family(), "Crimson Text");
    s.update_settings(|x| x.theme = "terminal".into());
    assert_eq!(s.font_family(), "VT323");
}

#[test]
fn choosing_a_font_on_a_built_in_theme_makes_your_own_copy() {
    let mut s = State::ephemeral(3);
    s.update_settings(|x| x.theme = "rune".into());
    s.set_font("Inter".into());
    assert_eq!(s.settings.theme, "rune-edited", "the font goes into a copy");
    assert!(s.theme().custom);
    assert_eq!((s.theme().font.as_str(), s.font_family()), ("Inter", "Inter"));
    assert_eq!(s.store.settings().font_family, "Inter", "saved");
    assert!(s.store.custom_themes().is_some_and(|json| json.contains("Inter")), "and the copy carries it");
    let rune = s.themes.iter().find(|t| t.id == "rune").unwrap();
    assert_eq!(rune.font, "Crimson Text", "the preset is unchanged");

    // Another font changes the copy rather than making a second one.
    s.set_font("VT323".into());
    assert_eq!(s.settings.theme, "rune-edited");
    assert_eq!(s.theme().font, "VT323");
    assert_eq!(s.themes.iter().filter(|t| t.custom).count(), 1);

    // Choosing the theme's own font again changes nothing and makes no copy.
    s.update_settings(|x| x.theme = "terminal".into());
    s.set_font("VT323".into());
    assert_eq!(s.settings.theme, "terminal");
}

#[test]
fn removing_the_active_theme_brings_the_defaults_font() {
    let mut s = State::ephemeral(3);
    s.update_settings(|x| x.theme = "terminal".into());
    s.set_font("Inter".into());
    s.remove_theme("terminal-edited");
    assert_eq!(s.settings.theme, "navy");
    assert_eq!(s.font_family(), s.theme().font, "the font went with the theme");
}

#[test]
fn a_font_chosen_apart_from_the_theme_becomes_a_new_theme() {
    use typhra_storage::{MemoryStorage, Storage, Store};
    let memory = MemoryStorage::new();
    memory.save("settings", r#"{"version":3,"theme":"terminal","font_family":"Inter"}"#).unwrap();
    let s = State::with_store(Store::new(Box::new(memory)), 3);
    assert_eq!(s.font_family(), "Inter", "nothing on screen changes");
    assert_eq!(s.settings.theme, "terminal-edited");
    assert_eq!(s.theme().font, "Inter");
    assert_eq!(s.store.settings().theme, "terminal-edited", "saved, so it is settled");
    assert!(s.notice.as_ref().is_some_and(|(m, _)| m.contains("Fonts now belong to the theme")), "said out loud: {:?}", s.notice);
}

#[test]
fn a_font_that_followed_the_theme_keeps_the_themes_font_by_name() {
    use typhra_storage::{MemoryStorage, Storage, Store};
    let memory = MemoryStorage::new();
    memory.save("settings", r#"{"version":3,"theme":"terminal","font_family":"theme"}"#).unwrap();
    let s = State::with_store(Store::new(Box::new(memory)), 3);
    assert_eq!(s.settings.font_family, "VT323");
    assert_eq!(s.store.settings().font_family, "VT323", "saved, so it is settled");
}

#[test]
fn round_icons_from_an_older_version_become_a_new_theme() {
    use typhra_core::IconStyle;
    use typhra_storage::{MemoryStorage, Storage, Store};
    let open = |settings: &str| {
        let memory = MemoryStorage::new();
        memory.save("settings", settings).unwrap();
        State::with_store(Store::new(Box::new(memory)), 3)
    };
    let s = open(r#"{"version":1,"theme":"rune","icons":"round"}"#);
    assert_eq!((s.theme().id.as_str(), s.theme().icons), ("rune-edited", IconStyle::Round));
    assert!(s.theme().custom);
    assert_eq!(s.themes.iter().find(|t| t.id == "rune").unwrap().icons, IconStyle::Cut, "rune stays as it was");
    assert!(s.notice.as_ref().is_some_and(|(m, _)| m.contains("Rune (edited)")), "{:?}", s.notice);
    // Saved: the next launch finds the new theme and no old choice to act on again.
    let saved = s.store.settings();
    assert_eq!((saved.theme.as_str(), saved.legacy_icons), ("rune-edited", None));
    // On a theme that is round already, or with cut chosen, nothing new is made.
    for settings in [r#"{"version":1,"theme":"glass","icons":"round"}"#, r#"{"version":1,"theme":"rune","icons":"cut"}"#] {
        let s = open(settings);
        assert!(!s.theme().custom && s.notice.is_none(), "{settings}");
    }
}

#[test]
fn icons_are_part_of_the_theme() {
    use typhra::theme::Tweak;
    use typhra_core::IconStyle;
    let mut s = State::ephemeral(3);
    s.update_settings(|x| x.theme = "glass".into());
    assert_eq!(s.theme().icons, IconStyle::Round);
    s.update_settings(|x| x.theme = "rune".into());
    assert_eq!(s.theme().icons, IconStyle::Cut);
    // Changing them makes the user's own copy of the theme, like any other look setting.
    s.tweak_theme(Tweak::Icons(IconStyle::Round));
    assert_eq!((s.theme().id.as_str(), s.theme().icons), ("rune-edited", IconStyle::Round));
    assert_eq!(s.themes.iter().find(|t| t.id == "rune").unwrap().icons, IconStyle::Cut, "the preset stays as it was");
}

fn double_press(rt: &mut Runtime<State>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("nothing to press at {key:?}"));
    rt.pointer_move(x, y);
    for _ in 0..2 {
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
    }
    rt.frame(FRAME);
}

fn edited_rune_in_settings() -> Runtime<State> {
    let mut rt = app_with(|s| {
        s.update_settings(|x| x.theme = "rune".into());
        s.tweak_theme(Tweak::Ignition(Ignition::Plain));
    });
    press(&mut rt, keys::NAV_SETTINGS);
    settle(&mut rt, 0.5);
    rt.update(|_, tx| tx.scroll_into_view(keys::setting("theme")));
    settle(&mut rt, 1.0);
    rt
}

#[test]
fn double_clicking_your_own_theme_renames_it_in_place() {
    let mut rt = edited_rune_in_settings();
    // Built-in themes keep their name: a double-click only chooses them.
    double_press(&mut rt, &keys::theme("neon"));
    assert!(!rt.state.renaming_theme && !has(&rt, keys::THEME_RENAME));
    press(&mut rt, &keys::theme("rune-edited"));

    double_press(&mut rt, &keys::theme("rune-edited"));
    settle(&mut rt, 0.1);
    assert!(has(&rt, keys::THEME_RENAME), "the swatch's label became a field");
    assert_eq!(rt.state.theme_name.text, "Rune (edited)");
    for _ in 0.."(edited)".len() {
        key(&mut rt, Key::Backspace);
    }
    type_text(&mut rt, "by night");
    assert_eq!(rt.state.screen, Screen::Settings, "typing in the field never starts a test");
    assert_eq!(rt.state.theme().name, "Rune (edited)", "nothing changes until Enter");
    key(&mut rt, Key::Enter);
    settle(&mut rt, 0.1);
    assert!(!rt.state.renaming_theme && !has(&rt, keys::THEME_RENAME));
    assert_eq!(rt.state.theme().name, "Rune by night");
    assert_eq!(rt.state.settings.theme, "rune-edited", "the id stays, so nothing loses track of it");
    let stored = Theme::custom_from_json(&rt.state.store.custom_themes().unwrap(), &Theme::builtin());
    assert_eq!((stored[0].id.as_str(), stored[0].name.as_str()), ("rune-edited", "Rune by night"));

    // Escape puts the name back and stays on settings.
    double_press(&mut rt, &keys::theme("rune-edited"));
    settle(&mut rt, 0.1);
    type_text(&mut rt, "zzz");
    key(&mut rt, Key::Escape);
    assert_eq!(rt.state.screen, Screen::Settings);
    assert!(!rt.state.renaming_theme);
    assert_eq!(rt.state.theme().name, "Rune by night");

    // A name in use keeps the field open after Enter and says why.
    double_press(&mut rt, &keys::theme("rune-edited"));
    settle(&mut rt, 0.1);
    for _ in 0.."Rune by night".len() {
        key(&mut rt, Key::Backspace);
    }
    type_text(&mut rt, "slate");
    key(&mut rt, Key::Enter);
    assert!(rt.state.renaming_theme, "still open to fix it");
    assert!(rt.state.notice.as_ref().is_some_and(|(message, _)| message.contains("already called")));
    // Clicking away gives up on it.
    press(&mut rt, keys::NAV_SETTINGS);
    settle(&mut rt, 0.1);
    assert!(!rt.state.renaming_theme);
    assert_eq!(rt.state.theme().name, "Rune by night");
}

#[test]
fn the_palette_can_rename_your_own_theme() {
    let mut rt = app_with(|s| {
        s.update_settings(|x| x.theme = "rune".into());
        s.tweak_theme(Tweak::Ignition(Ignition::Plain));
    });
    command_p(&mut rt);
    type_text(&mut rt, "rename");
    key(&mut rt, Key::Enter);
    settle(&mut rt, 0.5);
    assert_eq!(rt.state.screen, Screen::Settings);
    assert!(has(&rt, keys::THEME_RENAME));
    type_text(&mut rt, " 2");
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.theme().name, "Rune (edited) 2");
}

#[test]
fn a_theme_name_must_be_new_and_not_empty() {
    let mut s = State::ephemeral(5);
    assert!(s.rename_theme("Mine").is_err(), "a built-in theme keeps its name");
    s.update_settings(|x| x.theme = "neon".into());
    s.tweak_theme(Tweak::Caret(CaretGlow::Plain));
    assert!(s.rename_theme("  ").is_err());
    assert!(s.rename_theme("slate").unwrap_err().contains("already called"));
    assert!(s.rename_theme("Neon (edited)").is_ok(), "its own name is fine");
    assert!(s.rename_theme("  Night drive ").is_ok());
    assert_eq!(s.theme().name, "Night drive");
}

#[test]
fn copying_a_theme_as_json_brings_it_back_through_import() {
    let clipboard = rune::clipboard::memory();
    let mut rt = app_with(|s| {
        s.update_settings(|x| x.theme = "glass".into());
        s.tweak_theme(Tweak::Surface(Surface::Grain));
        s.tweak_theme(Tweak::Mistakes(ErrorFx::Ember));
        s.rename_theme("Frost").unwrap();
    });
    rt.use_clipboard(&clipboard);
    press(&mut rt, keys::NAV_SETTINGS);
    settle(&mut rt, 0.5);
    rt.update(|_, tx| tx.scroll_into_view(keys::setting("theme")));
    settle(&mut rt, 1.0);
    press(&mut rt, keys::THEME_COPY);
    settle(&mut rt, 0.1);
    let json = clipboard.text().expect("the theme is on the clipboard").to_string();
    assert!(rt.state.notice.as_ref().is_some_and(|(message, _)| message.contains("copied")));

    // Into a fresh app, as on another device.
    let mut other = State::ephemeral(6);
    other.import_theme(&json).unwrap();
    let t = other.theme();
    assert_eq!(t.name, "Frost");
    assert_eq!((t.surface, t.error_fx, t.ignition), (Surface::Grain, ErrorFx::Ember, Ignition::Glow));
    assert_eq!(t.accent.hex(), rt.state.theme().accent.hex());

    // A built-in theme copies too, every setting written out.
    let s = State::ephemeral(7);
    let v: serde_json::Value = serde_json::from_str(&s.theme_json()).unwrap();
    assert_eq!(v["name"], "Navy");
    assert_eq!(v["effects"]["caret"], "plain");
}

fn theme_named(rt: &Runtime<State>, id: &str) -> Theme {
    rt.state.themes.iter().find(|t| t.id == id).unwrap().clone()
}

fn previewing(rt: &Runtime<State>) -> Option<&str> {
    rt.state.preview.as_ref().map(|p| p.id.as_str())
}

fn page_is(rt: &Runtime<State>, id: &str) -> bool {
    close(element(rt, keys::PAGE).fill, theme_named(rt, id).bg)
}

#[test]
fn the_palette_shows_a_highlighted_theme_and_escape_brings_the_chosen_one_back() {
    let mut rt = app();
    let paper = theme_named(&rt, "paper");
    command_p(&mut rt);
    type_text(&mut rt, "theme: pa");
    settle(&mut rt, 0.5);
    assert_eq!(previewing(&rt), Some("paper"));
    assert!(page_is(&rt, "paper"), "the whole app takes the highlighted theme");
    assert_eq!(rt.state.font_family(), paper.font, "with its font");
    assert_eq!(rt.state.settings.theme, "navy", "without choosing it");

    key(&mut rt, Key::Escape);
    settle(&mut rt, 0.5);
    assert_eq!(previewing(&rt), None);
    assert!(page_is(&rt, "navy"));
    assert_eq!(rt.state.settings.theme, "navy");

    // Moving the highlight onto another command lets the theme go; Enter on one chooses it.
    command_p(&mut rt);
    type_text(&mut rt, "theme: ");
    key(&mut rt, Key::Down);
    assert_eq!(previewing(&rt), Some("slate"), "the second theme row, after the chosen navy");
    key(&mut rt, Key::Up);
    assert_eq!(previewing(&rt), None, "navy is the chosen theme: nothing to preview");
    key(&mut rt, Key::Down);
    key(&mut rt, Key::Enter);
    settle(&mut rt, 0.5);
    assert_eq!((rt.state.settings.theme.as_str(), previewing(&rt)), ("slate", None));
    assert!(page_is(&rt, "slate"));
}

#[test]
fn pointing_at_themes_in_the_palette_shows_each_in_turn() {
    let mut rt = app();
    command_p(&mut rt);
    type_text(&mut rt, "theme: ");
    settle(&mut rt, 0.3);
    for id in ["paper", "rune", "slate"] {
        let (x, y) = rt.find(&keys::command(&format!("theme: {id}"))).unwrap();
        rt.pointer_move(x, y);
        rt.frame(FRAME);
        assert_eq!(previewing(&rt), Some(id));
    }
    // Off the rows, the highlighted one (navy, the chosen theme) is what shows.
    let (x, y) = rt.find(keys::PALETTE_INPUT).unwrap();
    rt.pointer_move(x, y);
    rt.frame(FRAME);
    assert_eq!(previewing(&rt), None);
}

#[test]
fn hovering_a_theme_swatch_shows_its_colours_but_keeps_the_font() {
    let mut rt = app();
    press(&mut rt, keys::NAV_SETTINGS);
    settle(&mut rt, 0.5);
    rt.update(|_, tx| tx.scroll_into_view(keys::setting("theme")));
    settle(&mut rt, 1.0);
    let font = rt.state.font_family().to_owned();

    let (x, y) = rt.find(&keys::theme("paper")).unwrap();
    rt.pointer_move(x, y);
    settle(&mut rt, 0.5);
    assert_eq!(previewing(&rt), Some("paper"));
    assert!(page_is(&rt, "paper"));
    assert_eq!(rt.state.font_family(), font, "a new font would move the swatches under the pointer");
    assert_eq!(rt.state.settings.theme, "navy");

    rt.pointer_move(1.0, 1.0);
    settle(&mut rt, 0.5);
    assert_eq!(previewing(&rt), None);
    assert!(page_is(&rt, "navy"));

    press(&mut rt, &keys::theme("paper"));
    settle(&mut rt, 0.5);
    assert_eq!((rt.state.settings.theme.as_str(), previewing(&rt)), ("paper", None));
}
