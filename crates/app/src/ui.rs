//! Shared look and small controls. Controls are plain elements that take focus from the
//! keyboard only (Tab moves through them, Enter presses one): a click never leaves focus on
//! a control, and typing drops it, so keys always reach the test. Every setting is also
//! reachable through the command palette.

use std::cell::RefCell;

use rune::{Color, Cursor, El, Icon, Spring, TextStyle, Transition, el, row, text};
use rune_kit::Kit;
use typhra_core::{IconStyle, Motion};

use crate::keys;
use crate::state::State;
use crate::theme::Theme;

/// The page's side margin: everything hangs off this left edge (IDENTITY.md §3).
pub const MARGIN: f32 = 56.0;

/// The widest the page's column grows, however wide the window. Every screen sits in this
/// one centred column: the passage, the results, the header and the shortcut line share
/// their left and right edges.
pub const MEASURE: f32 = 1040.0;

/// How an icon button answers the pointer or the focus: its plate fades in and its icon takes
/// the text colour on `PLATE_MOTION`, and the icon plays its own move once (`Glyph::moving`).
/// Nothing overshoots, so nothing is left wobbling. A press sinks the whole button to
/// `ICON_PRESSED`.
/// Room on each side of a chip's label.
pub const CHIP_PAD: f32 = 10.0;
/// What a rule between groups of chips takes along a row, its margins included.
pub const RULE_WIDTH: f32 = 10.0;
/// The space between the chips in a pill.
pub const PILL_GAP: f32 = 3.0;
const PLATE_MOTION: Spring = Spring::new(0.18, 0.0);
const ICON_PRESSED: f32 = 0.9;

/// How far a screen travels as it comes in, in points: enough to say where it came from,
/// short enough that the page never looks like it is sliding.
const SCREEN_TRAVEL: f32 = 18.0;
/// A new screen waits this long, so the one it replaces is mostly gone before it shows and
/// the two are never read on top of each other.
const SCREEN_ENTER_DELAY: f32 = 0.06;
/// The new screen settles on the first spring; the old one fades on the second, much shorter.
const SCREEN_ENTER: Spring = Spring::new(0.34, 0.0);
const SCREEN_EXIT: Spring = Spring::new(0.11, 0.0);

/// The logo's key (assets/logo/logo.svg, without the name): its base in the darker yellow, its
/// top face in the accent yellow, a navy T as the legend. It names its own colours, so it
/// looks the same in every theme.
pub static KEY: Icon = Icon::svg(
    "key",
    r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="8 8 48 49"><rect x="8" y="12" width="48" height="45" rx="10" fill="#B8983A"/><rect x="14" y="8" width="36" height="36" rx="8" fill="#FFD23F"/><rect x="22" y="17" width="20" height="5" fill="#0F1B3D"/><rect x="29.5" y="25.5" width="5" height="12" fill="#0F1B3D"/></svg>"##,
);

/// Everything a view needs to draw in the current theme, built once per view run.
pub struct Look {
    pub t: Theme,
    pub k: Kit,
    pub motion: Motion,
    /// Whether the theme's GPU effects are drawn (`State::gpu_effects`).
    pub gpu: bool,
    /// Which of the two icon sets to draw (`icons`).
    pub icons: IconStyle,
    /// The room on each side of the page's column: the margin, or more in a wide window.
    pub gutter: f32,
    /// The side the current screen came in from, as a unit step (`Screen::enters_from`).
    enters_from: (f32, f32),
    /// The test text's style: the mono slot (whatever font the user chose) at their size.
    pub test: TextStyle,
}

thread_local! {
    /// The kit derives dozens of colours from the three seeds; a theme's kit is rebuilt only
    /// when the theme changes, not on every keystroke.
    static KIT: RefCell<Option<(Theme, Kit)>> = const { RefCell::new(None) };
}

