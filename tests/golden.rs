//! Gate: the frozen golden file must be reproduced exactly by the reference
//! (spike S1 gate 1/2 ported). Per KAT: finals + per-universe tapes match
//! the golden hex bit-for-bit; batched-vs-singles identity holds per
//! universe (spec §10 — KATs 03/04/10 carry 8/64/8 of these); a second full
//! run is byte-identical (determinism); and for the single path the tape
//! equals a one-shot sha256 over the concatenated per-tick digests
//! (streaming-vs-one-shot on the real witness workload, spec §2).

use spasim_gpu::golden::{parse_kats, GOLDENS_TEXT};
use spasim_gpu::sha::{hex, sha256};
use spasim_gpu::sim::{run, run_batch};
use spasim_gpu::spec::SPEC_VERSION;

#[test]
fn golden_digests_reproduce() {
    let kats = parse_kats(GOLDENS_TEXT);
    assert!(GOLDENS_TEXT.contains(&format!("\"spec_version\": \"{SPEC_VERSION}\"")));
    for k in &kats {
        assert_eq!(
            k.per_universe_final.len(),
            k.u,
            "{}: per-universe finals",
            k.name
        );
        assert_eq!(
            k.per_universe_run.len(),
            k.u,
            "{}: per-universe tapes",
            k.name
        );
        if k.batched {
            let got = run_batch(k.seed, k.mode, k.n, k.u, k.ticks);
            for (i, g) in got.iter().enumerate() {
                assert_eq!(hex(&g.0), k.per_universe_final[i], "{}: u{i} final", k.name);
                assert_eq!(hex(&g.1), k.per_universe_run[i], "{}: u{i} tape", k.name);
                // Batched-vs-singles identity (spec §10), both digests.
                let (_d, f, r) = run(k.seed, i as u64, k.mode, k.n, k.ticks);
                assert_eq!(f, g.0, "{}: u{i} batch-vs-single final", k.name);
                assert_eq!(r, g.1, "{}: u{i} batch-vs-single tape", k.name);
            }
        } else {
            let (_d, f, r) = run(k.seed, 0, k.mode, k.n, k.ticks);
            assert_eq!(hex(&f), k.final_digest, "{}: final", k.name);
            assert_eq!(hex(&r), k.run_digest, "{}: tape", k.name);
        }
        assert_eq!(
            k.per_universe_final[0], k.final_digest,
            "{}: entry final = u0",
            k.name
        );
        assert_eq!(
            k.per_universe_run[0], k.run_digest,
            "{}: entry tape = u0",
            k.name
        );
    }
}

#[test]
fn determinism_double_run() {
    // Every KAT shape run twice must be bit-identical, single and batched.
    for k in parse_kats(GOLDENS_TEXT) {
        let a = if k.batched {
            run_batch(k.seed, k.mode, k.n, k.u, k.ticks)
        } else {
            run_batch(k.seed, k.mode, k.n, 1, k.ticks)
        };
        let b = if k.batched {
            run_batch(k.seed, k.mode, k.n, k.u, k.ticks)
        } else {
            run_batch(k.seed, k.mode, k.n, 1, k.ticks)
        };
        assert_eq!(a, b, "{}: re-run diverges", k.name);
    }
}

#[test]
fn per_tick_digest_chain_matches_tape() {
    // run() streams the tape (Sha256::update per D_t) and stores the digests
    // independently: a one-shot sha256 over D_0||..||D_T must equal it, and
    // D_T must equal the returned final. U=1 shapes only (per-universe tapes
    // of batch KATs are covered by golden_digests_reproduce).
    for k in parse_kats(GOLDENS_TEXT).iter().filter(|k| !k.batched) {
        let (digests, final_d, tape) = run(k.seed, 0, k.mode, k.n, k.ticks);
        assert_eq!(digests.len(), k.ticks as usize + 1, "{}: D_0..D_T", k.name);
        assert_eq!(
            *digests.last().unwrap(),
            final_d,
            "{}: D_T == final",
            k.name
        );
        let mut cat = Vec::with_capacity(32 * digests.len());
        for d in &digests {
            cat.extend_from_slice(d);
        }
        assert_eq!(
            sha256(&cat),
            tape,
            "{}: one-shot chain == streaming tape",
            k.name
        );
    }
}

#[test]
fn genesis_digests_stable_across_constructs() {
    // D_0 identity: init must be reproducible independently (design §5 S1).
    for (seed, mode, n) in [(1u64, 0u8, 64usize), (7, 1, 512), (9, 2, 33)] {
        let a = spasim_gpu::Universe::new(seed, 3, mode, n).state_digest();
        let b = spasim_gpu::Universe::new(seed, 3, mode, n).state_digest();
        assert_eq!(a, b);
    }
}
