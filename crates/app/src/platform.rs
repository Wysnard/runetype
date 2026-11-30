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
