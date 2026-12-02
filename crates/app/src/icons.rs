//! The app's icons. Each is drawn twice on a 24-unit square, in the colour of the element it
//! sits in: once cut (square-ended lines, sharp corners, no curves) and once round. Settings
//! chooses which set shows (`IconStyle`). The drawings and what each one means are in
//! `design/app-icons.html`.
//!
//! Each drawing also carries a move, played once when its button is pointed at, in which the
//! parts of the icon do what the icon stands for: the sliders' knobs slide, the restart loop's
//! tail goes into its mouth, the export arrow drops into its tray. The moves are SVG animation
//! elements inside the drawing, written with [`anim!`] and [`tf!`]. Every move ends with the
//! drawing as it was. A drawing with them taken out is the icon at rest ([`Glyph::of`]); a
//! part that only shows during the move has `opacity="0"`.

use std::sync::OnceLock;

use rune::Icon;
use typhra_core::IconStyle;

/// The longest any move lasts, in seconds, with a little to spare.
pub const MOVE_SECONDS: f64 = 1.0;

/// One drawing: the icon with its move, and the same at rest (made on first use).
struct Drawing {
    moving: Icon,
    rest_name: &'static str,
    rest: OnceLock<Icon>,
}

impl Drawing {
    fn rest(&'static self) -> &'static Icon {
        self.rest.get_or_init(|| Icon { name: self.rest_name, view: self.moving.view, body: without_moves(self.moving.body).leak() })
    }
}

/// `body` without its animation elements.
fn without_moves(body: &str) -> String {
    let mut out = String::with_capacity(body.len());
    let mut rest = body;
    while let Some(at) = rest.find("<animate") {
        out.push_str(&rest[..at]);
        let end = rest[at..].find("/>").expect("an animation element closes itself");
        rest = &rest[at + end + 2..];
    }
    out + rest
}

/// One icon in both styles.
pub struct Glyph {
    cut: Drawing,
    round: Drawing,
}

impl Glyph {
    /// The icon at rest.
    pub fn of(&'static self, style: IconStyle) -> &'static Icon {
        self.drawing(style).rest()
    }

    /// The icon playing its move: from the moment an element first shows it, once, ending as
    /// [`Glyph::of`] draws it.
    pub fn moving(&'static self, style: IconStyle) -> &'static Icon {
        &self.drawing(style).moving
    }

    fn drawing(&'static self, style: IconStyle) -> &'static Drawing {
        match style {
            IconStyle::Cut => &self.cut,
            IconStyle::Round => &self.round,
        }
    }
}

/// One more easing curve, for each value after the second.
macro_rules! ease {
    ($value:literal) => {
        ";0.4 0 0.2 1"
    };
}

/// Moves the attribute `$attr` of the element this sits in through the values, easing in and out
/// of each, over `$dur` seconds. `$more` is further SVG attributes (`begin`, `keyTimes`).
macro_rules! anim {
    ($attr:literal: $a:literal, $b:literal $(, $rest:literal)*; $dur:literal $(; $more:literal)?) => {
        concat!(
            r#"<animate attributeName=""#, $attr, r#"" values=""#, $a, ";", $b $(, ";", $rest)*, r#"" dur=""#, $dur,
            r#"s" calcMode="spline" keySplines="0.4 0 0.2 1"#, $(ease!($rest),)* r#"""#, $(" ", $more,)? "/>"
        )
    };
}

/// [`anim!`] for the transform of the element this sits in: `$kind` is `translate` (`x y`) or
/// `rotate` (`degrees cx cy`).
macro_rules! tf {
    ($kind:literal: $a:literal, $b:literal $(, $rest:literal)*; $dur:literal $(; $more:literal)?) => {
        concat!(
            r#"<animateTransform attributeName="transform" type=""#, $kind, r#"" values=""#, $a, ";", $b $(, ";", $rest)*, r#"" dur=""#, $dur,
            r#"s" calcMode="spline" keySplines="0.4 0 0.2 1"#, $(ease!($rest),)* r#"""#, $(" ", $more,)? "/>"
        )
    };
}

/// A glyph from its two drawings: the elements of each, which take that style's line. A solid
/// part inside a drawing is wrapped in `<g fill="currentColor" stroke="none">`.
macro_rules! glyph {
    ($(#[$doc:meta])* $name:ident, $id:literal, cut: [$($cut:expr),+ $(,)?], round: [$($round:expr),+ $(,)?] $(,)?) => {
        $(#[$doc])*
        pub static $name: Glyph = Glyph {
            cut: Drawing {
                moving: Icon {
                    name: concat!($id, "-cut-moving"),
                    view: 24.0,
                    body: concat!(r#"<g fill="none" stroke="currentColor" stroke-width="2">"#, $($cut,)+ "</g>"),
                },
                rest_name: concat!($id, "-cut"),
                rest: OnceLock::new(),
            },
            round: Drawing {
                moving: Icon {
                    name: concat!($id, "-round-moving"),
                    view: 24.0,
                    body: concat!(
                        r#"<g fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round">"#,
                        $($round,)+
                        "</g>"
                    ),
                },
                rest_name: concat!($id, "-round"),
                rest: OnceLock::new(),
            },
        };
    };
}

glyph!(
    /// Next test, with new words: the Tab key's symbol, an arrow running up to the caret.
    /// The arrow runs into the caret and knocks it along.
    NEXT, "next",
    cut: [
        r#"<path d="M3 12H16M10.5 6.5L16 12L10.5 17.5">"#, tf!("translate": "0 0", "2.5 0", "0 0"; "0.45"), "</path>",
        r#"<path d="M20 4V20">"#, tf!("translate": "0 0", "1.5 0", "0 0"; "0.4"; r#"begin="0.1s""#), "</path>",
    ],
    round: [
        r#"<path d="M3.5 12H16M11 7L16 12L11 17">"#, tf!("translate": "0 0", "2.5 0", "0 0"; "0.45"), "</path>",
        r#"<path d="M20 5V19">"#, tf!("translate": "0 0", "1.5 0", "0 0"; "0.4"; r#"begin="0.1s""#), "</path>",
    ],
);
glyph!(
    /// Restart: a loop that comes back to where it began, like a snake after its own tail.
    /// Cut, the snake goes once round its square track, its head swinging through each corner.
    /// Round, it chases its tail once round, stretching out behind its head, and catches it.
    ///
    /// Each loop is drawn as its whole track, of which dashes show the snake. The cut one's
    /// values, and the repeat arrows', are sampled along the track by a script: a body is a dash
    /// whose offset runs down, and a head is carried by a translate with a turn about the point
    /// where it meets its body.
    RESTART, "restart",
    cut: [
        r#"<path d="M5 11V19H19V6H5Z" stroke-dasharray="44 10" stroke-dashoffset="54">"#,
        r#"<animate attributeName="stroke-dashoffset" values="54;53.85;53.39;53.17;52.67;52.33;51.68;51.5;50.67;50.46;49.83;49.02;49;47.38;45.56;43.59;41.48;41;40.17;39.33;39.24;38.5;37.67;36.91;36.83;36;34.5;32.04;29.53;27;26.17;25.33;24.5;24.47;23.67;22.83;22;21.96;19.5;17.09;14.76;14;13.17;12.52;12.33;11.5;10.67;10.41;9.83;9;8.44;6.62;4.98;3.54;2.32;1.33;0.61;0.15;0" keyTimes="0;0.0312;0.0625;0.0736;0.0938;0.1052;0.125;0.13;0.1513;0.1562;0.1703;0.1875;0.1878;0.2188;0.25;0.2812;0.3125;0.3193;0.331;0.3425;0.3438;0.3539;0.365;0.375;0.3761;0.387;0.4062;0.4375;0.4688;0.5;0.5103;0.5206;0.5309;0.5312;0.5413;0.5516;0.5621;0.5625;0.5938;0.625;0.6562;0.6667;0.6784;0.6875;0.6903;0.7024;0.7149;0.7188;0.7277;0.7409;0.75;0.7812;0.8125;0.8438;0.875;0.9062;0.9375;0.9688;1" dur="0.9s"/>"#,
        r#"</path>"#,
        r#"<g fill="currentColor" stroke="none">"#,
        r#"<animateTransform attributeName="transform" type="translate" values="0 0;-0.15 0;-0.61 0;-0.83 0;-1.33 0;-1.67 0;-2.32 0;-2.5 0;-3.33 0;-3.54 0;-4.17 0;-4.98 0;-5 0;-5 1.62;-5 3.44;-5 5.41;-5 7.52;-5 8;-5 8.83;-5 9.67;-5 9.76;-5 10.5;-5 11.33;-5 12.09;-5 12.17;-5 13;-3.5 13;-1.04 13;1.47 13;4 13;4.83 13;5.67 13;6.5 13;6.53 13;7.33 13;8.17 13;9 13;9 12.96;9 10.5;9 8.09;9 5.76;9 5;9 4.17;9 3.52;9 3.33;9 2.5;9 1.67;9 1.41;9 0.83;9 0;8.44 0;6.62 0;4.98 0;3.54 0;2.32 0;1.33 0;0.61 0;0.15 0;0 0" keyTimes="0;0.0312;0.0625;0.0736;0.0938;0.1052;0.125;0.13;0.1513;0.1562;0.1703;0.1875;0.1878;0.2188;0.25;0.2812;0.3125;0.3193;0.331;0.3425;0.3438;0.3539;0.365;0.375;0.3761;0.387;0.4062;0.4375;0.4688;0.5;0.5103;0.5206;0.5309;0.5312;0.5413;0.5516;0.5621;0.5625;0.5938;0.625;0.6562;0.6667;0.6784;0.6875;0.6903;0.7024;0.7149;0.7188;0.7277;0.7409;0.75;0.7812;0.8125;0.8438;0.875;0.9062;0.9375;0.9688;1" dur="0.9s"/>"#,
        r#"<polygon points="10.5,1.5 10.5,10.5 4.5,6">"#,
        r#"<animateTransform attributeName="transform" type="rotate" values="0 10 6;-14.3 10 6;-28.5 10 6;-33.6 10 6;-42.9 10 6;-48.2 10 6;-57.6 10 6;-60 10 6;-70.5 10 6;-73.1 10 6;-80.4 10 6;-89.8 10 6;-90 10 6;-90 10 6;-90 10 6;-90 10 6;-90 10 6;-90 10 6;-123.6 10 6;-138.2 10 6;-139.5 10 6;-150 10 6;-160.5 10 6;-169.5 10 6;-170.4 10 6;-180 10 6;-180 10 6;-180 10 6;-180 10 6;-180 10 6;-213.6 10 6;-228.2 10 6;-240 10 6;-240.4 10 6;-250.5 10 6;-260.4 10 6;-270 10 6;-270 10 6;-270 10 6;-270 10 6;-270 10 6;-270.6 10 6;-303.6 10 6;-315.2 10 6;-318.2 10 6;-330 10 6;-340.5 10 6;-343.6 10 6;-350.4 10 6;-360 10 6;-360 10 6;-360 10 6;-360 10 6;-360 10 6;-360 10 6;-360 10 6;-360 10 6;-360 10 6;-360 10 6" keyTimes="0;0.0312;0.0625;0.0736;0.0938;0.1052;0.125;0.13;0.1513;0.1562;0.1703;0.1875;0.1878;0.2188;0.25;0.2812;0.3125;0.3193;0.331;0.3425;0.3438;0.3539;0.365;0.375;0.3761;0.387;0.4062;0.4375;0.4688;0.5;0.5103;0.5206;0.5309;0.5312;0.5413;0.5516;0.5621;0.5625;0.5938;0.625;0.6562;0.6667;0.6784;0.6875;0.6903;0.7024;0.7149;0.7188;0.7277;0.7409;0.75;0.7812;0.8125;0.8438;0.875;0.9062;0.9375;0.9688;1" dur="0.9s"/>"#,
        r#"</polygon></g>"#,
    ],
    round: [
        "<g>",
        tf!("rotate": "0 12 12", "-360 12 12", "-360 12 12"; "0.85"; r#"keyTimes="0;0.8;1""#),
        r#"<path d="M4 4V8.5H8.5"/>"#,
        r#"<path d="M4.81 8.5A8 8 0 1 1 4.48 9.26" pathLength="1" stroke-dasharray="0.9011 1">"#,
        anim!("stroke-dasharray": "0.9011 1", "0.45 1", "0.995 1", "0.9011 1"; "0.85"; r#"keyTimes="0;0.4;0.8;1""#),
        "</path></g>",
    ],
);
glyph!(
    /// Repeat the test you just took: two arrows chasing each other round, the same ground again.
    /// They run along their track, half way round, into each other's place.
    REPEAT, "repeat",
    cut: [
        r#"<path d="M4 12V7H20V17H4Z" stroke-dasharray="19 7" stroke-dashoffset="26">"#,
        r#"<animate attributeName="stroke-dashoffset" values="26;25.93;25.71;25.36;24.88;24.29;24;23.6;23.3;22.81;22.6;21.94;21.9;21.2;20.99;20.5;19.97;18.9;17.77;16.61;15.42;14.22;14;13.3;13;12.6;11.9;11.78;11.2;10.58;10.5;9.39;8.23;7.1;6.03;5.01;4.06;3.19;2.4;1.71;1.12;0.64;0.29;0.07;0" keyTimes="0;0.0312;0.0625;0.0938;0.125;0.1562;0.1701;0.1875;0.1998;0.2188;0.2266;0.25;0.2513;0.2744;0.2812;0.2964;0.3125;0.3438;0.375;0.4062;0.4375;0.4688;0.4743;0.4923;0.5;0.5103;0.5282;0.5312;0.5463;0.5625;0.5645;0.5938;0.625;0.6562;0.6875;0.7188;0.75;0.7812;0.8125;0.8438;0.875;0.9062;0.9375;0.9688;1" dur="0.7s"/>"#,
        r#"</path>"#,
        r#"<g>"#,
        r#"<animateTransform attributeName="transform" type="translate" values="0 0;0.07 0;0.29 0;0.64 0;1.12 0;1.71 0;2 0;2 0.4;2 0.7;2 1.19;2 1.4;2 2.06;2 2.1;2 2.8;2 3.01;2 3.5;2 4.03;2 5.1;2 6.23;2 7.39;2 8.58;2 9.78;2 10;1.3 10;1 10;0.6 10;-0.1 10;-0.22 10;-0.8 10;-1.42 10;-1.5 10;-2.61 10;-3.77 10;-4.9 10;-5.97 10;-6.99 10;-7.94 10;-8.81 10;-9.6 10;-10.29 10;-10.88 10;-11.36 10;-11.71 10;-11.93 10;-12 10" keyTimes="0;0.0312;0.0625;0.0938;0.125;0.1562;0.1701;0.1875;0.1998;0.2188;0.2266;0.25;0.2513;0.2744;0.2812;0.2964;0.3125;0.3438;0.375;0.4062;0.4375;0.4688;0.4743;0.4923;0.5;0.5103;0.5282;0.5312;0.5463;0.5625;0.5645;0.5938;0.625;0.6562;0.6875;0.7188;0.75;0.7812;0.8125;0.8438;0.875;0.9062;0.9375;0.9688;1" dur="0.7s"/>"#,
        r#"<path d="M14.5 3.5L18 7L14.5 10.5">"#,
        r#"<animateTransform attributeName="transform" type="rotate" values="0 18 7;0 18 7;0 18 7;0 18 7;0 18 7;0 18 7;0 18 7;6.6 18 7;11.5 18 7;19.8 18 7;23.6 18 7;36.1 18 7;36.9 18 7;53.1 18 7;59.4 18 7;90 18 7;90 18 7;90 18 7;90 18 7;90 18 7;90 18 7;90 18 7;90 18 7;101.5 18 7;106.6 18 7;113.6 18 7;126.9 18 7;129.3 18 7;143.1 18 7;168.1 18 7;180 18 7;180 18 7;180 18 7;180 18 7;180 18 7;180 18 7;180 18 7;180 18 7;180 18 7;180 18 7;180 18 7;180 18 7;180 18 7;180 18 7;180 18 7" keyTimes="0;0.0312;0.0625;0.0938;0.125;0.1562;0.1701;0.1875;0.1998;0.2188;0.2266;0.25;0.2513;0.2744;0.2812;0.2964;0.3125;0.3438;0.375;0.4062;0.4375;0.4688;0.4743;0.4923;0.5;0.5103;0.5282;0.5312;0.5463;0.5625;0.5645;0.5938;0.625;0.6562;0.6875;0.7188;0.75;0.7812;0.8125;0.8438;0.875;0.9062;0.9375;0.9688;1" dur="0.7s"/>"#,
        r#"</path></g>"#,
        r#"<g>"#,
        r#"<animateTransform attributeName="transform" type="translate" values="0 0;-0.07 0;-0.29 0;-0.64 0;-1.12 0;-1.71 0;-2 0;-2 -0.4;-2 -0.7;-2 -1.19;-2 -1.4;-2 -2.06;-2 -2.1;-2 -2.8;-2 -3.01;-2 -3.5;-2 -4.03;-2 -5.1;-2 -6.23;-2 -7.39;-2 -8.58;-2 -9.78;-2 -10;-1.3 -10;-1 -10;-0.6 -10;0.1 -10;0.22 -10;0.8 -10;1.42 -10;1.5 -10;2.61 -10;3.77 -10;4.9 -10;5.97 -10;6.99 -10;7.94 -10;8.81 -10;9.6 -10;10.29 -10;10.88 -10;11.36 -10;11.71 -10;11.93 -10;12 -10" keyTimes="0;0.0312;0.0625;0.0938;0.125;0.1562;0.1701;0.1875;0.1998;0.2188;0.2266;0.25;0.2513;0.2744;0.2812;0.2964;0.3125;0.3438;0.375;0.4062;0.4375;0.4688;0.4743;0.4923;0.5;0.5103;0.5282;0.5312;0.5463;0.5625;0.5645;0.5938;0.625;0.6562;0.6875;0.7188;0.75;0.7812;0.8125;0.8438;0.875;0.9062;0.9375;0.9688;1" dur="0.7s"/>"#,
        r#"<path d="M9.5 13.5L6 17L9.5 20.5">"#,
        r#"<animateTransform attributeName="transform" type="rotate" values="0 6 17;0 6 17;0 6 17;0 6 17;0 6 17;0 6 17;0 6 17;6.6 6 17;11.5 6 17;19.8 6 17;23.6 6 17;36.1 6 17;36.9 6 17;53.1 6 17;59.4 6 17;90 6 17;90 6 17;90 6 17;90 6 17;90 6 17;90 6 17;90 6 17;90 6 17;101.5 6 17;106.6 6 17;113.6 6 17;126.9 6 17;129.3 6 17;143.1 6 17;168.1 6 17;180 6 17;180 6 17;180 6 17;180 6 17;180 6 17;180 6 17;180 6 17;180 6 17;180 6 17;180 6 17;180 6 17;180 6 17;180 6 17;180 6 17;180 6 17" keyTimes="0;0.0312;0.0625;0.0938;0.125;0.1562;0.1701;0.1875;0.1998;0.2188;0.2266;0.25;0.2513;0.2744;0.2812;0.2964;0.3125;0.3438;0.375;0.4062;0.4375;0.4688;0.4743;0.4923;0.5;0.5103;0.5282;0.5312;0.5463;0.5625;0.5645;0.5938;0.625;0.6562;0.6875;0.7188;0.75;0.7812;0.8125;0.8438;0.875;0.9062;0.9375;0.9688;1" dur="0.7s"/>"#,
        r#"</path></g>"#,
    ],
    round: [
        r#"<path d="M4 12V9a2 2 0 0 1 2-2H18a2 2 0 0 1 2 2V15a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2Z" pathLength="2" stroke-dasharray="0.74708 0.25292" stroke-dashoffset="1">"#,
        r#"<animate attributeName="stroke-dashoffset" values="1;0.9971;0.9888;0.9753;0.9677;0.957;0.9353;0.9344;0.9077;0.903;0.8774;0.8706;0.8438;0.8072;0.7681;0.7471;0.7267;0.6836;0.639;0.6235;0.5933;0.5912;0.5589;0.5468;0.5265;0.5;0.4942;0.4532;0.4067;0.361;0.3164;0.2733;0.2319;0.1928;0.1562;0.1226;0.0923;0.0656;0.043;0.0247;0.0112;0.0029;0" keyTimes="0;0.0312;0.0625;0.0938;0.1078;0.125;0.1551;0.1562;0.1875;0.1926;0.2188;0.2253;0.25;0.2812;0.3125;0.3286;0.3438;0.375;0.4062;0.4169;0.4375;0.4389;0.4607;0.4688;0.4823;0.5;0.5039;0.5312;0.5625;0.5938;0.625;0.6562;0.6875;0.7188;0.75;0.7812;0.8125;0.8438;0.875;0.9062;0.9375;0.9688;1" dur="0.7s"/>"#,
        r#"</path>"#,
        r#"<g>"#,
        r#"<animateTransform attributeName="transform" type="translate" values="0 0;0.07 0;0.27 0.02;0.59 0.09;0.77 0.15;1 0.27;1.41 0.59;1.43 0.6;1.8 1.13;1.85 1.23;1.99 1.84;2 2;2 2.65;2 3.54;2 4.49;2 5;2 5.49;2 6.54;2 7.63;2 8;1.87 8.72;1.85 8.77;1.41 9.41;1.19 9.61;0.77 9.85;0.14 9.99;0 10;-1 10;-2.12 10;-3.23 10;-4.32 10;-5.36 10;-6.37 10;-7.32 10;-8.21 10;-9.02 10;-9.76 10;-10.41 10;-10.96 10;-11.4 10;-11.73 10;-11.93 10;-12 10" keyTimes="0;0.0312;0.0625;0.0938;0.1078;0.125;0.1551;0.1562;0.1875;0.1926;0.2188;0.2253;0.25;0.2812;0.3125;0.3286;0.3438;0.375;0.4062;0.4169;0.4375;0.4389;0.4607;0.4688;0.4823;0.5;0.5039;0.5312;0.5625;0.5938;0.625;0.6562;0.6875;0.7188;0.75;0.7812;0.8125;0.8438;0.875;0.9062;0.9375;0.9688;1" dur="0.7s"/>"#,
        r#"<path d="M15 4l3 3-3 3">"#,
        r#"<animateTransform attributeName="transform" type="rotate" values="0 18 7;2 18 7;7.8 18 7;17.2 18 7;22.5 18 7;29.9 18 7;45 18 7;45.6 18 7;64.2 18 7;67.5 18 7;85.3 18 7;90 18 7;90 18 7;90 18 7;90 18 7;90 18 7;90 18 7;90 18 7;90 18 7;90 18 7;111.1 18 7;112.5 18 7;135 18 7;143.4 18 7;157.5 18 7;175.9 18 7;180 18 7;180 18 7;180 18 7;180 18 7;180 18 7;180 18 7;180 18 7;180 18 7;180 18 7;180 18 7;180 18 7;180 18 7;180 18 7;180 18 7;180 18 7;180 18 7;180 18 7" keyTimes="0;0.0312;0.0625;0.0938;0.1078;0.125;0.1551;0.1562;0.1875;0.1926;0.2188;0.2253;0.25;0.2812;0.3125;0.3286;0.3438;0.375;0.4062;0.4169;0.4375;0.4389;0.4607;0.4688;0.4823;0.5;0.5039;0.5312;0.5625;0.5938;0.625;0.6562;0.6875;0.7188;0.75;0.7812;0.8125;0.8438;0.875;0.9062;0.9375;0.9688;1" dur="0.7s"/>"#,
        r#"</path></g>"#,
        r#"<g>"#,
        r#"<animateTransform attributeName="transform" type="translate" values="0 0;-0.07 0;-0.27 -0.02;-0.59 -0.09;-0.77 -0.15;-1 -0.27;-1.41 -0.59;-1.43 -0.6;-1.8 -1.13;-1.85 -1.23;-1.99 -1.84;-2 -2;-2 -2.65;-2 -3.54;-2 -4.49;-2 -5;-2 -5.49;-2 -6.54;-2 -7.63;-2 -8;-1.87 -8.72;-1.85 -8.77;-1.41 -9.41;-1.19 -9.61;-0.77 -9.85;-0.14 -9.99;0 -10;1 -10;2.12 -10;3.23 -10;4.32 -10;5.36 -10;6.37 -10;7.32 -10;8.21 -10;9.02 -10;9.76 -10;10.41 -10;10.96 -10;11.4 -10;11.73 -10;11.93 -10;12 -10" keyTimes="0;0.0312;0.0625;0.0938;0.1078;0.125;0.1551;0.1562;0.1875;0.1926;0.2188;0.2253;0.25;0.2812;0.3125;0.3286;0.3438;0.375;0.4062;0.4169;0.4375;0.4389;0.4607;0.4688;0.4823;0.5;0.5039;0.5312;0.5625;0.5938;0.625;0.6562;0.6875;0.7188;0.75;0.7812;0.8125;0.8438;0.875;0.9062;0.9375;0.9688;1" dur="0.7s"/>"#,
        r#"<path d="M9 14l-3 3 3 3">"#,
        r#"<animateTransform attributeName="transform" type="rotate" values="0 6 17;2 6 17;7.8 6 17;17.2 6 17;22.5 6 17;29.9 6 17;45 6 17;45.6 6 17;64.2 6 17;67.5 6 17;85.3 6 17;90 6 17;90 6 17;90 6 17;90 6 17;90 6 17;90 6 17;90 6 17;90 6 17;90 6 17;111.1 6 17;112.5 6 17;135 6 17;143.4 6 17;157.5 6 17;175.9 6 17;180 6 17;180 6 17;180 6 17;180 6 17;180 6 17;180 6 17;180 6 17;180 6 17;180 6 17;180 6 17;180 6 17;180 6 17;180 6 17;180 6 17;180 6 17;180 6 17;180 6 17" keyTimes="0;0.0312;0.0625;0.0938;0.1078;0.125;0.1551;0.1562;0.1875;0.1926;0.2188;0.2253;0.25;0.2812;0.3125;0.3286;0.3438;0.375;0.4062;0.4169;0.4375;0.4389;0.4607;0.4688;0.4823;0.5;0.5039;0.5312;0.5625;0.5938;0.625;0.6562;0.6875;0.7188;0.75;0.7812;0.8125;0.8438;0.875;0.9062;0.9375;0.9688;1" dur="0.7s"/>"#,
        r#"</path></g>"#,
    ],
);
glyph!(
    /// Practise the slow words: a target. The rings close in on the middle, which takes the hit.
    SLOW_WORDS, "slow-words",
    cut: [
        r#"<rect x="4" y="4" width="16" height="16">"#,
        anim!("x": "4", "5.5", "4"; "0.5"), anim!("y": "4", "5.5", "4"; "0.5"),
        anim!("width": "16", "13", "16"; "0.5"), anim!("height": "16", "13", "16"; "0.5"),
        "</rect>",
        r#"<rect x="10" y="10" width="4" height="4">"#,
        anim!("x": "10", "9", "10"; "0.4"; r#"begin="0.12s""#), anim!("y": "10", "9", "10"; "0.4"; r#"begin="0.12s""#),
        anim!("width": "4", "6", "4"; "0.4"; r#"begin="0.12s""#), anim!("height": "4", "6", "4"; "0.4"; r#"begin="0.12s""#),
        "</rect>",
    ],
    round: [
        r#"<circle cx="12" cy="12" r="9">"#, anim!("r": "9", "7.4", "9"; "0.5"), "</circle>",
        r#"<circle cx="12" cy="12" r="4.5">"#, anim!("r": "4.5", "3.4", "4.5"; "0.45"; r#"begin="0.07s""#), "</circle>",
        r#"<g fill="currentColor" stroke="none"><circle cx="12" cy="12" r="1.5">"#,
        anim!("r": "1.5", "2.5", "1.5"; "0.4"; r#"begin="0.14s""#),
        "</circle></g>",
    ],
);
glyph!(
    /// Watch the replay: play. It runs off to the right and comes in again from the left.
    REPLAY, "replay",
    cut: [
        r#"<polygon points="7,4.5 19,12 7,19.5">"#,
        tf!("translate": "0 0", "5 0", "-5 0", "0 0"; "0.6"; r#"keyTimes="0;0.4;0.45;1""#),
        r#"<animate attributeName="opacity" values="1;0;0;1;1" keyTimes="0;0.4;0.45;0.8;1" dur="0.6s"/>"#,
        "</polygon>",
    ],
    round: [
        r#"<polygon points="7.5,5 18.5,12 7.5,19">"#,
        tf!("translate": "0 0", "5 0", "-5 0", "0 0"; "0.6"; r#"keyTimes="0;0.4;0.45;1""#),
        r#"<animate attributeName="opacity" values="1;0;0;1;1" keyTimes="0;0.4;0.45;0.8;1" dur="0.6s"/>"#,
        "</polygon>",
    ],
);
glyph!(
    /// Export a video: an arrow dropping into a tray. It lifts, drops, and the tray takes its
    /// weight.
    EXPORT, "export",
    cut: [
        r#"<path d="M12 3V15M6.5 9.5L12 15L17.5 9.5">"#,
        tf!("translate": "0 0", "0 -2", "0 3", "0 0"; "0.65"; r#"keyTimes="0;0.3;0.58;1""#),
        "</path>",
        r#"<path d="M4 16V20H20V16">"#,
        tf!("translate": "0 0", "0 0", "0 1.2", "0 0"; "0.65"; r#"keyTimes="0;0.5;0.66;1""#),
        "</path>",
    ],
    round: [
        r#"<path d="M12 3.5V15M7 10L12 15L17 10">"#,
        tf!("translate": "0 0", "0 -2", "0 3", "0 0"; "0.65"; r#"keyTimes="0;0.3;0.58;1""#),
        "</path>",
        r#"<path d="M4 15.5V18a2 2 0 0 0 2 2H18a2 2 0 0 0 2-2V15.5">"#,
        tf!("translate": "0 0", "0 0", "0 1.2", "0 0"; "0.65"; r#"keyTimes="0;0.5;0.66;1""#),
        "</path>",
    ],
);
glyph!(
    /// Back: to the result, to practice. It goes off the way it points and comes in again from
    /// behind.
    BACK, "back",
    cut: [r#"<path d="M21 12H4M10.5 5.5L4 12L10.5 18.5">"#, tf!("translate": "0 0", "-6 0", "6 0", "0 0"; "0.6"; r#"keyTimes="0;0.4;0.45;1""#), r#"<animate attributeName="opacity" values="1;0;0;1;1" keyTimes="0;0.4;0.45;0.8;1" dur="0.6s"/>"#, "</path>"],
    round: [r#"<path d="M20 12H5M11 6L5 12L11 18">"#, tf!("translate": "0 0", "-6 0", "6 0", "0 0"; "0.6"; r#"keyTimes="0;0.4;0.45;1""#), r#"<animate attributeName="opacity" values="1;0;0;1;1" keyTimes="0;0.4;0.45;0.8;1" dur="0.6s"/>"#, "</path>"],
);
glyph!(
    /// Close a dialog or the commands. The cross folds shut into its middle, turning, and opens.
    CLOSE, "close",
    cut: [
        "<g>", tf!("rotate": "0 12 12", "90 12 12"; "0.45"),
        r#"<line x1="5" y1="5" x2="19" y2="19">"#,
        anim!("x1": "5", "10", "5"; "0.45"), anim!("y1": "5", "10", "5"; "0.45"),
        anim!("x2": "19", "14", "19"; "0.45"), anim!("y2": "19", "14", "19"; "0.45"),
        "</line>",
        r#"<line x1="19" y1="5" x2="5" y2="19">"#,
        anim!("x1": "19", "14", "19"; "0.45"), anim!("y1": "5", "10", "5"; "0.45"),
        anim!("x2": "5", "10", "5"; "0.45"), anim!("y2": "19", "14", "19"; "0.45"),
        "</line></g>",
    ],
    round: [
        "<g>", tf!("rotate": "0 12 12", "90 12 12"; "0.45"),
        r#"<line x1="6" y1="6" x2="18" y2="18">"#,
        anim!("x1": "6", "10", "6"; "0.45"), anim!("y1": "6", "10", "6"; "0.45"),
        anim!("x2": "18", "14", "18"; "0.45"), anim!("y2": "18", "14", "18"; "0.45"),
        "</line>",
        r#"<line x1="18" y1="6" x2="6" y2="18">"#,
        anim!("x1": "18", "14", "18"; "0.45"), anim!("y1": "6", "10", "6"; "0.45"),
        anim!("x2": "6", "10", "6"; "0.45"), anim!("y2": "18", "14", "18"; "0.45"),
        "</line></g>",
    ],
);
glyph!(
    /// Commands: a prompt waiting for you to type. The prompt leans in and the cursor blinks.
    COMMANDS, "commands",
    cut: [
        r#"<path d="M4 6L10 12L4 18">"#, tf!("translate": "0 0", "2 0", "0 0"; "0.4"), "</path>",
        r#"<path d="M12 18H20"><animate attributeName="opacity" values="1;0;1;0;1" calcMode="discrete" dur="0.9s"/></path>"#,
    ],
    round: [
        r#"<path d="M5 7L10 12L5 17">"#, tf!("translate": "0 0", "2 0", "0 0"; "0.4"), "</path>",
        r#"<path d="M12.5 18H19.5"><animate attributeName="opacity" values="1;0;1;0;1" calcMode="discrete" dur="0.9s"/></path>"#,
    ],
);
glyph!(
    /// The Practice screen: a keyboard. Its keys are typed one after another, then the space bar.
    PRACTICE, "practice",
    cut: [
        r#"<rect x="3" y="6" width="18" height="12"/><g fill="currentColor" stroke="none">"#,
        r#"<rect x="6" y="9" width="2" height="2">"#, anim!("y": "9", "10.3", "9"; "0.22"), "</rect>",
        r#"<rect x="9.5" y="9" width="2" height="2">"#, anim!("y": "9", "10.3", "9"; "0.22"; r#"begin="0.08s""#), "</rect>",
        r#"<rect x="12.5" y="9" width="2" height="2">"#, anim!("y": "9", "10.3", "9"; "0.22"; r#"begin="0.16s""#), "</rect>",
        r#"<rect x="16" y="9" width="2" height="2">"#, anim!("y": "9", "10.3", "9"; "0.22"; r#"begin="0.24s""#), "</rect>",
        r#"<rect x="8" y="13" width="8" height="2">"#, anim!("y": "13", "14.3", "13"; "0.26"; r#"begin="0.38s""#), "</rect>",
        "</g>",
    ],
    round: [
        r#"<rect x="2.5" y="6" width="19" height="12" rx="2.5"/>"#,
        r#"<path d="M6.5 10h.01">"#, tf!("translate": "0 0", "0 1.4", "0 0"; "0.22"), "</path>",
        r#"<path d="M10.2 10h.01">"#, tf!("translate": "0 0", "0 1.4", "0 0"; "0.22"; r#"begin="0.08s""#), "</path>",
        r#"<path d="M13.8 10h.01">"#, tf!("translate": "0 0", "0 1.4", "0 0"; "0.22"; r#"begin="0.16s""#), "</path>",
        r#"<path d="M17.5 10h.01">"#, tf!("translate": "0 0", "0 1.4", "0 0"; "0.22"; r#"begin="0.24s""#), "</path>",
        r#"<path d="M8.5 14H15.5">"#, tf!("translate": "0 0", "0 1.3", "0 0"; "0.26"; r#"begin="0.38s""#), "</path>",
    ],
);
glyph!(
    /// The Stats screen: three words from the word chart (wide is slow, tall is fast). The bars
    /// sink to the baseline and rise again, as they do on the results.
    STATS, "stats",
    cut: [
        r#"<rect x="3" y="13" width="6" height="7">"#,
        anim!("y": "13", "18", "11.8", "13"; "0.6"; r#"keyTimes="0;0.3;0.75;1""#),
        anim!("height": "7", "2", "8.2", "7"; "0.6"; r#"keyTimes="0;0.3;0.75;1""#),
        "</rect>",
        r#"<path d="M12 3V21"/>"#,
        r#"<rect x="16" y="9" width="5" height="11">"#,
        anim!("y": "9", "18", "7.4", "9"; "0.6"; r#"begin="0.1s" keyTimes="0;0.3;0.75;1""#),
        anim!("height": "11", "2", "12.6", "11"; "0.6"; r#"begin="0.1s" keyTimes="0;0.3;0.75;1""#),
        "</rect>",
    ],
    round: [
        r#"<rect x="3" y="13" width="6" height="7" rx="1.5">"#,
        anim!("y": "13", "17", "11.8", "13"; "0.6"; r#"keyTimes="0;0.3;0.75;1""#),
        anim!("height": "7", "3", "8.2", "7"; "0.6"; r#"keyTimes="0;0.3;0.75;1""#),
        "</rect>",
        r#"<path d="M12 4V20"/>"#,
        r#"<rect x="16" y="9" width="5" height="11" rx="1.5">"#,
        anim!("y": "9", "17", "7.4", "9"; "0.6"; r#"begin="0.1s" keyTimes="0;0.3;0.75;1""#),
        anim!("height": "11", "3", "12.6", "11"; "0.6"; r#"begin="0.1s" keyTimes="0;0.3;0.75;1""#),
        "</rect>",
    ],
);
glyph!(
    /// The Settings screen: two sliders. Each knob slides along its line to the other's side
    /// and back.
    SETTINGS, "settings",
    cut: [
        r#"<path d="M3 8H21M3 16H21"/><g fill="currentColor" stroke="none">"#,
        r#"<rect x="13.5" y="4.5" width="3" height="7">"#, anim!("x": "13.5", "6.5", "13.5"; "0.75"), "</rect>",
        r#"<rect x="7.5" y="12.5" width="3" height="7">"#, anim!("x": "7.5", "14.5", "7.5"; "0.75"; r#"begin="0.06s""#), "</rect>",
        "</g>",
    ],
    round: [
        r#"<line x1="3.5" y1="8" x2="11.5" y2="8">"#, anim!("x2": "11.5", "5.5", "11.5"; "0.75"), "</line>",
        r#"<circle cx="15" cy="8" r="3">"#, anim!("cx": "15", "9", "15"; "0.75"), "</circle>",
        r#"<line x1="18.5" y1="8" x2="20.5" y2="8">"#, anim!("x1": "18.5", "12.5", "18.5"; "0.75"), "</line>",
        r#"<line x1="3.5" y1="16" x2="4.5" y2="16">"#, anim!("x2": "4.5", "10.5", "4.5"; "0.75"; r#"begin="0.06s""#), "</line>",
        r#"<circle cx="8" cy="16" r="3">"#, anim!("cx": "8", "14", "8"; "0.75"; r#"begin="0.06s""#), "</circle>",
        r#"<line x1="11.5" y1="16" x2="20.5" y2="16">"#, anim!("x1": "11.5", "17.5", "11.5"; "0.75"; r#"begin="0.06s""#), "</line>",
    ],
);
glyph!(
    /// Time mode: an hourglass when cut, a clock when round. The hourglass is turned over; the
    /// clock's hands run round, the long one twice as fast.
    TIME, "time",
    cut: [
        "<g>", tf!("rotate": "0 12 12", "180 12 12"; "0.6"), r#"<path d="M6 4H18L6 20H18Z"/></g>"#,
    ],
    round: [
        r#"<circle cx="12" cy="12" r="9"/>"#,
        r#"<line x1="12" y1="7" x2="12" y2="12">"#, tf!("rotate": "0 12 12", "720 12 12"; "0.9"), "</line>",
        r#"<line x1="12" y1="12" x2="15.5" y2="14">"#, tf!("rotate": "0 12 12", "360 12 12"; "0.9"), "</line>",
    ],
);
glyph!(
    /// Words mode: words on two lines, with the spaces between them. They go dim and light up
    /// one at a time in reading order, as typed words do.
    WORDS, "words",
    cut: [
        r#"<path d="M3 8H10"><animate attributeName="opacity" values="1;0.3;0.3;1;1" keyTimes="0;0.12;0.2;0.32;1" dur="0.8s"/></path>"#,
        r#"<path d="M13 8H21"><animate attributeName="opacity" values="1;0.3;0.3;1;1" keyTimes="0;0.12;0.4;0.52;1" dur="0.8s"/></path>"#,
        r#"<path d="M3 16H8"><animate attributeName="opacity" values="1;0.3;0.3;1;1" keyTimes="0;0.12;0.6;0.72;1" dur="0.8s"/></path>"#,
        r#"<path d="M11 16H18"><animate attributeName="opacity" values="1;0.3;0.3;1;1" keyTimes="0;0.12;0.8;0.92;1" dur="0.8s"/></path>"#,
    ],
    round: [
        r#"<path d="M4 8H10"><animate attributeName="opacity" values="1;0.3;0.3;1;1" keyTimes="0;0.12;0.2;0.32;1" dur="0.8s"/></path>"#,
        r#"<path d="M14 8H20"><animate attributeName="opacity" values="1;0.3;0.3;1;1" keyTimes="0;0.12;0.4;0.52;1" dur="0.8s"/></path>"#,
        r#"<path d="M4 16H8"><animate attributeName="opacity" values="1;0.3;0.3;1;1" keyTimes="0;0.12;0.6;0.72;1" dur="0.8s"/></path>"#,
        r#"<path d="M12 16H18"><animate attributeName="opacity" values="1;0.3;0.3;1;1" keyTimes="0;0.12;0.8;0.92;1" dur="0.8s"/></path>"#,
    ],
);
glyph!(
    /// Quote mode: quotation marks. They hop one after the other, opening and closing.
    QUOTE, "quote",
    cut: [
        r#"<path d="M10 12H5V6H10V12L7 18">"#, tf!("translate": "0 0", "0 -2.5", "0 0"; "0.36"), "</path>",
        r#"<path d="M19 12H14V6H19V12L16 18">"#, tf!("translate": "0 0", "0 -2.5", "0 0"; "0.36"; r#"begin="0.14s""#), "</path>",
    ],
    round: [
        r#"<path d="M10 9.5A3 3 0 1 1 4 9.5A3 3 0 0 1 10 9.5V12Q10 16.5 6 17.5">"#,
        tf!("translate": "0 0", "0 -2.5", "0 0"; "0.36"),
        "</path>",
        r#"<path d="M19.5 9.5A3 3 0 1 1 13.5 9.5A3 3 0 0 1 19.5 9.5V12Q19.5 16.5 15.5 17.5">"#,
        tf!("translate": "0 0", "0 -2.5", "0 0"; "0.36"; r#"begin="0.14s""#),
        "</path>",
    ],
);
glyph!(
    /// Zen mode: balanced stones. The upper two float up, the top one higher, and settle back.
    ZEN, "zen",
    cut: [
        r#"<rect x="4" y="15" width="16" height="5"/>"#,
        r#"<rect x="7" y="10" width="10" height="5">"#, tf!("translate": "0 0", "0 -1.3", "0 0"; "0.95"), "</rect>",
        r#"<rect x="9.5" y="5" width="5" height="5">"#, tf!("translate": "0 0", "0 -3.3", "0 0"; "0.95"), "</rect>",
    ],
    round: [
        r#"<ellipse cx="12" cy="18" rx="8" ry="2.3"/>"#,
        r#"<ellipse cx="12" cy="12.2" rx="5.5" ry="2.3">"#, anim!("cy": "12.2", "11", "12.2"; "0.95"), "</ellipse>",
        r#"<ellipse cx="12" cy="6.6" rx="3" ry="2">"#, anim!("cy": "6.6", "3.6", "6.6"; "0.95"), "</ellipse>",
    ],
);
glyph!(
    /// Custom text: a pencil. It writes a short line, which fades as the pencil comes back.
    CUSTOM, "custom",
    cut: [
        r#"<path d="M4 20V16L16 4L20 8L8 20ZM13 7L17 11">"#,
        tf!("translate": "0 0", "2.6 0", "1.4 -1.6", "0 0"; "0.8"; r#"keyTimes="0;0.4;0.7;1""#),
        "</path>",
        r#"<path d="M3 22.5H8" opacity="0" pathLength="1" stroke-dasharray="1 2" stroke-dashoffset="1" stroke-width="1.5">"#,
        r#"<animate attributeName="opacity" values="0;1;1;0" keyTimes="0;0.04;0.6;1" dur="0.8s"/>"#,
        anim!("stroke-dashoffset": "1", "0", "0"; "0.8"; r#"keyTimes="0;0.4;1""#),
        "</path>",
    ],
    round: [
        r#"<path d="M4 20V16L15.59 4.41a2 2 0 0 1 2.82 0l1.18 1.18a2 2 0 0 1 0 2.82L8 20ZM13.5 6.5L17.5 10.5">"#,
        tf!("translate": "0 0", "2.6 0", "1.4 -1.6", "0 0"; "0.8"; r#"keyTimes="0;0.4;0.7;1""#),
        "</path>",
        r#"<path d="M3 22.5H8" opacity="0" pathLength="1" stroke-dasharray="1 2" stroke-dashoffset="1" stroke-width="1.5">"#,
        r#"<animate attributeName="opacity" values="0;1;1;0" keyTimes="0;0.04;0.6;1" dur="0.8s"/>"#,
        anim!("stroke-dashoffset": "1", "0", "0"; "0.8"; r#"keyTimes="0;0.4;1""#),
        "</path>",
    ],
);

glyph!(
    /// The source code on GitHub: the cat that is GitHub's mark, drawn in line. It wags its tail.
    GITHUB, "github",
    cut: [
        r#"<path d="M9 21V17L7.5 15.5H6L4 13.5V8.5L5 7V3L8.5 4.5H15.5L19 3V7L20 8.5V13.5L18 15.5H16.5L15 17V21"/>"#,
        r#"<path d="M9 19H6.5L4 16.5">"#,
        tf!("rotate": "0 9 19", "-24 9 19", "14 9 19", "0 9 19"; "0.6"; r#"keyTimes="0;0.35;0.7;1""#),
        "</path>",
    ],
    round: [
        r#"<path d="M9 21v-3.5c0-1 .3-1.8 1-2.5-3-.3-6-1.7-6-6 0-1.3.4-2.4 1.2-3.3-.2-.9-.2-2.1.3-3.2 0 0 1.1-.3 3.4 1.3a11 11 0 0 1 6.2 0c2.3-1.6 3.4-1.3 3.4-1.3.5 1.1.5 2.3.3 3.2.8.9 1.2 2 1.2 3.3 0 4.3-3 5.7-6 6 .7.7 1 1.5 1 2.5V21"/>"#,
        r#"<path d="M9 18.5c-3 1-4.5-.5-5.5-2">"#,
        tf!("rotate": "0 9 18.5", "-24 9 18.5", "14 9 18.5", "0 9 18.5"; "0.6"; r#"keyTimes="0;0.35;0.7;1""#),
        "</path>",
    ],
);
glyph!(
    /// Write to the author: an envelope. Its flap flips open over the top edge and shuts again.
    /// The flip is a scale about that edge: the outer group moves the edge to the origin and back.
    MAIL, "mail",
    cut: [
        r#"<rect x="3" y="5" width="18" height="14"/>"#,
        r#"<g transform="translate(0 5)"><g>"#,
        tf!("scale": "1 1", "1 -0.8", "1 1"; "0.6"),
        r#"<path d="M3 0L12 7.5L21 0"/></g></g>"#,
    ],
    round: [
        r#"<rect x="3" y="5" width="18" height="14" rx="2"/>"#,
        r#"<g transform="translate(0 5)"><g>"#,
        tf!("scale": "1 1", "1 -0.8", "1 1"; "0.6"),
        r#"<path d="M3.5 1.5L12 8L20.5 1.5"/></g></g>"#,
    ],
);

/// Every icon, in the order of the design board.
pub static ALL: [&Glyph; 19] = [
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
    &GITHUB,
    &MAIL,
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

    /// The pixels an icon covers at each size the app draws icons at, on a 1x and a 2x screen.
    fn pixels(icon: &Icon) -> Vec<Vec<u8>> {
        [18, 20, 22, 36, 40, 44].map(|px| rune::text::icon_coverage(icon, px)).to_vec()
    }

    #[test]
    fn every_move_starts_from_the_icon_at_rest() {
        for glyph in ALL {
            for style in IconStyle::ALL {
                let (rest, moving) = (glyph.of(style), glyph.moving(style));
                assert!(!rest.body.contains("<animate") && moving.body.contains("<animate"), "{}", rest.name);
                assert!(pixels(rest).iter().all(|p| p.iter().any(|v| *v > 0)), "{} draws something", rest.name);
                // A moving icon's coverage is its first frame.
                assert!(pixels(rest) == pixels(moving), "{} starts its move somewhere else", rest.name);
            }
        }
    }

    #[test]
    fn no_move_outlasts_the_time_allowed_for_it() {
        let seconds = |body: &str, attr: &str| -> Vec<f64> {
            body.split(attr).skip(1).map(|rest| rest.split_once("s\"").unwrap().0.parse().unwrap()).collect()
        };
        for glyph in ALL {
            for body in IconStyle::ALL.map(|style| glyph.moving(style).body) {
                let latest_start = seconds(body, "begin=\"").into_iter().fold(0.0, f64::max);
                let longest = seconds(body, "dur=\"").into_iter().fold(0.0, f64::max);
                assert!(latest_start + longest <= MOVE_SECONDS, "{body}");
            }
        }
    }

    #[test]
    fn every_drawing_fits_the_24_unit_square_and_closes_its_groups() {
        for glyph in ALL {
            for icon in IconStyle::ALL.map(|style| glyph.of(style)) {
                assert_eq!(icon.view_box(), Some([0.0, 0.0, 24.0, 24.0]), "{}", icon.name);
                assert_eq!(
                    icon.body.matches("<g ").count() + icon.body.matches("<g>").count(),
                    icon.body.matches("</g>").count(),
                    "{}",
                    icon.name
                );
            }
        }
    }
}
