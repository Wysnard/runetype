//! The root view: the page, the header and footer, the current screen, and overlays.

pub mod chart;
pub mod dialogs;
pub mod keyboard;
pub mod results;
pub mod settings;
pub mod stats;
pub mod typing;

use rune::{Cx, El, TextStyle, col, el, row, spacer, text};
use rune::{Spring, Transition};
use typhra_core::{Mode, Phase};

use crate::state::{Overlay, Screen, State};
use crate::ui::{Look, chord};

/// The menu's buttons: key, icon, name, the screen it opens.
const MENU: [(&str, &crate::icons::Glyph, &str, Screen); 3] = [
    ("nav-test", &crate::icons::PRACTICE, "Practice", Screen::Typing),
    ("nav-stats", &crate::icons::STATS, "Stats", Screen::Stats),
    ("nav-settings", &crate::icons::SETTINGS, "Settings", Screen::Settings),
];

/// One of the menu's icons: the screen you are on in the text colour, the others muted.
fn nav(s: &State, look: &Look, (key, glyph, label, to): (&str, &'static crate::icons::Glyph, &str, Screen)) -> El {
    let current = match to {
        Screen::Typing => matches!(s.screen, Screen::Typing | Screen::Results),
        other => s.screen == other,
    };
    let ink = if current { look.t.text } else { look.t.sub };
    look.icon_button(s, key, glyph, label, ink, (36.0, 20.0)).on_press(move |s: &mut State| s.go(to))
}

fn title(look: &Look, key: &'static str, name: &'static str) -> El {
    look.screen(text(name).key(key).font(look.numeral(38.0)).color(look.t.text))
}

/// The logo, top left: the yellow key with its T, and the name beside it (assets/logo). The
/// key keeps its own colours in every theme; the name takes the theme's text colour. It is
/// also the way home: pressing it opens a fresh practice test, like the menu's Practice.
fn logo(look: &Look) -> El {
    look.tab_stop(row())
        .key("logo")
        .role("link")
        .label("Typhra, practice")
        .gap(12.0)
        .center_y()
        .radius(8.0)
        .cursor(rune::Cursor::Pointer)
        .press_scale(if look.moves() { 0.97 } else { 1.0 })
        .on_press(|s: &mut State| s.go(Screen::Typing))
        .child(rune::icon(&crate::ui::KEY, 30.0))
        .child(text("Typhra").font(TextStyle::new(22.0, 700.0).tracking(-0.01 * 22.0)).color(look.t.text))
}

/// The top of the page: the logo on the left, the menu on the right whenever you are not
/// typing. While a test runs the logo steps aside.
fn header(s: &State, look: &Look, hidden: bool) -> El {
    let menu = row().key("header").gap(4.0).center_y().children(MENU.map(|item| nav(s, look, item)));
    let menu = if hidden { menu.opacity(0.0).inert() } else { menu.opacity(1.0) };
    let mut bar = row().key("top").w_full().h(96.0).px(look.gutter).center_y();
    // The logo gives way to the countdown, which sits in the same place.
    let running = s.screen == Screen::Typing && s.session.phase != Phase::Idle;
    let mark = logo(look);
    let mark = if hidden || running { mark.opacity(0.0).inert() } else { mark.opacity(1.0) };
    match s.screen {
        Screen::Typing => bar = bar.child(mark.absolute(look.gutter, 33.0)),
        Screen::Results => bar = bar.child(mark),
        // The heading belongs to its screen: it leaves and arrives with the body under it.
        Screen::Stats => bar = bar.child(mark).child(el().w(40.0)).child(title(look, "title-stats", "Stats")),
        Screen::Settings => bar = bar.child(mark).child(el().w(40.0)).child(title(look, "title-settings", "Settings")),
    }
    bar.child(spacer()).child(menu)
}

/// The shortcut line along the bottom: the keys for the current screen.
fn footer(s: &State, look: &Look) -> El {
    let mut hints = row().center_y().gap(32.0);
    match s.screen {
        Screen::Typing => {
            hints = hints.child(look.hint(&["Tab", "Enter"], "next test"));
            if s.session.mode == Mode::Zen && s.session.phase == Phase::Running {
                hints = hints.child(look.hint(&["Enter"], "finish"));
            }
        }
        Screen::Results => {
            hints = hints.child(look.hint(&["Tab", "Enter"], "next test"));
        }
        Screen::Stats => hints = hints.child(look.hint(&["Esc"], "back to practice")),
        Screen::Settings => hints = hints.child(look.hint(&["Esc"], "back to practice")).child(look.hint(&["/"], "search")),
    }
    hints = hints.child(look.hint(&chord(true, "P"), "commands"));
    if matches!(s.screen, Screen::Typing | Screen::Results) {
        hints = hints.child(look.hint(&chord(false, ","), "settings"));
    }
    let mut line = row().w_full().h(46.0).center_y().border_sides([2.0, 0.0, 0.0, 0.0], look.rule_color()).child(hints);
    if let Some((message, _)) = &s.notice {
        line = line.child(spacer()).child(text(message.clone()).key("notice").role("status").font(look.ui(14.0)).color(look.t.text));
    }
    col().key("footer").w_full().px(look.gutter).pb(22.0).child(line)
}

/// The name of the icon button under the pointer (or else the one with keyboard focus), in a
/// small label just under it. None while nothing is pointed at, or while a test runs.
fn tooltip(s: &State, cx: &Cx<State>, look: &Look) -> Option<El> {
    let (key, name) = s.hovered.as_ref().or(s.focused.as_ref())?;
    if s.chrome_hidden && !s.has_focus {
        return None;
    }
    // The button may have just left the page (a screen change): no label then.
    cx.layout_size(key)?;
    let label = row()
        .key("tooltip")
        .role("tooltip")
        .anchored(key.clone(), rune::Side::Bottom, rune::Align::Center, 6.0)
        .h(26.0)
        .px(9.0)
        .center_y()
        .radius(6.0)
        .fill(look.t.text)
        .inert()
        .child(text(name.clone()).key("tooltip-text").font(look.ui_strong(13.0)).color(look.t.bg));
    if !look.moves() {
        return Some(label);
    }
    // It drops in from just under the icon as it fades in, and only fades as it goes.
    let enter = Transition::offset(0.0, -4.0).combined(Transition::opacity());
    Some(
        label
            .transition(Transition::asymmetric(enter, Transition::opacity()))
            .transition_motion(look.spring(Spring::new(0.2, 0.0)), look.spring(Spring::new(0.08, 0.0))),
    )
}

/// The numbers of the chart bar under the pointer, in a label just over it: a strong first
/// line and a quiet second. It moves at once from bar to bar as the pointer runs along a chart.
fn bar_tooltip(s: &State, cx: &Cx<State>, look: &Look) -> Option<El> {
    let tip = s.bar_tip.as_ref()?;
    cx.layout_size(&tip.anchor)?;
    let label = col()
        .key("bar-tooltip")
        .role("tooltip")
        .anchored(tip.anchor.clone(), rune::Side::Top, rune::Align::Center, 8.0)
        .px(10.0)
        .py(6.0)
        .gap(1.0)
        .radius(6.0)
        .fill(look.t.text)
        .inert()
        .child(text(tip.title.clone()).key("bar-tooltip-title").font(look.ui_strong(13.0)).color(look.t.bg))
        .child(text(tip.detail.clone()).key("bar-tooltip-detail").font(look.ui(12.0)).color(look.t.bg.alpha(0.72)));
    if !look.moves() {
        return Some(label);
    }
    let enter = Transition::offset(0.0, 4.0).combined(Transition::opacity());
    Some(
        label
            .transition(Transition::asymmetric(enter, Transition::opacity()))
            .transition_motion(look.spring(Spring::new(0.18, 0.0)), look.spring(Spring::new(0.08, 0.0))),
    )
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let page_size = cx.layout_size("page").unwrap_or([crate::WINDOW.0, crate::WINDOW.1]);
    let look = Look::new(s, page_size[0]);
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
        .child(typing::surface(&look))
        .child(typing::time_line(s, &look))
        .children(typing::counter(s, &look, page_size))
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
    layer.extend(tooltip(s, cx, &look));
    layer.extend(bar_tooltip(s, cx, &look));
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
