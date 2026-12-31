//! Deterministic randomness, per spasim-gpu-spec/v1 §5.
//!
//! xorshift64* ported WITH ATTRIBUTION from perspect 0.2 `src/rng.rs`
//! (published, <https://github.com/SuperInstance/perspect>); splitmix64
//! seeding follows the spasim 0.5.0 `rng.rs::Rng::new` decorrelation
//! convention.

use crate::spec::GOLDEN;

/// One splitmix64 output at counter `k` (wrapping u64 arithmetic).
pub fn smix(k: u64) -> u64 {
    let mut z = k.wrapping_add(GOLDEN);
    z ^= z >> 30;
    z = z.wrapping_mul(0xBF58476D1CE4E5B9);
    z ^= z >> 27;
    z = z.wrapping_mul(0x94D049BB133111EB);
    z ^= z >> 31;
    z
}

/// The per-universe xorshift64* generator (perspect's published form).
#[derive(Clone, Debug)]
pub struct Rng {
    state: u64,
}

impl Rng {
    /// A generator; zero state replaced by GOLDEN (perspect rule).
    pub fn new(seed: u64) -> Rng {
        let state = if seed == 0 { GOLDEN } else { seed };
        Rng { state }
    }

    /// The universe-u generator for scenario seed `seed` (spec §5).
    pub fn for_universe(seed: u64, u: u64) -> Rng {
        Rng::new(smix(seed.wrapping_add(u.wrapping_mul(GOLDEN))))
    }

    /// The next 64 random bits.
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic_and_seed_decorrelated() {
        let a: Vec<u64> = (0..4)
            .map(|_| Rng::for_universe(42, 0).next_u64())
            .collect();
        let mut r = Rng::for_universe(42, 0);
        let b: Vec<u64> = (0..4).map(|_| r.next_u64()).collect();
        assert_eq!(a[0], b[0]);
        assert_ne!(
            Rng::for_universe(1, 0).next_u64(),
            Rng::for_universe(2, 0).next_u64()
        );
        assert_ne!(
            Rng::for_universe(7, 0).next_u64(),
            Rng::for_universe(7, 1).next_u64()
        );
    }

    #[test]
    fn zero_seed_not_degenerate() {
        let mut r = Rng::new(0);
        assert_ne!(r.next_u64(), 0);
    }
}
