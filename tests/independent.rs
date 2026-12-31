//! Spec-implementability proof (spike S1 gate 4/G5, ported): a SECOND,
//! independent implementation of ONE phase — phase B, integrate — written
//! from the text of `docs/SPEC-v1.md` §6 + §8.2 alone (this file's logic was
//! derived from the spec document, not from src/sim.rs `phase_b`; it
//! deliberately re-spells constants as bare numbers from the §3/§4 tables
//! and uses the §8.5 pinned floor-shift form instead of native `>>`).
//!
//! The test runs a reference universe and a harness universe whose phase B
//! is this function; every per-tick state digest must match. This is the
//! crate's most unusual test: it demonstrates the spec can carry a second
//! implementation to bit-identity — the exact property the digest gate
//! depends on.

use spasim_gpu::sim::Universe;

/// Pinned floor ASR (spec §8.5): floor(v / 2^k), written per the portable
/// form mandated for conforming kernels.
fn asr_floor(v: i64, k: u32) -> i64 {
    if v >= 0 {
        v >> k
    } else {
        !((!v) >> k)
    }
}

/// Phase B from the spec text (intent effects §6, clamp/move §8.2 B2–B3).
/// Intents 5..8 are neighbor-dependent and deferred to phase C (spec §8.2).
fn integrate_from_spec(u: &mut Universe) {
    let thrust: i64 = 262144; // THRUST = 1<<18 (spec §4)
    let vmax: i64 = 16777216; // VMAX = 1<<24
    let xmask: i64 = 2147483647; // (1<<31)-1
    let hmax: i64 = 1000; // HMAX
    for e in 0..u.n {
        match u.intent[e] {
            1 => u.vx[e] += thrust,
            2 => u.vx[e] -= thrust,
            3 => u.vy[e] += thrust,
            4 => u.vy[e] -= thrust,
            9 => {
                u.vx[e] <<= 1;
                u.vy[e] <<= 1;
            }
            10 => {
                u.vx[e] = asr_floor(u.vx[e], 1);
                u.vy[e] = asr_floor(u.vy[e], 1);
            }
            11 => {
                let a = u.vx[e];
                let b = u.vy[e];
                u.vx[e] = -b;
                u.vy[e] = a;
            }
            12 => {
                let a = u.vx[e];
                let b = u.vy[e];
                u.vx[e] = b;
                u.vy[e] = -a;
            }
            13 => {
                let h = u.health[e] + 8; // REGEN_H
                u.health[e] = if h > hmax { hmax } else { h };
            }
            14 => {
                if u.energy[e] > 0 {
                    let h = u.health[e] + 4; // FEED_H
                    u.health[e] = if h > hmax { hmax } else { h };
                    u.energy[e] -= 1;
                }
            }
            15 => {
                u.vx[e] = 0;
                u.vy[e] = 0;
            }
            _ => {}
        }
    }
    for e in 0..u.n {
        if u.vx[e] > vmax {
            u.vx[e] = vmax;
        } else if u.vx[e] < -vmax {
            u.vx[e] = -vmax;
        }
        if u.vy[e] > vmax {
            u.vy[e] = vmax;
        } else if u.vy[e] < -vmax {
            u.vy[e] = -vmax;
        }
        u.x[e] = (u.x[e] + u.vx[e]) & xmask;
        u.y[e] = (u.y[e] + u.vy[e]) & xmask;
    }
    u.rebuild_cells(); // B4 is a pure function of x, y (spec §8.2)
}

#[test]
fn asr_floor_identity() {
    // spec §8.5: pinned portable form == native Rust ASR for negatives.
    for v in [
        -1i64,
        -2,
        -3,
        -7,
        -(1 << 24) + 1,
        -(1 << 24),
        (1 << 24),
        0,
        5,
    ] {
        assert_eq!(asr_floor(v, 1), v >> 1, "v={v}");
    }
    for k in 0..8 {
        for v in [-12345i64, -999999, 7777, 0] {
            assert_eq!(asr_floor(v, k), v >> k, "v={v} k={k}");
        }
    }
}

#[test]
fn independent_phase_b_partial_digests_identical() {
    // Three regimes: uniform, cluster, fast (incl. BRAKE/ASR negatives).
    for (seed, mode, n, ticks) in [
        (0xC0FF_EE01u64, 0u8, 64usize, 100u32),
        (0xC0FF_EE07, 1, 512, 200),
        (0xC0FF_EE08, 2, 64, 500),
    ] {
        let mut a = Universe::new(seed, 0, mode, n);
        let mut b = Universe::new(seed, 0, mode, n);
        assert_eq!(a.state_digest(), b.state_digest(), "D_0 mode={mode}");
        for k in 0..ticks {
            a.step();
            // harness path: same phases, THIS integrate
            b.t += 1;
            b.phase_a();
            integrate_from_spec(&mut b);
            b.phase_c();
            b.phase_d();
            assert_eq!(
                a.state_digest(),
                b.state_digest(),
                "partial digest diverges mode={mode} tick={}",
                k + 1
            );
        }
    }
}