impl Look {
    /// `page_width` is the width of the window's content, in points.
    pub fn new(s: &State, page_width: f32) -> Look {
        let t = s.shown_theme().clone();
        let k = KIT.with_borrow_mut(|cache| match cache {
            Some((theme, kit)) if *theme == t => kit.clone(),
            _ => {
                let kit = t.kit();
                *cache = Some((t.clone(), kit.clone()));
                kit
            }
        });
        let size = s.settings.font_size;
        Look {
            t,
            k,
            motion: s.settings.motion,
            gpu: s.gpu_effects(),
            icons: s.shown_theme().icons,
            gutter: MARGIN.max((page_width - MEASURE) / 2.0),
            enters_from: s.screen.enters_from(s.came_from),
            test: TextStyle::new(size, 400.0).mono().lh((size * 1.8).round()),
        }
    }

    /// Marks `e` as what a screen is made of (its body, its heading): when the screen
    /// changes, the old one fades out quickly where it stands and the new one fades in while
    /// it travels a short way from the side it came from. With motion off the swap is a cut.
    /// It also plays when the change came from the command palette, whose commits are instant.
    pub fn screen(&self, e: El) -> El {
        if !self.moves() {
            return e.transition(Transition::none());
        }
        let (x, y) = self.enters_from;
        let enter = Transition::offset(x * SCREEN_TRAVEL, y * SCREEN_TRAVEL).combined(Transition::opacity());
        e.transition(Transition::asymmetric(enter, Transition::opacity()))
            .transition_motion(self.spring(SCREEN_ENTER), self.spring(SCREEN_EXIT))
            .enter_delay(SCREEN_ENTER_DELAY)
            .enter_in_instant()
    }

    /// `glyph` in the icon set the user chose, `size` points square, in the colour set on it.
    pub fn icon(&self, glyph: &'static crate::icons::Glyph, size: f32) -> El {
        rune::icon(glyph.of(self.icons), size)
    }

    /// A button that is only an icon: `(box, icon)` gives the button's square and the icon's, in
    /// points.
    /// It is drawn in `ink`. While it is hovered or focused a faint plate shows behind it, the
    /// icon is in the text colour, and a label under it names it (`view::tooltip`); screen
    /// readers read `label`. Each time it becomes hovered or focused the icon plays its move
    /// once (`Glyph::moving`), to the end even if the pointer leaves first. With motion off
    /// nothing moves.
    pub fn icon_button(
        &self,
        s: &State,
        key: &str,
        glyph: &'static crate::icons::Glyph,
        label: &str,
        ink: Color,
        (box_size, icon_size): (f32, f32),
    ) -> El {
        let is = |slot: &Option<(String, String)>| slot.as_ref().is_some_and(|(k, _)| k == key);
        let pointed = is(&s.pointer.hovered) || is(&s.pointer.focused);
        let on_hover = (key.to_owned(), label.to_owned());
        let on_focus = on_hover.clone();
        // The drawing that moves plays from the moment an element first shows it, so each play
        // is a new element. It stays up until the move has had time to end, even if the pointer
        // has left, and then the icon at rest takes its place, which looks the same.
        let (plays, started) = s.pointer.icon_plays.get(key).copied().unwrap_or_default();
        let playing = self.moves() && plays > 0 && (pointed || s.clock - started < crate::icons::MOVE_SECONDS);
        let icon = if playing {
            rune::icon(glyph.moving(self.icons), icon_size).key(keys::icon_playing(key, plays))
        } else {
            self.icon(glyph, icon_size).key(keys::icon(key))
        };
        let icon = icon.transition(Transition::none()).color(if pointed { self.t.text } else { ink }).motion(self.spring(PLATE_MOTION));
        self.tab_stop(row())
            .key(key.to_owned())
            .role("button")
            .label(label)
            .size(box_size, box_size)
            .center()
            .radius(8.0)
            .cursor(Cursor::Pointer)
            .fill(if pointed { self.t.text.alpha(0.08) } else { Color::TRANSPARENT })
            .motion(self.spring(PLATE_MOTION))
            .press_fill(self.t.text.alpha(0.14))
            .press_scale(if self.moves() { ICON_PRESSED } else { 1.0 })
            .on_hover_change(move |s: &mut State, inside, _tx: &mut rune::Tx| s.point_at(|p| &mut p.hovered, &on_hover, inside))
            .on_focus_change(move |s: &mut State, focused, _tx: &mut rune::Tx| s.point_at(|p| &mut p.focused, &on_focus, focused))
            .child(icon)
    }

