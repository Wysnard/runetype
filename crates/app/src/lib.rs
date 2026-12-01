//! Typhra: a minimalist typing-practice app built with the Rune GPU UI framework.
//!
//! This crate is the thin UI layer: views, theming and input wiring. The engine, the stats
//! and the word lists live in `typhra-core`, and persistence in `typhra-storage`.
//! The same code is the desktop app (`main.rs`) and the browser app (the `cdylib`, started
//! by [`start`] through `wasm-bindgen`).

#![forbid(unsafe_code)]

pub mod demo;
pub mod export;
pub mod fonts;
pub mod fx;
pub mod gfx;
pub mod icons;
pub mod input;
pub mod palette;
pub mod platform;
pub mod replay;
pub mod sound;
pub mod state;
pub mod theme;
pub mod ui;
pub mod view;

use rune::{App, AppSpec};

pub use state::State;

/// The window's size at launch, in points.
pub const WINDOW: (f32, f32) = (1100.0, 720.0);

/// A named starting state: `--scene NAME` applies the function to the initial state.
type Scene = (&'static str, fn(&mut State));

/// Scenes for headless snapshots and the playground: each adjusts the initial state.
/// `cargo run -p typhra -- --list-scenes` lists them.
const SCENES: &[Scene] = &[
    ("typing", |s| {
        demo::play(s, demo::Typist::new(72.0), Some(6.0));
        s.chrome_hidden = true;
    }),
    // Tab pressed mid-test: the restart button comes up, focused.
    ("restart-focus", |s| {
        demo::play(s, demo::Typist::new(72.0), Some(6.0));
        s.chrome_hidden = true;
        s.tab_armed = true;
        s.has_focus = true;
    }),
    ("results", |s| demo::finish(s, demo::Typist::new(74.0))),
    ("results-best", |s| {
        demo::finish(s, demo::Typist::new(60.0));
        s.new_test();
        demo::finish(s, demo::Typist::flawless(86.0));
    }),
    ("stats", |s| {
        demo::seed_history(s, 24);
        s.go(state::Screen::Stats);
    }),
    ("settings", |s| s.go(state::Screen::Settings)),
    // A fixed sentence for `--script crates/app/scripts/session.json` to type.
    ("scripted", |s| {
        s.update_settings(|x| {
            x.set_mode(typhra_core::Mode::Custom);
            x.custom_text = "the quick brown fox jumps over the lazy dog".into();
        })
    }),
    ("keyboard", |s| s.update_settings(|x| x.show_keyboard = true)),
    ("paper", |s| s.update_settings(|x| x.theme = "paper".into())),
    // The showcase at its loudest: the caret is a lamp (`rune-light`) on the Rune theme.
    ("lamp", |s| {
        s.update_settings(|x| {
            x.theme = "rune".into();
            x.effects = typhra_core::EffectsLevel::Unhinged;
        });
        demo::play(s, demo::Typist::flawless(80.0), Some(4.0));
        s.chrome_hidden = true;
    }),
    // Glass at full effects: a mesh-gradient page behind a frosted mode bar.
    ("glass", |s| {
        s.update_settings(|x| {
            x.theme = "glass".into();
            x.effects = typhra_core::EffectsLevel::Full;
        })
    }),
    // A new personal best at full effects: the sparkle burst around the number.
    ("gold", |s| {
        s.update_settings(|x| x.effects = typhra_core::EffectsLevel::Full);
        demo::finish(s, demo::Typist::new(60.0));
        s.new_test();
        demo::finish(s, demo::Typist::flawless(86.0));
    }),
    ("rune", |s| {
        s.update_settings(|x| {
            x.theme = "rune".into();
            x.effects = typhra_core::EffectsLevel::Full;
        });
        demo::play(s, demo::Typist::flawless(95.0), Some(5.0));
        s.chrome_hidden = true;
    }),
];

fn init() -> State {
    // A headless run (`--snap`, `--script`, `--video`) must be reproducible and must leave
    // the user's saved results alone.
    if rune::tooling::headless_run().is_none() {
        return State::load();
    }
    match export::job_from_env() {
        // This process is the headless copy the app started to render a replay to video.
        Some(job) => State::for_export(job),
        None => State::ephemeral(7),
    }
}

/// The app as Rune sees it. Tests build their own headless runtime from this.
pub fn spec() -> AppSpec<State> {
    AppSpec {
        min_size: Some((640.0, 480.0)),
        scenes: SCENES,
        families: fonts::LAUNCH_FAMILIES,
        poll: Some(input::poll),
        on_key: Some(input::on_key),
        ..AppSpec::new("Typhra", WINDOW, init, view::view)
    }
}

/// The app with its options applied, ready to run or to drive headless.
pub fn app() -> App<State> {
    // The bundled font must be registered before the first text is laid out.
    fonts::register();
    App::new(spec()).compositor(gfx::Gfx::default())
}

/// Runs the app: opens the window on desktop, mounts on the page's canvas in a browser.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen(start))]
pub fn start() {
    // The Dock, taskbar and window icon; a browser takes its icon from the page. macOS draws
    // Dock icons with a clear margin, so it gets its own drawing (scripts/icons.sh makes both).
    #[cfg(not(target_arch = "wasm32"))]
    {
        #[cfg(target_os = "macos")]
        let icon: &[u8] = include_bytes!("../../../assets/icon/icon-macos.png");
        #[cfg(not(target_os = "macos"))]
        let icon: &[u8] = include_bytes!("../../../assets/icon/icon.png");
        if let Err(e) = rune::set_app_icon(icon) {
            eprintln!("typhra: the app icon was not set: {e}");
        }
    }
    app().run();
}
