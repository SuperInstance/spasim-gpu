//! Published content addresses must match the packaged bytes — the
//! "same spec?" / "same goldens?" one-hash-compare, enforced at test time.

use spasim_gpu::golden::{parse_kats, GOLDENS_SHA256, GOLDENS_TEXT, SPEC_SHA256, SPEC_TEXT};
use spasim_gpu::sha::{hex, sha256};
use spasim_gpu::spec::SPEC_VERSION;

#[test]
fn packaged_spec_hash_matches_const() {
    assert_eq!(hex(&sha256(SPEC_TEXT.as_bytes())), SPEC_SHA256);
}

#[test]
fn packaged_goldens_hash_matches_const() {
    assert_eq!(hex(&sha256(GOLDENS_TEXT.as_bytes())), GOLDENS_SHA256);
}

#[test]
fn spec_declares_the_pinned_version_and_digests() {
    assert_eq!(SPEC_VERSION, "spasim-gpu-spec/v1");
    // Title + version line + magic + every KAT name are in the frozen text.
    assert!(SPEC_TEXT.starts_with("<!-- PROVENANCE"));
    assert!(SPEC_TEXT.contains("# spasim-gpu-spec/v1 — THE MINIMAL DYADIC UNIVERSE (frozen)"));
    assert!(SPEC_TEXT.contains("b\"SSGPU1\""));
    for i in 1..=10 {
        assert!(
            GOLDENS_TEXT.contains(&format!("kat{i:02}_")),
            "kat{i:02} missing from goldens"
        );
    }
}

#[test]
fn golden_kat_shapes_are_frozen() {
    // Names/order/params of the 10 KATs (spike katgen table), so a goldens
    // edit without a version bump cannot pass unnoticed.
    let want = [
        (
            "kat01_smoke",
            0xC0FF_EE01u64,
            0u8,
            64usize,
            100u32,
            1usize,
            false,
        ),
        ("kat02_long", 0xC0FF_EE02, 0, 960, 1_000, 1, false),
        ("kat03_batch8", 0xC0FF_EE03, 0, 64, 100, 8, true),
        ("kat04_batch64", 0xC0FF_EE04, 0, 64, 500, 64, true),
        ("kat05_dense", 0xC0FF_EE05, 0, 2048, 100, 1, false),
        ("kat06_sparse", 0xC0FF_EE06, 0, 4, 1_000, 1, false),
        ("kat07_cluster", 0xC0FF_EE07, 1, 512, 200, 1, false),
        ("kat08_fast", 0xC0FF_EE08, 2, 64, 500, 1, false),
        ("kat09_min", 0xC0FF_EE09, 0, 128, 10, 1, false),
        ("kat10_batch_cluster", 0xC0FF_EE0A, 1, 960, 200, 8, true),
    ];
    let kats = parse_kats(GOLDENS_TEXT);
    for (i, k) in kats.iter().enumerate() {
        let (name, seed, mode, n, ticks, u, batched) = want[i];
        assert_eq!(
            (
                k.name.as_str(),
                k.seed,
                k.mode,
                k.n,
                k.ticks,
                k.u,
                k.batched
            ),
            (name, seed, mode, n, ticks, u, batched),
            "kat{i}"
        );
    }
}
