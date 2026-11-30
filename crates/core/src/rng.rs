//! A small seedable PRNG (xoshiro256** seeded through SplitMix64) and UUID v7 formatting.
//!
//! The engine needs randomness only to pick words, so a dependency-free generator keeps the
//! crate portable to wasm (no `getrandom` backend to configure) and makes a test reproducible
//! from its seed, which is what a shared daily challenge needs later.

/// xoshiro256**: fast, well distributed, and tiny. Not cryptographic.
#[derive(Clone, Debug)]
pub struct Rng {
    s: [u64; 4],
}

impl Rng {
    /// A generator whose whole sequence is determined by `seed`.
    pub fn new(seed: u64) -> Self {
        // SplitMix64 spreads a small or zero seed over the full state, as the xoshiro authors advise.
        let mut z = seed;
        let mut next = || {
            z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut x = z;
            x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            x ^ (x >> 31)
        };
        Rng { s: [next(), next(), next(), next()] }
    }

    pub fn next_u64(&mut self) -> u64 {
        let result = self.s[1].wrapping_mul(5).rotate_left(7).wrapping_mul(9);
        let t = self.s[1] << 17;
        self.s[2] ^= self.s[0];
        self.s[3] ^= self.s[1];
        self.s[1] ^= self.s[2];
        self.s[0] ^= self.s[3];
        self.s[2] ^= t;
        self.s[3] = self.s[3].rotate_left(45);
        result
    }

    /// A uniform index in `0..n`. `n` must be above zero.
    pub fn below(&mut self, n: usize) -> usize {
        assert!(n > 0, "Rng::below needs a non-empty range");
        // Lemire's multiply-shift, with rejection so every index is exactly equally likely.
        let n = n as u64;
        let threshold = n.wrapping_neg() % n;
        loop {
            let m = (self.next_u64() as u128) * (n as u128);
            if (m as u64) >= threshold {
                return (m >> 64) as usize;
            }
        }
    }

    /// A uniform float in `[0, 1)`.
    pub fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// True with probability `p`.
    pub fn chance(&mut self, p: f64) -> bool {
        self.unit() < p
    }
}

/// A UUID v7 (RFC 9562): 48 bits of Unix milliseconds, then random bits, so ids sort by
/// creation time. Results carry one from day one so a sync backend can merge histories from
/// several devices without renumbering anything.
pub fn uuid_v7(unix_ms: u64, rng: &mut Rng) -> String {
    let rand_a = rng.next_u64() & 0x0FFF;
    let rand_b = rng.next_u64() & 0x3FFF_FFFF_FFFF_FFFF;
    let hi = ((unix_ms & 0xFFFF_FFFF_FFFF) << 16) | 0x7000 | rand_a;
    let lo = 0x8000_0000_0000_0000 | rand_b;
    format!(
        "{:08x}-{:04x}-{:04x}-{:04x}-{:012x}",
        (hi >> 32) as u32,
        (hi >> 16) as u16,
        hi as u16,
        (lo >> 48) as u16,
        lo & 0xFFFF_FFFF_FFFF
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_seed_gives_the_same_sequence() {
        let (mut a, mut b) = (Rng::new(42), Rng::new(42));
        for _ in 0..100 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
        assert_ne!(Rng::new(1).next_u64(), Rng::new(2).next_u64());
    }

    #[test]
    fn below_stays_in_range_and_reaches_every_index() {
        let mut rng = Rng::new(7);
        let mut seen = [false; 5];
        for _ in 0..500 {
            seen[rng.below(5)] = true;
        }
        assert!(seen.iter().all(|s| *s));
    }

    #[test]
    fn unit_is_in_the_half_open_interval() {
        let mut rng = Rng::new(3);
        for _ in 0..1000 {
            let u = rng.unit();
            assert!((0.0..1.0).contains(&u));
        }
    }

    #[test]
    fn uuid_v7_has_the_version_variant_and_timestamp() {
        let mut rng = Rng::new(9);
        let id = uuid_v7(0x0123_4567_89AB, &mut rng);
        assert_eq!(id.len(), 36);
        assert!(id.starts_with("01234567-89ab-7"), "{id}");
        let variant = id.as_bytes()[19] as char;
        assert!(matches!(variant, '8' | '9' | 'a' | 'b'), "{id}");
    }

    #[test]
    fn uuid_v7_sorts_by_time() {
        let mut rng = Rng::new(1);
        let earlier = uuid_v7(1_000, &mut rng);
        let later = uuid_v7(2_000, &mut rng);
        assert!(earlier < later);
    }
}
