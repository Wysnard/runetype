//! The app's icons. Each is drawn twice on a 24-unit square, in the colour of the element it
//! sits in: once cut (square-ended lines, sharp corners, no curves) and once round. Settings
//! chooses which set shows (`IconStyle`). The drawings and what each one means are in
//! `design/app-icons.html`.

use rune::Icon;
use typhra_core::IconStyle;

/// One icon in both styles.
pub struct Glyph {
    cut: Icon,
    round: Icon,
}

impl Glyph {
    pub fn of(&'static self, style: IconStyle) -> &'static Icon {
        match style {
            IconStyle::Cut => &self.cut,
            IconStyle::Round => &self.round,
        }
    }
}

/// A glyph from its two drawings: the elements of each, which take that style's line. A solid
/// part inside a drawing is wrapped in `<g fill="currentColor" stroke="none">`.
macro_rules! glyph {
    ($(#[$doc:meta])* $name:ident, $id:literal, cut: $cut:literal, round: $round:literal $(,)?) => {
        $(#[$doc])*
        pub static $name: Glyph = Glyph {
            cut: Icon {
                name: concat!($id, "-cut"),
                view: 24.0,
                body: concat!(r#"<g fill="none" stroke="currentColor" stroke-width="2">"#, $cut, "</g>"),
            },
            round: Icon {
                name: concat!($id, "-round"),
                view: 24.0,
                body: concat!(
                    r#"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round">"#,
                    $round,
                    "</g>"
                ),
            },
        };
    };
}

glyph!(
    /// Next test, with new words: the Tab key's symbol, an arrow running up to the caret.
    NEXT, "next",
    cut: r#"<path d="M3 12H16M10.5 6.5L16 12L10.5 17.5M20 4V20"/>"#,
    round: r#"<path d="M3.5 12H16M11 7L16 12L11 17M20 5V19"/>"#,
);
glyph!(
    /// Restart: a loop that comes back to where it began.
    RESTART, "restart",
    cut: r#"<path d="M5 11V19H19V6H10"/><g fill="currentColor" stroke="none"><polygon points="10.5,1.5 10.5,10.5 4.5,6"/></g>"#,
    round: r#"<path d="M4 4V8.5H8.5M4.81 8.5A8 8 0 1 1 4.27 14.07"/>"#,
);
glyph!(
    /// Repeat the test you just took: two arrows chasing each other round, the same ground again.
    REPEAT, "repeat",
    cut: r#"<path d="M4 12V7H18M14.5 3.5L18 7L14.5 10.5M20 12V17H6M9.5 13.5L6 17L9.5 20.5"/>"#,
    round: r#"<path d="M4 12V9a2 2 0 0 1 2-2H18M15 4l3 3-3 3M20 12v3a2 2 0 0 1-2 2H6M9 14l-3 3 3 3"/>"#,
);
glyph!(
    /// Practise the slow words: a target.
    SLOW_WORDS, "slow-words",
    cut: r#"<rect x="4" y="4" width="16" height="16"/><rect x="10" y="10" width="4" height="4"/>"#,
    round: r#"<circle cx="12" cy="12" r="9"/><circle cx="12" cy="12" r="4.5"/><g fill="currentColor" stroke="none"><circle cx="12" cy="12" r="1.5"/></g>"#,
);
glyph!(
    /// Watch the replay: play.
    REPLAY, "replay",
    cut: r#"<polygon points="7,4.5 19,12 7,19.5"/>"#,
    round: r#"<polygon points="7.5,5 18.5,12 7.5,19"/>"#,
);
glyph!(
    /// Export a video: an arrow dropping into a tray.
    EXPORT, "export",
    cut: r#"<path d="M12 3V15M6.5 9.5L12 15L17.5 9.5M4 16V20H20V16"/>"#,
    round: r#"<path d="M12 3.5V15M7 10L12 15L17 10M4 15.5V18a2 2 0 0 0 2 2H18a2 2 0 0 0 2-2V15.5"/>"#,
);
glyph!(
    /// Back: to the result, to practice.
    BACK, "back",
    cut: r#"<path d="M21 12H4M10.5 5.5L4 12L10.5 18.5"/>"#,
    round: r#"<path d="M20 12H5M11 6L5 12L11 18"/>"#,
);
glyph!(
    /// Close a dialog or the commands.
    CLOSE, "close",
    cut: r#"<path d="M5 5L19 19M19 5L5 19"/>"#,
    round: r#"<path d="M6 6L18 18M18 6L6 18"/>"#,
);
glyph!(
    /// Commands: a prompt waiting for you to type.
    COMMANDS, "commands",
    cut: r#"<path d="M4 6L10 12L4 18M12 18H20"/>"#,
    round: r#"<path d="M5 7L10 12L5 17M12.5 18H19.5"/>"#,
);
glyph!(
    /// The Practice screen: a keyboard.
    PRACTICE, "practice",
    cut: r#"<rect x="3" y="6" width="18" height="12"/><g fill="currentColor" stroke="none"><rect x="6" y="9" width="2" height="2"/><rect x="9.5" y="9" width="2" height="2"/><rect x="12.5" y="9" width="2" height="2"/><rect x="16" y="9" width="2" height="2"/><rect x="8" y="13" width="8" height="2"/></g>"#,
    round: r#"<rect x="2.5" y="6" width="19" height="12" rx="2.5"/><path d="M6.5 10h.01M10.2 10h.01M13.8 10h.01M17.5 10h.01M8.5 14H15.5"/>"#,
);
glyph!(
    /// The Stats screen: three words from the word chart (wide is slow, tall is fast).
    STATS, "stats",
    cut: r#"<rect x="3" y="13" width="6" height="7"/><path d="M12 3V21"/><rect x="16" y="9" width="5" height="11"/>"#,
    round: r#"<rect x="3" y="13" width="6" height="7" rx="1.5"/><path d="M12 4V20"/><rect x="16" y="9" width="5" height="11" rx="1.5"/>"#,
);
glyph!(
    /// The Settings screen: two sliders.
    SETTINGS, "settings",
    cut: r#"<path d="M3 8H21M3 16H21"/><g fill="currentColor" stroke="none"><rect x="13.5" y="4.5" width="3" height="7"/><rect x="7.5" y="12.5" width="3" height="7"/></g>"#,
    round: r#"<path d="M3.5 8H11.5M18.5 8H20.5M3.5 16H4.5M11.5 16H20.5"/><circle cx="15" cy="8" r="3"/><circle cx="8" cy="16" r="3"/>"#,
);
glyph!(
    /// Time mode: an hourglass when cut, a clock when round.
    TIME, "time",
    cut: r#"<path d="M6 4H18L6 20H18Z"/>"#,
    round: r#"<circle cx="12" cy="12" r="9"/><path d="M12 7V12L15.5 14"/>"#,
);
glyph!(
    /// Words mode: words on two lines, with the spaces between them.
    WORDS, "words",
    cut: r#"<path d="M3 8H10M13 8H21M3 16H8M11 16H18"/>"#,
    round: r#"<path d="M4 8H10M14 8H20M4 16H8M12 16H18"/>"#,
);
glyph!(
    /// Quote mode: quotation marks.
    QUOTE, "quote",
    cut: r#"<path d="M10 12H5V6H10V12L7 18M19 12H14V6H19V12L16 18"/>"#,
    round: r#"<path d="M10 9.5A3 3 0 1 1 4 9.5A3 3 0 0 1 10 9.5V12Q10 16.5 6 17.5M19.5 9.5A3 3 0 1 1 13.5 9.5A3 3 0 0 1 19.5 9.5V12Q19.5 16.5 15.5 17.5"/>"#,
);
glyph!(
    /// Zen mode: balanced stones.
    ZEN, "zen",
    cut: r#"<rect x="4" y="15" width="16" height="5"/><rect x="7" y="10" width="10" height="5"/><rect x="9.5" y="5" width="5" height="5"/>"#,
    round: r#"<ellipse cx="12" cy="18" rx="8" ry="2.3"/><ellipse cx="12" cy="12.2" rx="5.5" ry="2.3"/><ellipse cx="12" cy="6.6" rx="3" ry="2"/>"#,
);
glyph!(
    /// Custom text: a pencil.
    CUSTOM, "custom",
    cut: r#"<path d="M4 20V16L16 4L20 8L8 20ZM13 7L17 11"/>"#,
    round: r#"<path d="M4 20V16L15.59 4.41a2 2 0 0 1 2.82 0l1.18 1.18a2 2 0 0 1 0 2.82L8 20ZM13.5 6.5L17.5 10.5"/>"#,
);

/// Every icon, in the order of the design board.
pub static ALL: [&Glyph; 17] = [
    &NEXT,
    &RESTART,
    &REPEAT,
    &SLOW_WORDS,
    &REPLAY,
    &EXPORT,
    &BACK,
    &CLOSE,
    &COMMANDS,
    &PRACTICE,
    &STATS,
    &SETTINGS,
    &TIME,
    &WORDS,
    &QUOTE,
    &ZEN,
    &CUSTOM,
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_has_its_own_name_in_both_styles() {
        let mut names: Vec<&str> = ALL.iter().flat_map(|g| IconStyle::ALL.map(|style| g.of(style).name)).collect();
        assert_eq!(names.len(), 2 * ALL.len());
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), 2 * ALL.len());
    }

    #[test]
    fn every_drawing_fits_the_24_unit_square_and_closes_its_groups() {
        for glyph in ALL {
            for icon in IconStyle::ALL.map(|style| glyph.of(style)) {
                assert_eq!(icon.view_box(), Some([0.0, 0.0, 24.0, 24.0]), "{}", icon.name);
                assert_eq!(icon.body.matches("<g ").count(), icon.body.matches("</g>").count(), "{}", icon.name);
            }
        }
    }
}
