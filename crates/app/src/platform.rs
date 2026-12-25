//! The few things that differ between desktop and the browser and aren't Rune's business:
//! the wall clock and a source of seeds.

/// Unix milliseconds (UTC), for result timestamps. Rune's clock reads `Date.now()` in a
/// browser, where the standard library's `SystemTime` panics.
pub fn unix_ms() -> u64 {
    rune::time::system_now().duration_since(rune::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

/// A seed for the word generator: unpredictable enough that two launches don't get the same
/// words, with no need to be secret.
pub fn seed() -> u64 {
    #[cfg(target_arch = "wasm32")]
    let entropy = (js_sys::Math::random() * 9_007_199_254_740_992.0) as u64;
    #[cfg(not(target_arch = "wasm32"))]
    let entropy = {
        use std::hash::{BuildHasher, Hasher};
        // `RandomState` is seeded by the OS once per process: free entropy without a dependency.
        let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
        hasher.write_u64(std::process::id().into());
        hasher.finish()
    };
    let nanos = rune::time::system_now().duration_since(rune::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64);
    entropy ^ nanos.rotate_left(17)
}

/// The page's query string as the browser has it (`?mode=time-30`), or empty: on the desktop
/// there is no address.
pub fn location_query() -> String {
    #[cfg(target_arch = "wasm32")]
    {
        web_sys::window().and_then(|w| w.location().search().ok()).unwrap_or_default()
    }
    #[cfg(not(target_arch = "wasm32"))]
    String::new()
}

/// Changes the address bar's query to `query` (with its `?`, or empty for a bare address) without
/// loading anything: a new history entry when `push` (so Back returns to the page as it was),
/// otherwise the current entry rewritten. The path and any `#fragment` stay as they are.
/// Returns false when the browser refused (a sandboxed frame, or too many changes in a short
/// time); on the desktop there is nothing to change, and it returns true.
pub fn write_link(query: &str, push: bool) -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        let Some(window) = web_sys::window() else { return false };
        let location = window.location();
        let (Ok(path), Ok(history)) = (location.pathname(), window.history()) else { return false };
        let url = format!("{path}{query}{}", location.hash().unwrap_or_default());
        let written = if push {
            history.push_state_with_url(&wasm_bindgen::JsValue::NULL, "", Some(&url))
        } else {
            history.replace_state_with_url(&wasm_bindgen::JsValue::NULL, "", Some(&url))
        };
        written.is_ok()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = (query, push);
        true
    }
}

/// Calls `go` with the new query string whenever the browser moves through its history (Back or
/// Forward) to another address of this page. Never on the desktop.
pub fn on_navigate(go: impl Fn(String) + 'static) {
    #[cfg(target_arch = "wasm32")]
    {
        use wasm_bindgen::JsCast;
        let Some(window) = web_sys::window() else { return };
        let listener = wasm_bindgen::closure::Closure::<dyn FnMut(web_sys::Event)>::new(move |_| {
            if let Some(query) = web_sys::window().and_then(|w| w.location().search().ok()) {
                go(query);
            }
        });
        let _ = window.add_event_listener_with_callback("popstate", listener.as_ref().unchecked_ref());
        // The page keeps it for as long as it lives.
        listener.forget();
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = go;
}

/// Calls `changed` whenever the browser reports the Caps Lock key itself: pressed, released, or
/// both, as browsers and systems differ. Never on the desktop, where
/// `input::on_window_event` hears it.
pub fn on_caps_lock(changed: impl Fn() + 'static) {
    #[cfg(target_arch = "wasm32")]
    {
        use wasm_bindgen::JsCast;
        let Some(window) = web_sys::window() else { return };
        let listener = wasm_bindgen::closure::Closure::<dyn FnMut(web_sys::Event)>::new(move |event: web_sys::Event| {
            // Autofill sends key events that are no `KeyboardEvent`, so ask rather than assume.
            if event.dyn_ref::<web_sys::KeyboardEvent>().is_some_and(|key| key.key() == "CapsLock") {
                changed();
            }
        });
        for name in ["keydown", "keyup"] {
            let _ = window.add_event_listener_with_callback(name, listener.as_ref().unchecked_ref());
        }
        // The page keeps it for as long as it lives.
        listener.forget();
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = changed;
}

/// Tells the browser page that the first frame is on screen, so its loading overlay can fade out.
/// Does nothing on the desktop.
pub fn ready() {
    #[cfg(target_arch = "wasm32")]
    if let Some(window) = web_sys::window()
        && let Ok(event) = web_sys::Event::new("typhra:ready")
    {
        let _ = window.dispatch_event(&event);
    }
}
