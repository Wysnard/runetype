//! The root view: the page, the header and footer, the current screen, and overlays.

pub mod chart;
pub mod dialogs;
pub mod keyboard;
pub mod results;
pub mod settings;
pub mod stats;
pub mod typing;

use rune::{Cursor, Cx, El, col, el, row, spacer, text};
use typhra_core::{Mode, Phase};

use crate::state::{Overlay, Screen, State};
use crate::ui::{Look, MARGIN, chord};

fn nav(look: &Look, key: &'static str, label: &'static str, current: bool, to: Screen) -> El {
    let font = if current { look.ui_strong(15.0) } else { look.ui(15.0) };
    look.tab_stop(row())
        .key(key)
        .role("button")
        .label(label)
        .h(32.0)
        .px(4.0)
        .center_y()
        .radius(6.0)
        .cursor(Cursor::Pointer)
        .hover_fill(look.t.text.alpha(0.06))
        .on_press(move |s: &mut State| s.go(to))
        .child(text(label).font(font).color(if current { look.t.text } else { look.t.sub }))
}

/// The top of the page: the countdown on the left while a test runs, the menu on the right
/// whenever you are not typing. There is no wordmark.
fn header(s: &State, look: &Look, hidden: bool) -> El {
    let menu = row()
        .key("header")
        .gap(18.0)
        .center_y()
        .child(nav(look, "nav-test", "Practice", matches!(s.screen, Screen::Typing | Screen::Results), Screen::Typing))
        .child(nav(look, "nav-stats", "Stats", s.screen == Screen::Stats, Screen::Stats))
        .child(nav(look, "nav-settings", "Settings", s.screen == Screen::Settings, Screen::Settings));
    let menu = if hidden { menu.opacity(0.0).inert() } else { menu.opacity(1.0) };
    let mut bar = row().key("top").w_full().h(96.0).px(MARGIN).center_y();
    match s.screen {
        Screen::Typing => bar = bar.child(typing::clock(s, look)),
        Screen::Results => {}
        Screen::Stats => bar = bar.child(text("Stats").key("title").font(look.numeral(38.0)).color(look.t.text)),
        Screen::Settings => bar = bar.child(text("Settings").key("title").font(look.numeral(38.0)).color(look.t.text)),
    }
    bar.child(spacer()).child(menu)
}

/// The shortcut line along the bottom: the keys for the current screen.
fn footer(s: &State, look: &Look) -> El {
    let mut hints = row().center_y().gap(32.0);
    match s.screen {
        Screen::Typing => {
            hints = hints.child(look.hint(&["Tab", "Enter"], "restart"));
            if s.session.mode == Mode::Zen && s.session.phase == Phase::Running {
                hints = hints.child(look.hint(&["Enter"], "finish"));
            }
            hints = hints.child(look.hint(&["Esc"], "new passage"));
        }
        Screen::Results => {
            hints = hints.child(look.hint(&["Tab", "Enter"], "go again")).child(look.hint(&["Esc"], "new passage"));
        }
        Screen::Stats | Screen::Settings => hints = hints.child(look.hint(&["Esc"], "back to practice")),
    }
    hints = hints.child(look.hint(&chord(true, "P"), "commands"));
    if matches!(s.screen, Screen::Typing | Screen::Results) {
        hints = hints.child(look.hint(&chord(false, ","), "settings"));
    }
    let mut line = row().w_full().h(46.0).center_y().border_sides([2.0, 0.0, 0.0, 0.0], look.rule_color()).child(hints);
    if let Some((message, _)) = &s.notice {
        line = line.child(spacer()).child(text(message.clone()).key("notice").role("status").font(look.ui(14.0)).color(look.t.text));
    }
    col().key("footer").w_full().px(MARGIN).pb(22.0).child(line)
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
        .child(typing::time_line(s, &look))
        .child(header(s, &look, hidden))
        .child(screen)
        .child(chrome(footer(s, &look)));
    let mut layer = Vec::new();
    match s.overlay {
        Overlay::None => {}
        Overlay::Palette => layer.push(crate::palette::view(s, cx, &look)),
        Overlay::CustomText => layer.push(dialogs::custom_text(s, &look)),
        Overlay::ThemeImport => layer.push(dialogs::theme_import(s, &look)),
    }
    el().key("root")
        .w_full()
        .h_full()
        .on_focus_within_change(|s: &mut State, within, _tx: &mut rune::Tx| s.has_focus = within)
        // On the typing screen a typed character always goes to the test, even with a control
        // focused: without this, a space would press the focused button instead.
        .on_key_preview(|s: &mut State, ev: &rune::KeyEvent, tx: &mut rune::Tx| {
            let typed = matches!(ev.key, rune::Key::Text(_)) && !ev.is_command_chord();
            typed && s.screen == Screen::Typing && s.overlay == Overlay::None && crate::input::on_key(s, ev, tx)
        })
        .child(rune_kit::root(page, layer))
}