    /// Interface text. It is in the font the user chose, like the passage: both font slots
    /// hold the same family (`fonts`).
    pub fn ui(&self, size: f32) -> TextStyle {
        TextStyle::new(size, 400.0)
    }

    pub fn ui_strong(&self, size: f32) -> TextStyle {
        TextStyle::new(size, 600.0)
    }

    /// A big numeral: heavy, tight, and tabular so it doesn't jitter as it counts.
    pub fn numeral(&self, size: f32) -> TextStyle {
        TextStyle::new(size, 800.0).tracking(-0.03 * size).features("'tnum' 1").lh((size * 1.05).round())
    }

    /// The colour of a thin ruled line.
    pub fn rule_color(&self) -> Color {
        self.t.bg.mix(self.t.sub, 0.38)
    }

    /// Makes a control a Tab stop: focus comes from the keyboard only, and shows as an
    /// outline in the text colour.
    pub fn tab_stop(&self, e: El) -> El {
        e.focusable(true).keyboard_focus_only().press_on_return().focus_ring(2.0, 2.0, self.t.text)
    }

    /// Small text in the mono slot. The slot holds the same family as the interface's, so
    /// this differs from [`Look::ui`] in name only.
    pub fn mono(&self, size: f32) -> TextStyle {
        TextStyle::new(size, 400.0).mono()
    }

    pub fn mono_bold(&self, size: f32) -> TextStyle {
        TextStyle::new(size, 600.0).mono()
    }

    /// Whether anything moves.
    pub fn moves(&self) -> bool {
        self.motion != Motion::Off
    }

    /// The spring for things that move, in the chosen motion style. Every spring in the app
    /// is written for `smooth`; `snappy` shortens it and takes out any overshoot, `bouncy`
    /// lengthens it a little and adds some, and `off` lands every change at once.
    pub fn spring(&self, spring: Spring) -> Spring {
        if spring == Spring::NONE {
            return spring;
        }
        match self.motion {
            Motion::Off => Spring::new(0.001, 0.0),
            Motion::Snappy => Spring::new(spring.duration * 0.6, spring.bounce.min(0.0)),
            Motion::Smooth => spring,
            Motion::Bouncy => Spring::new(spring.duration * 1.2, (spring.bounce.max(0.0) + 0.3).min(0.6)),
        }
    }

    /// A section heading on a ruled page: a strong rule, the name under it, and a quiet note
    /// at the right.
    pub fn section(&self, title: &str, note: &str) -> El {
        row()
            .w_full()
            .mt(26.0)
            .pt(8.0)
            .border_sides([2.0, 0.0, 0.0, 0.0], self.t.text)
            .child(text(title).font(self.ui_strong(14.0)).color(self.t.text))
            .child(rune::spacer())
            .child(text(note).font(self.ui(14.0)).color(self.t.sub))
    }

    /// A big numeral in a ruled row: a caption, the number, and a line under it if there is
    /// more to say, with a rule down the left.
    pub fn figure(&self, key: &str, width: f32, caption: &str, value: String, size: f32, foot: Option<String>) -> El {
        let mut figure = rune::col()
            .key(key.to_owned())
            .w(width)
            .gap(1.0)
            .pl(14.0)
            .border_sides([0.0, 0.0, 0.0, 2.0], self.t.text)
            .child(text(caption).font(self.ui(14.0)).color(self.t.sub))
            .child(text(value).font(self.numeral(size)).color(self.t.text));
        if let Some(foot) = foot {
            figure = figure.child(text(foot).font(self.ui(13.0)).color(self.t.sub));
        }
        figure
    }

