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
pub mod history_table;
pub mod icons;
pub mod input;
pub mod keys;
pub mod palette;
pub mod platform;
pub mod replay;
pub mod route;
pub mod settings_registry;
pub mod sound;
pub mod state;
pub mod theme;
pub mod theme_library;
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
    // The other counters, with live speed on.
    ("counter-corner", |s| {
        s.update_settings(|x| {
            x.counter = typhra_core::Counter::Corner;
            x.show_live_wpm = true;
        });
        demo::play(s, demo::Typist::new(72.0), Some(6.0));
        s.chrome_hidden = true;
    }),
    ("counter-above", |s| {
        s.update_settings(|x| {
            x.counter = typhra_core::Counter::Above;
            x.show_live_wpm = true;
        });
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
    // Caps Lock left on, before a test and during one.
    ("caps-lock", |s| s.caps_warning = true),
    ("caps-lock-typing", |s| {
        demo::play(s, demo::Typist::new(72.0), Some(6.0));
        s.chrome_hidden = true;
        s.caps_warning = true;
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
    // The palette with a theme highlighted: the app shows it before it is chosen.
    ("theme-preview", |s| {
        s.palette_query = rune::TextEdit::new("theme: pa");
        s.overlay = state::Overlay::Palette;
        s.set_preview(Some(state::ThemePreview { id: "paper".into(), font: true }));
    }),
    // The dialog for a time limit of your own, over a words test with every decoration on.
    ("custom-time", |s| {
        s.update_settings(|x| {
            x.set_mode(typhra_core::Mode::Words(25));
            x.punctuation = true;
            x.capitals = true;
            x.numbers = true;
        });
        s.amount_edit = rune::TextEdit::new("1m30s");
        s.overlay = state::Overlay::CustomAmount(state::Amount::Time);
    }),
    // A quote with every decoration chosen: the quote is typed as written, so the toggles are dimmed.
    ("quote", |s| {
        s.update_settings(|x| {
            x.punctuation = true;
            x.capitals = true;
            x.numbers = true;
            x.set_mode(typhra_core::Mode::Quote(typhra_core::QuoteLen::Medium));
        });
        s.new_test();
    }),
    // Glass: a mesh-gradient page behind a frosted mode bar.
    ("glass", |s| s.update_settings(|x| x.theme = "glass".into())),
    // A new personal best on a theme that celebrates big: the sparks around the number.
    ("gold", |s| {
        s.update_settings(|x| x.theme = "rune".into());
        demo::finish(s, demo::Typist::new(60.0));
        s.new_test();
        demo::finish(s, demo::Typist::flawless(86.0));
    }),
    // The showcase mid-test: grain, a glowing typed line, the caret's glow.
    ("rune", |s| {
        s.update_settings(|x| x.theme = "rune".into());
        demo::play(s, demo::Typist::flawless(95.0), Some(5.0));
        s.chrome_hidden = true;
    }),
];

fn init() -> State {
    // A headless run (`--snap`, `--script`, `--video`) must be reproducible and must leave
    // the user's saved results alone.
    if rune::tooling::headless_run().is_none() {
        let mut state = State::load();
        // A shared link says which screen and kind of test to start on.
        state.open_link(&platform::location_query());
        return state;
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
    let app = App::new(spec()).compositor(gfx::Gfx::default());
    #[cfg(not(target_arch = "wasm32"))]
    let app = app.on_window_event(input::on_window_event);
    app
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
    let app = app();
    // On the web, fetch the launch font before the first frame so the home screen never flashes
    // a fallback typeface, and tell the page to fade out its loading overlay once that frame is up.
    #[cfg(target_arch = "wasm32")]
    let app = {
        let mut app = app;
        let store = typhra_storage::Store::open();
        let settings = store.settings();
        let themes = theme_library::ThemeLibrary::load(&store);
        if let Some(url) = fonts::startup_url(fonts::startup_family(&settings, &themes)) {
            app = app.font_url(&url);
        }
        app.on_ready(|_| platform::ready())
    };
    // Back and Forward: the address changed under the app, so go where it now says.
    let handle = app.handle();
    platform::on_navigate(move |query| {
        handle.update(move |state: &mut State, tx| {
            state.open_link(&query);
            if state.moves() {
                tx.animated();
            }
        });
    });
    // Caps Lock pressed on its own draws nothing in a browser: wake `poll` to look at it.
    let handle = app.handle();
    platform::on_caps_lock(move || handle.wake());
    app.run();
}
