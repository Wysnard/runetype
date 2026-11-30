//! The optional on-screen keyboard. On the typing screen it shows the key just pressed and
//! hints the next one; on the stats screen the same keyboard is a heatmap of the keys that
//! are missed most or typed slowest.

use rune::{Cursor, El, Spring, col, row, text};
use typhra_core::{EffectsLevel, Phase};

use crate::state::State;
use crate::ui::Look;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Follows the test: the pressed key sinks, the next key is hinted.
    Typing,
    /// Colours each key by how much practice it needs; keys can be inspected.
    Heatmap,
}

const KEY: f32 = 38.0;
const GAP: f32 = 5.0;
/// How far each letter row is shifted right, as on a physical keyboard.
const STAGGER: [f32; 3] = [0.0, 0.25, 0.75];

fn keycap(s: &State, look: &Look, mode: Mode, ch: char, width: f32) -> El {
    let t = &look.t;
    let label = if ch == ' ' { "space".to_owned() } else { ch.to_string() };
    let mut cap = row()
        .key(format!("key-{}", if ch == ' ' { "space".to_owned() } else { ch.to_string() }))
        .size(width, KEY)
        .center()
        .radius(7.0)
        // Quick, so a key lights within a frame or two of being pressed even at speed.
        .motion(look.spring(Spring::new(0.07, 0.0)));
    let mut ink = t.sub;
    let mut fill = t.raised();
    match mode {
        Mode::Typing => {
            let pressed = s.tap.is_some_and(|(key, _)| key == ch);
            let next = s.session.phase != Phase::Finished && s.session.expected().is_some_and(|e| e.to_lowercase().next() == Some(ch));
            if pressed {
                fill = t.accent;
                ink = t.bg;
                if look.effects != EffectsLevel::Off {
                    // The key sinks while held and springs back.
                    cap = cap.offset(0.0, 2.0);
                }
            } else if next {
                // A faint ring on the key to press next: the "learning" hint.
                cap = cap.border(1.5, t.accent.alpha(0.55));
                ink = t.text;
            }
        }
        Mode::Heatmap => {
            let stat = s.heatmap.get(ch);
            let weakness = s.heatmap.weakness(ch) as f32;
            if s.heatmap.weakest(5).iter().any(|(key, _)| *key == ch) {
                // The keys that need practice are in the accent colour: it is used for meaning.
                fill = t.accent;
                ink = t.bg;
            } else if stat.presses() > 0 {
                // The rest stay quiet, a little brighter the weaker they are.
                fill = t.raised().mix(t.sub, 0.6 * weakness);
                ink = t.text;
            }
            if s.inspect_key == Some(ch) {
                cap = cap.border(1.5, t.accent);
            }
            cap = cap
                .cursor(Cursor::Pointer)
                .on_hover(move |s: &mut State| s.inspect_key = Some(ch))
                .on_press(move |s: &mut State| s.inspect_key = if s.inspect_key == Some(ch) { None } else { Some(ch) });
            cap = cap.role("button").label(format!("{label}: {} presses, {:.0}% missed", stat.presses(), stat.error_rate() * 100.0));
        }
    }
    if look.effects >= EffectsLevel::Full {
        if ink == t.sub {
            // The moulded surface is lighter than the flat one: the legend needs more ink.
            ink = t.text.alpha(0.8);
        }
        // Moulded plastic keycaps: glossy at rest, matte while held down.
        let pressed = mode == Mode::Typing && s.tap.is_some_and(|(key, _)| key == ch);
        let name = if ch == ' ' { "space".to_owned() } else { ch.to_string() };
        cap = cap.child(
            crate::gfx::plastic(fill, if pressed { 0.75 } else { 0.32 })
                .key(format!("plastic-{name}"))
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .radius(7.0),
        );
    } else {
        cap = cap.fill(fill);
    }
    cap.child(text(if ch == ' ' { String::new() } else { label }).font(look.mono(13.0)).color(ink))
}

pub fn view(s: &State, look: &Look, mode: Mode) -> El {
    let rows = s.settings.keyboard_layout.rows();
    let mut board = col().key("keyboard").gap(GAP).items_start();
    if mode == Mode::Typing {
        // Purely a visual aid: screen readers hear the test itself, not forty keycaps.
        board = board.role("img").label("On-screen keyboard").inert();
    }
    for (letters, stagger) in rows.iter().zip(STAGGER) {
        let mut line = row().gap(GAP).pl(stagger * (KEY + GAP));
        for ch in letters.chars() {
            line = line.child(keycap(s, look, mode, ch, KEY));
        }
        board = board.child(line);
    }
    let space_width = 6.0 * KEY + 5.0 * GAP;
    board.child(row().pl(2.25 * (KEY + GAP)).child(keycap(s, look, mode, ' ', space_width)))
}

/// The line under the heatmap describing the inspected key.
pub fn inspection(s: &State, look: &Look) -> El {
    let t = &look.t;
    let message = match s.inspect_key {
        None => "Hover a key to see how you do on it.".to_owned(),
        Some(ch) => {
            let stat = s.heatmap.get(ch);
            let name = if ch == ' ' { "space".to_owned() } else { format!("\"{ch}\"") };
            if stat.presses() == 0 {
                format!("{name}: not typed yet")
            } else {
                let speed = stat.avg_ms().map_or(String::new(), |ms| format!(", {ms:.0} ms on average"));
                format!("{name}: {} presses, {:.1}% missed{speed}", stat.presses(), stat.error_rate() * 100.0)
            }
        }
    };
    text(message).key("key-inspection").font(look.ui(14.0)).color(t.sub)
}