    /// An action as underlined text, with an accent line that slides in on hover or focus:
    /// "Practise these keys" on the Stats screen.
    pub fn link(&self, state: &State, key: &'static str, label: &str) -> El {
        self.tab_stop(row())
            .key(key)
            .role("button")
            .label(label)
            .pb(5.0)
            .cursor(Cursor::Pointer)
            .on_hover_change(move |s: &mut State, inside, _| {
                if inside {
                    s.pointer.hovered_link = Some(key)
                } else if s.pointer.hovered_link == Some(key) {
                    s.pointer.hovered_link = None
                }
            })
            .on_focus_change(move |s: &mut State, focused, _| {
                if focused {
                    s.pointer.focused_link = Some(key)
                } else if s.pointer.focused_link == Some(key) {
                    s.pointer.focused_link = None
                }
            })
            .child(
                el().pin(Some(0.0), None, Some(0.0), Some(0.0)).h(2.0).fill(self.t.text).inert().child(
                    el().key(keys::ACCENT_LINE)
                        .h(2.0)
                        .w_frac(if state.pointer.hovered_link == Some(key) || state.pointer.focused_link == Some(key) { 1.0 } else { 0.0 })
                        .fill(self.t.accent)
                        .motion(if state.pointer.focused_link == Some(key) || !self.moves() {
                            Spring::NONE
                        } else {
                            self.spring(Spring::new(0.12, 0.0))
                        }),
                ),
            )
            .child(text(label).font(self.ui(16.0)).color(self.t.text))
    }

    /// A text button: quiet until hovered, accent when selected.
    pub fn chip(&self, key: impl Into<String>, label: &str, selected: bool) -> El {
        self.chip_frame(key, label).child(self.chip_label(label, selected))
    }

    fn chip_frame(&self, key: impl Into<String>, label: &str) -> El {
        self.tab_stop(row())
            .key(key.into())
            .role("button")
            .label(label)
            .px(CHIP_PAD)
            .h(30.0)
            .center_y()
            .radius(7.0)
            .cursor(Cursor::Pointer)
            .hover_fill(self.t.text.alpha(0.06))
            .press_fill(self.t.text.alpha(0.10))
    }

    fn chip_label(&self, label: &str, selected: bool) -> El {
        text(label).font(self.ui(14.0)).color(if selected { self.t.accent } else { self.t.sub })
    }

    /// A chip that is one choice of a group: the selected one sits on a tinted pill, and when
    /// the selection changes the pill flies to the new chip on a spring instead of blinking
    /// from one to the other (`El::matched_in_place`). `group` names the set of choices.
    pub fn choice(&self, group: &str, key: impl Into<String>, label: &str, selected: bool) -> El {
        let mut chip = self.chip_frame(key, label);
        if selected {
            // Pinned, so it takes no room in the row, and first, so the label is drawn over it.
            let mut pill = el()
                .key(keys::selected(group))
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .radius(7.0)
                .fill(self.selected_fill())
                .inert();
            if self.moves() {
                pill = pill.matched(keys::selected(group)).matched_in_place().matched_motion(self.spring(Spring::new(0.26, 0.14)));
            }
            chip = chip.child(pill);
        }
        chip.child(self.chip_label(label, selected))
    }

    /// A chip that names what is checked (a toggle in a pill): selected reads as "on".
    pub fn toggle_chip(&self, key: impl Into<String>, label: &str, on: bool) -> El {
        let chip = self.chip(key, label, on).checked(on);
        if on { chip.fill(self.selected_fill()) } else { chip }
    }

