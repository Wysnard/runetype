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

use crate::keys;
use crate::state::{Overlay, Screen, State};
use crate::ui::{Look, chord};

/// The menu's buttons: key, icon, name, the screen it opens.
const MENU: [(&str, &crate::icons::Glyph, &str, Screen); 3] = [
    (keys::NAV_TEST, &crate::icons::PRACTICE, "Practice", Screen::Typing),
    (keys::NAV_STATS, &crate::icons::STATS, "Stats", Screen::Stats),
    (keys::NAV_SETTINGS, &crate::icons::SETTINGS, "Settings", Screen::Settings),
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
/// also the way home: pressing it opens a fresh practice test, like the menu's Practice. No
/// press scale: shrinking the name makes its glyphs snap to the pixel grid one by one, so
/// the word shakes as it springs back.
fn logo(look: &Look) -> El {
    look.tab_stop(row())
        .key(keys::LOGO)
        .role("link")
        .label("Typhra, practice")
        .gap(12.0)
        .center_y()
        .radius(8.0)
        .cursor(rune::Cursor::Pointer)
        .on_press(|s: &mut State| s.go(Screen::Typing))
        .child(rune::icon(&crate::ui::KEY, 30.0))
        .child(text("Typhra").font(TextStyle::new(22.0, 700.0).tracking(-0.01 * 22.0)).color(look.t.text))
}

/// The top of the page: the logo on the left, the menu on the right. It stays put while a
/// test runs, so you can always see where you are and leave.
fn header(s: &State, look: &Look) -> El {
    let menu = row().key(keys::HEADER).gap(4.0).center_y().children(MENU.map(|item| nav(s, look, item)));
    let mut bar = row().key(keys::TOP).w_full().h(96.0).px(look.gutter).center_y();
    let mark = logo(look);
    match s.screen {
        Screen::Typing => bar = bar.child(mark.absolute(look.gutter, 33.0)),
        Screen::Results => bar = bar.child(mark),
        // The heading belongs to its screen: it leaves and arrives with the body under it.
        Screen::Stats => bar = bar.child(mark).child(el().w(40.0)).child(title(look, keys::TITLE_STATS, "Stats")),
        Screen::Settings => bar = bar.child(mark).child(el().w(40.0)).child(title(look, keys::TITLE_SETTINGS, "Settings")),
    }
    bar.child(spacer()).child(menu)
}

/// Where the footer's links go.
pub const GITHUB_URL: &str = "https://github.com/Wysnard/runetype";
pub const MAIL_URL: &str = "mailto:vincent.lay77@gmail.com";

/// The footer's links: key, icon, name, where it goes.
const FOOTER_LINKS: [(&str, &crate::icons::Glyph, &str, &str); 2] =
    [(keys::FOOTER_GITHUB, &crate::icons::GITHUB, "GitHub", GITHUB_URL), (keys::FOOTER_MAIL, &crate::icons::MAIL, "Email", MAIL_URL)];

/// One of the footer's links out of the app: a muted icon like the menu's, named in a tooltip.
fn out_link(s: &State, look: &Look, (key, glyph, label, url): (&str, &'static crate::icons::Glyph, &str, &'static str)) -> El {
    // The links are constants the check accepts, so it never refuses them.
    look.icon_button(s, key, glyph, label, look.t.sub, (32.0, 18.0)).role("link").on_press(move |_: &mut State, tx: &mut rune::Tx| {
        let _ = tx.open_url(url);
    })
}

/// The shortcut line along the bottom: the keys for the current screen, then any notice and
/// the links to the source code and to the author on the right.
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
        line = line.child(spacer()).child(text(message.clone()).key(keys::NOTICE).role("status").font(look.ui(14.0)).color(look.t.text));
    } else {
        line = line.child(spacer());
    }
    let links = row().center_y().gap(4.0).pl(32.0).children(FOOTER_LINKS.map(|item| out_link(s, look, item)));
    line = line.child(links);
    col().key(keys::FOOTER).w_full().px(look.gutter).pb(22.0).child(line)
}

