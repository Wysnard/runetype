//! The root view: the page, the header and footer, the current screen, and overlays.

pub mod chart;
pub mod dialogs;
pub mod keyboard;
pub mod results;
pub mod settings;
pub mod stats;
pub mod typing;

use rune::{Cursor, Cx, El, col, el, row, spacer, text};

use crate::state::{Overlay, Screen, State};
use crate::ui::{Look, mod_key};

fn nav(look: &Look, key: &'static str, label: &'static str, current: bool, to: Screen) -> El {
    look.chip(key, label, current).on_press(move |s: &mut State| s.go(to))
}

fn header(s: &State, look: &Look) -> El {
    let wordmark = row()
        .key("wordmark")
        .role("button")
        .label("runetype: new test")
        .cursor(Cursor::Pointer)
        .on_press(|s: &mut State| s.go(Screen::Typing))
        .child(text("rune").font(look.mono_bold(20.0)).color(look.t.accent))
        .child(text("type").font(look.mono_bold(20.0)).color(look.t.text));
    row()
        .key("header")
        .w_full()
        .h(64.0)
        .px(32.0)
        .center_y()
        .gap(4.0)
        .child(wordmark)
        .child(spacer())
        .child(nav(look, "nav-test", "test", matches!(s.screen, Screen::Typing | Screen::Results), Screen::Typing))
        .child(nav(look, "nav-stats", "stats", s.screen == Screen::Stats, Screen::Stats))
        .child(nav(look, "nav-settings", "settings", s.screen == Screen::Settings, Screen::Settings))
}

fn footer(s: &State, look: &Look) -> El {
    let mut hints = row().center_y().gap(20.0);
    match s.screen {
        Screen::Typing | Screen::Results => {
            hints = hints
                .child(look.hint(&["tab"], "restart"))
                .child(look.hint(&["tab", "enter"], "new test"))
                .child(look.hint(&["esc"], "new test"));
        }
        Screen::Stats | Screen::Settings => hints = hints.child(look.hint(&["esc"], "back to the test")),
    }
    hints = hints.child(look.hint(&[mod_key(), "shift", "p"], "commands"));
    let mut bar = col().key("footer").w_full().h(72.0).center().gap(8.0);
    if let Some((message, _)) = &s.notice {
        bar = bar.child(
            row()
                .key("notice")
                .role("status")
                .px(12.0)
                .h(28.0)
                .center_y()
                .radius(8.0)
                .fill(look.t.raised())
                .child(text(message.clone()).font(look.mono(12.0)).color(look.t.text)),
        );
    }
    bar.child(hints)
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let look = Look::new(s);
    let hidden = s.chrome_hidden;
    let chrome = |e: El| if hidden { e.opacity(0.0).inert() } else { e.opacity(1.0) };
    let screen = match s.screen {
        Screen::Typing => typing::view(s, cx, &look),
        Screen::Results => results::view(s, cx, &look),
        Screen::Stats => stats::view(s, cx, &look),
        Screen::Settings => settings::view(s, cx, &look),
    };
    let page = col()
        .key("page")
        .w_full()
        .h_full()
        .fill(look.t.bg)
        .child(typing::surface(s, &look))
        .child(chrome(header(s, &look)))
        .child(screen)
        .child(chrome(footer(s, &look)));
    let mut layer = Vec::new();
    match s.overlay {
        Overlay::None => {}
        Overlay::Palette => layer.push(crate::palette::view(s, cx, &look)),
        Overlay::CustomText => layer.push(dialogs::custom_text(s, &look)),
        Overlay::ThemeImport => layer.push(dialogs::theme_import(s, &look)),
    }
    el().key("root").w_full().h_full().child(rune_kit::root(page, layer))
}