    /// What sits behind the current choice in a band: the page colour, so the choice reads
    /// as cut out of the band and no new colour appears (a tint of the accent over the band
    /// turns grey on a blue theme). On frosted glass there is no flat band to cut into.
    fn selected_fill(&self) -> Color {
        if self.glass() { self.t.accent.alpha(0.18) } else { self.t.bg }
    }

    /// A thin vertical rule between groups of chips.
    pub fn rule(&self) -> El {
        el().w(2.0).h(14.0).radius(1.0).fill(self.t.text.alpha(0.10)).mx((RULE_WIDTH - 2.0) / 2.0)
    }

    /// A pill holding a row of chips.
    pub fn pill(&self) -> El {
        let pill = row().center_y().px(7.0).h(44.0).radius(11.0).gap(PILL_GAP);
        if self.glass() {
            // Frosted glass over a moving background: blur what is behind, tint it lightly.
            pill.backdrop_blur(18.0).fill(self.t.raised().alpha(0.5)).border(1.0, self.t.text.alpha(0.10))
        } else {
            pill.fill(self.t.raised())
        }
    }

    /// Whether panels are frosted glass: only where there is something behind them to frost
    /// (a theme whose background is a gradient, while GPU effects are drawn).
    pub fn glass(&self) -> bool {
        self.gpu && self.t.surface == crate::theme::Surface::Gradient
    }

    /// "<keys> label" as used in the shortcut line: each key on its own small keycap, so the
    /// line reads at a glance as keys to press rather than words, and what they do muted.
    pub fn hint(&self, keys: &[&str], label: &str) -> El {
        row()
            .center_y()
            .gap(8.0)
            .child(row().center_y().gap(4.0).children(keys.iter().map(|key| self.kbd(key))))
            .child(text(label).font(self.ui(14.0)).color(self.t.sub))
    }

    /// One key drawn as a keycap: a pad tinted with the accent, as the current choice in a
    /// band is, so shortcuts read as keys without adding a colour. Square for a single glyph,
    /// wider for a word such as "Enter".
    pub fn kbd(&self, key: &str) -> El {
        let wide = key.chars().count() > 1;
        row()
            .min_w(22.0)
            .h(22.0)
            .px(if wide { 7.0 } else { 0.0 })
            .center()
            .radius(6.0)
            .fill(self.t.accent.alpha(0.14))
            .child(text(key).font(self.ui_strong(11.5)).color(self.t.accent))
    }

    /// Like [`Look::hint`] for alternatives rather than a chord.
    pub fn keys(&self, keys: &[&str], label: &str) -> El {
        self.hint(keys, label)
    }

    /// A small heading for a group of stats or settings.
    pub fn caption(&self, label: &str) -> El {
        text(label).font(self.mono(12.0)).color(self.t.sub)
    }

    /// A solid button for a dialog's main action. Not focusable; dialogs bind Enter themselves.
    pub fn button(&self, key: impl Into<String>, label: &str, primary: bool) -> El {
        let (fill, ink) = if primary { (self.t.accent, self.t.bg) } else { (self.t.text.alpha(0.08), self.t.text) };
        row()
            .key(key.into())
            .role("button")
            .label(label)
            .px(14.0)
            .h(32.0)
            .center()
            .radius(8.0)
            .fill(fill)
            .cursor(Cursor::Pointer)
            .hover(Color::WHITE.alpha(0.08))
            .press(Color::BLACK.alpha(0.10))
            .child(text(label).font(self.ui_strong(14.0)).color(ink))
    }
}

/// The keys of the "command" chord for shortcut hints on this platform, then `key`.
pub fn chord(shift: bool, key: &'static str) -> Vec<&'static str> {
    let mac = cfg!(target_os = "macos");
    let mut keys = vec![if mac { "⌘" } else { "Ctrl" }];
    if shift {
        keys.push(if mac { "⇧" } else { "Shift" });
    }
    keys.push(key);
    keys
}
