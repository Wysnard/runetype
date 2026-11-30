//! Shared look and small controls. The typing and results screens draw their own controls
//! from plain elements rather than focusable kit components: nothing there may take keyboard
//! focus, or keys would stop reaching the test. Every setting is still reachable from the
//! keyboard through the command palette.

use std::cell::RefCell;

use rune::{Color, Cursor, El, Spring, TextStyle, el, row, text};
use rune_kit::Kit;
use runetype_core::EffectsLevel;

use crate::state::State;
use crate::theme::Theme;

/// Everything a view needs to draw in the current theme, built once per view run.
pub struct Look {
    pub t: Theme,
    pub k: Kit,
    pub effects: EffectsLevel,
    /// The test text's style: the mono slot (whatever font the user chose) at their size.
    pub test: TextStyle,
}

thread_local! {
    /// The kit derives dozens of colours from the three seeds; a theme's kit is rebuilt only
    /// when the theme changes, not on every keystroke.
    static KIT: RefCell<Option<(Theme, Kit)>> = const { RefCell::new(None) };
}

impl Look {
    pub fn new(s: &State) -> Look {
        let t = s.theme().clone();
        let k = KIT.with_borrow_mut(|cache| match cache {
            Some((theme, kit)) if *theme == t => kit.clone(),
            _ => {
                let kit = t.kit();
                *cache = Some((t.clone(), kit.clone()));
                kit
            }
        });
        let size = s.settings.font_size;
        Look { t, k, effects: s.effects(), test: TextStyle::new(size, 400.0).mono().lh((size * 1.5).round()) }
    }

    /// UI text in the mono slot, so the chrome matches the test text. Tabular by nature.
    pub fn mono(&self, size: f32) -> TextStyle {
        TextStyle::new(size, 400.0).mono()
    }

    pub fn mono_bold(&self, size: f32) -> TextStyle {
        TextStyle::new(size, 600.0).mono()
    }

    /// The spring for things that move: none at `Off`, where changes land at once.
    pub fn spring(&self, spring: Spring) -> Spring {
        if self.effects == EffectsLevel::Off { Spring::new(0.001, 0.0) } else { spring }
    }

    /// A text button: quiet until hovered, accent when selected. Not focusable.
    pub fn chip(&self, key: impl Into<String>, label: &str, selected: bool) -> El {
        self.chip_frame(key, label).child(self.chip_label(label, selected))
    }

    fn chip_frame(&self, key: impl Into<String>, label: &str) -> El {
        row()
            .key(key)
            .role("button")
            .label(label)
            .px(8.0)
            .h(28.0)
            .center_y()
            .radius(6.0)
            .cursor(Cursor::Pointer)
            .hover_fill(self.t.text.alpha(0.06))
            .press_fill(self.t.text.alpha(0.10))
    }

    fn chip_label(&self, label: &str, selected: bool) -> El {
        text(label).font(self.mono(13.0)).color(if selected { self.t.accent } else { self.t.sub })
    }

    /// A chip that is one choice of a group: the selected one sits on a tinted pill, and when
    /// the selection changes the pill flies to the new chip on a spring instead of blinking
    /// from one to the other (`El::matched_in_place`). `group` names the set of choices.
    pub fn choice(&self, group: &str, key: impl Into<String>, label: &str, selected: bool) -> El {
        let mut chip = self.chip_frame(key, label);
        if selected {
            // Pinned, so it takes no room in the row, and first, so the label is drawn over it.
            let mut pill = el()
                .key(format!("{group}-selected"))
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .radius(6.0)
                .fill(self.t.accent.alpha(0.13))
                .inert();
            if self.effects != EffectsLevel::Off {
                pill = pill.matched(format!("{group}-selected")).matched_in_place().matched_motion(Spring::new(0.26, 0.14));
            }
            chip = chip.child(pill);
        }
        chip.child(self.chip_label(label, selected))
    }

    /// A chip that names what is checked (a toggle in a pill): selected reads as "on".
    pub fn toggle_chip(&self, key: impl Into<String>, label: &str, on: bool) -> El {
        self.chip(key, label, on).checked(on)
    }

    /// A thin vertical rule between groups of chips.
    pub fn rule(&self) -> El {
        el().w(2.0).h(14.0).radius(1.0).fill(self.t.text.alpha(0.10)).mx(4.0)
    }

    /// A pill holding a row of chips.
    pub fn pill(&self) -> El {
        let pill = row().center_y().px(6.0).h(40.0).radius(10.0).gap(2.0);
        if self.glass() {
            // Frosted glass over a moving background: blur what is behind, tint it lightly.
            pill.backdrop_blur(18.0).fill(self.t.raised().alpha(0.5)).border(1.0, self.t.text.alpha(0.10))
        } else {
            pill.fill(self.t.raised())
        }
    }

    /// Whether panels are frosted glass: only where there is something behind them to frost
    /// (a theme whose surface is a gradient, at an effects level that draws it).
    pub fn glass(&self) -> bool {
        self.effects >= EffectsLevel::Full && self.t.surface == crate::theme::Surface::Gradient
    }

    /// A keycap for shortcut hints.
    pub fn keycap(&self, label: &str) -> El {
        row()
            .px(6.0)
            .h(20.0)
            .center_y()
            .radius(4.0)
            .fill(self.t.text.alpha(0.08))
            .child(text(label).font(self.mono(11.0)).color(self.t.sub))
    }

    /// "<keys> label" as used in the footer.
    pub fn hint(&self, keys: &[&str], label: &str) -> El {
        let mut r = row().center_y().gap(4.0);
        for (i, key) in keys.iter().enumerate() {
            if i > 0 {
                r = r.child(text("+").font(self.mono(11.0)).color(self.t.sub));
            }
            r = r.child(self.keycap(key));
        }
        r.child(text(label).font(self.mono(11.0)).color(self.t.sub).ml(4.0))
    }

    /// Like [`Look::hint`] for alternatives rather than a chord: the keys sit side by side.
    pub fn keys(&self, keys: &[&str], label: &str) -> El {
        let mut r = row().center_y().gap(4.0);
        for key in keys {
            r = r.child(self.keycap(key));
        }
        r.child(text(label).font(self.mono(11.0)).color(self.t.sub).ml(4.0))
    }

    /// A small heading for a group of stats or settings.
    pub fn caption(&self, label: &str) -> El {
        text(label).font(self.mono(12.0)).color(self.t.sub)
    }

    /// A solid button for a dialog's main action. Not focusable; dialogs bind Enter themselves.
    pub fn button(&self, key: impl Into<String>, label: &str, primary: bool) -> El {
        let (fill, ink) = if primary { (self.t.accent, self.t.bg) } else { (self.t.text.alpha(0.08), self.t.text) };
        row()
            .key(key)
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
            .child(text(label).font(self.mono_bold(13.0)).color(ink))
    }
}

/// The modifier glyph for shortcut hints on this platform.
pub fn mod_key() -> &'static str {
    if cfg!(target_os = "macos") { "cmd" } else { "ctrl" }
}