/// The name of the icon button under the pointer (or else the one with keyboard focus), in a
/// small label just under it. None while nothing is pointed at, or while a test runs.
fn tooltip(s: &State, cx: &Cx<State>, look: &Look) -> Option<El> {
    let (key, name) = s.pointer.hovered.as_ref().or(s.pointer.focused.as_ref())?;
    if s.chrome_hidden && !s.has_focus {
        return None;
    }
    // The button may have just left the page (a screen change): no label then.
    cx.layout_size(key)?;
    // The footer's icons sit at the foot of the page, so their names go over them.
    let above = FOOTER_LINKS.iter().any(|(k, ..)| k == key);
    let label = row()
        .key(keys::TOOLTIP)
        .role("tooltip")
        .anchored(key.clone(), if above { rune::Side::Top } else { rune::Side::Bottom }, rune::Align::Center, 6.0)
        .h(26.0)
        .px(9.0)
        .center_y()
        .radius(6.0)
        .fill(look.t.text)
        .inert()
        .child(text(name.clone()).key(keys::TOOLTIP_TEXT).font(look.ui_strong(13.0)).color(look.t.bg));
    if !look.moves() {
        return Some(label);
    }
    // It drops in from just by the icon as it fades in, and only fades as it goes.
    let enter = Transition::offset(0.0, if above { 4.0 } else { -4.0 }).combined(Transition::opacity());
    Some(
        label
            .transition(Transition::asymmetric(enter, Transition::opacity()))
            .transition_motion(look.spring(Spring::new(0.2, 0.0)), look.spring(Spring::new(0.08, 0.0))),
    )
}

/// The warning that Caps Lock is on, just over the passage. It floats, so nothing moves when it
/// comes and goes, and it stays while a test runs, when every letter would be a mistake. A
/// replay types by itself, so there it says nothing.
fn caps_warning(s: &State, cx: &Cx<State>, look: &Look) -> Option<El> {
    if !s.caps_warning || s.screen != Screen::Typing || s.overlay != Overlay::None || s.replay.is_some() {
        return None;
    }
    // The passage has no place to hang it from until it has been laid out once.
    cx.layout_size(keys::WORDS)?;
    let label = row()
        .key(keys::CAPS_WARNING)
        .role("status")
        .label("Caps Lock is on")
        .anchored(keys::WORDS, rune::Side::Top, rune::Align::Center, 6.0)
        .h(26.0)
        .px(10.0)
        .center_y()
        .radius(6.0)
        .fill(look.t.accent)
        .child(text("Caps Lock is on").font(look.ui_strong(13.0)).color(look.t.bg));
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

/// The numbers of the chart bar under the pointer, in a label just over it: a strong first
/// line and a quiet second. It moves at once from bar to bar as the pointer runs along a chart.
fn bar_tooltip(s: &State, cx: &Cx<State>, look: &Look) -> Option<El> {
    let tip = s.pointer.bar_tip.as_ref()?;
    cx.layout_size(&tip.anchor)?;
    let label = col()
        .key(keys::BAR_TOOLTIP)
        .role("tooltip")
        .anchored(tip.anchor.clone(), rune::Side::Top, rune::Align::Center, 8.0)
        .px(10.0)
        .py(6.0)
        .gap(1.0)
        .radius(6.0)
        .fill(look.t.text)
        .inert()
        .child(text(tip.title.clone()).key(keys::BAR_TOOLTIP_TITLE).font(look.ui_strong(13.0)).color(look.t.bg))
        .child(text(tip.detail.clone()).key(keys::BAR_TOOLTIP_DETAIL).font(look.ui(12.0)).color(look.t.bg.alpha(0.72)));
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
    let page_size = cx.layout_size(keys::PAGE).unwrap_or([crate::WINDOW.0, crate::WINDOW.1]);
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
        .key(keys::PAGE)
        .w_full()
        .h_full()
        .fill(look.t.bg)
        .child(typing::surface(&look))
        .child(typing::time_line(s, &look))
        .children(typing::counter(s, &look, page_size))
        .child(header(s, &look))
        .child(screen)
        .child(chrome(footer(s, &look)));
    let mut layer = Vec::new();
    match s.overlay {
        Overlay::None => {}
        Overlay::Palette => layer.push(crate::palette::view(s, cx, &look)),
        Overlay::CustomText => layer.push(dialogs::custom_text(s, &look)),
        Overlay::ThemeImport => layer.push(dialogs::theme_import(s, &look)),
        Overlay::CustomAmount(amount) => layer.push(dialogs::custom_amount(s, &look, amount)),
    }
    layer.extend(caps_warning(s, cx, &look));
    layer.extend(tooltip(s, cx, &look));
    layer.extend(bar_tooltip(s, cx, &look));
    el().key(keys::ROOT)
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
