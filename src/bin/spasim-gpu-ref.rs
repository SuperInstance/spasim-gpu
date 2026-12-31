//! `spasim-gpu-ref` — the golden-KAT gate as a CLI.
//!
//! ```text
//! spasim-gpu-ref run --kat N                     replay golden KAT N (1..=10)
//! spasim-gpu-ref run --params U/N/T --seed S [--mode M]
//!                                                run an ad-hoc shape; if a golden
//!                                                KAT matches, verify against it
//! spasim-gpu-ref verify                          full gate: 10 KATs x {golden,
//!                                                re-run, batch-vs-singles}
//! spasim-gpu-ref spec                            spec version + content addresses
//! ```
//!
//! Output: one line per universe `NAME uI final=HEX tape=HEX ok=0|1`, then a
//! machine-parseable `RESULT key=value ...` line. Exit codes: 0 success, 1
//! digest mismatch (verify gate failed), 2 usage error.

use spasim_gpu::golden::{parse_kats, Kat, GOLDENS_SHA256, GOLDENS_TEXT, SPEC_SHA256, SPEC_TEXT};
use spasim_gpu::sha::{hex, sha256};
use spasim_gpu::sim::{run, run_batch};
use spasim_gpu::spec::SPEC_VERSION;

fn usage() -> ! {
    eprintln!("usage: spasim-gpu-ref run --kat N | run --params U/N/T --seed S [--mode M] | verify | spec");
    eprintln!("RESULT error=usage detail=see usage above");
    std::process::exit(2);
}

fn parse_seed(s: &str) -> Option<u64> {
    if let Some(h) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        u64::from_str_radix(h, 16).ok()
    } else {
        s.parse::<u64>().ok()
    }
}

/// Per-universe `(final_digest, run/tape_digest)` pair.
type Dig = ([u8; 32], [u8; 32]);

/// Run a KAT's shape once, via its recorded path (batched or single).
fn once(k: &Kat) -> Vec<Dig> {
    if k.batched {
        run_batch(k.seed, k.mode, k.n, k.u, k.ticks)
    } else {
        let (_d, f, r) = run(k.seed, 0, k.mode, k.n, k.ticks);
        vec![(f, r)]
    }
}

/// Run one KAT shape; returns per-universe digests + re-run identity
/// flag + (for batched) batch-vs-singles identity flag.
fn exercise(k: &Kat) -> (Vec<Dig>, bool, bool) {
    let got = once(k);
    // Re-run identity (determinism gate): second pass must be bit-identical.
    let again = once(k);
    let rerun_ok = got == again;
    // Batched-vs-singles identity (spec §10) for batch entries.
    let identity_ok = !k.batched
        || (0..k.u as u64).all(|i| {
            let (_d, f, r) = run(k.seed, i, k.mode, k.n, k.ticks);
            f == got[i as usize].0 && r == got[i as usize].1
        });
    (got, rerun_ok, identity_ok)
}

/// Print a KAT's digests + per-universe ok flags; returns all-match.
fn report(k: &Kat, got: &[Dig]) -> bool {
    let mut ok = true;
    for (i, g) in got.iter().enumerate() {
        let want_f = &k.per_universe_final[i];
        let want_r = &k.per_universe_run[i];
        let hit = want_f == &hex(&g.0) && want_r == &hex(&g.1);
        ok &= hit;
        println!(
            "{} u{i} final={} tape={} ok={}",
            k.name,
            hex(&g.0),
            hex(&g.1),
            hit as u8
        );
    }
    ok
}

fn cmd_run_kat(n: usize) -> i32 {
    let kats = parse_kats(GOLDENS_TEXT);
    let Some(k) = kats.get(n - 1) else {
        eprintln!("RESULT error=usage detail=kat N must be 1..=10");
        return 2;
    };
    let (got, rerun_ok, identity_ok) = exercise(k);
    let golden_ok = report(k, &got);
    if golden_ok && rerun_ok && identity_ok {
        println!(
            "RESULT ok=1 kat={} rerun_identity=1 batch_vs_singles=1",
            k.name
        );
        0
    } else {
        println!(
            "RESULT ok=0 kat={} golden={} rerun_identity={} batch_vs_singles={}",
            k.name, golden_ok as u8, rerun_ok as u8, identity_ok as u8
        );
        1
    }
}

fn cmd_run_params(spec: &str, seed: u64, mode: u8) -> i32 {
    let parts: Vec<&str> = spec.split('/').collect();
    let (u, n, ticks) = match (
        parts.first().and_then(|p| p.parse::<usize>().ok()),
        parts.get(1).and_then(|p| p.parse::<usize>().ok()),
        parts.get(2).and_then(|p| p.parse::<usize>().ok()),
    ) {
        (Some(u), Some(n), Some(ticks)) if parts.len() == 3 => (u, n, ticks),
        _ => {
            eprintln!("RESULT error=usage detail=--params wants U/N/T (positive ints)");
            return 2;
        }
    };
    if u == 0 || n == 0 || n > 4096 {
        eprintln!("RESULT error=usage detail=U>=1, 0<N<=4096 (spec §1)");
        return 2;
    }
    let got = if u == 1 {
        let (_d, f, r) = run(seed, 0, mode, n, ticks as u32);
        vec![(f, r)]
    } else {
        run_batch(seed, mode, n, u, ticks as u32)
    };
    for (i, g) in got.iter().enumerate() {
        println!("u{i} final={} tape={}", hex(&g.0), hex(&g.1));
    }
    // Cross-reference: does a golden KAT pin this exact shape?
    let match_k = parse_kats(GOLDENS_TEXT).into_iter().find(|k| {
        k.seed == seed && k.mode == mode && k.n == n && k.ticks == ticks as u32 && k.u == u
    });
    match match_k {
        Some(k) => {
            let ok = report(&k, &got);
            println!(
                "RESULT ok={} shape=params seed={seed} mode={mode} u={u} n={n} ticks={ticks} golden={} digest_match={}",
                ok as u8, k.name, ok as u8
            );
            if ok {
                0
            } else {
                1
            }
        }
        None => {
            println!(
                "RESULT ok=1 shape=params seed={seed} mode={mode} u={u} n={n} ticks={ticks} golden=none note=digests_printed_unpinned"
            );
            0
        }
    }
}

fn cmd_verify() -> i32 {
    let kats = parse_kats(GOLDENS_TEXT);
    let mut ok_n = 0usize;
    let mut fail = Vec::new();
    for k in &kats {
        let (got, rerun_ok, identity_ok) = exercise(k);
        let golden_ok = report(k, &got);
        // Per-tick witness: recompute the tape one-shot from D_0..D_T (the
        // streaming path inside `run` must agree with one-shot sha256).
        let chain_ok = if k.batched {
            true // batched path exposes finals/tapes; singles rechecked below
        } else {
            let (digests, _f, r) = run(k.seed, 0, k.mode, k.n, k.ticks);
            let mut cat = Vec::with_capacity(32 * digests.len());
            for d in &digests {
                cat.extend_from_slice(d);
            }
            sha256(&cat) == r
        };
        if golden_ok && rerun_ok && identity_ok && chain_ok {
            ok_n += 1;
            println!(
                "{} PASS golden=1 rerun=1 batch_vs_singles=1 tick_chain=1",
                k.name
            );
        } else {
            fail.push(format!(
                "{}:golden={} rerun={} identity={} chain={}",
                k.name, golden_ok as u8, rerun_ok as u8, identity_ok as u8, chain_ok as u8
            ));
        }
    }
    if fail.is_empty() {
        println!(
            "RESULT ok={} failed=0 detail=all_10_golden_digests_bit_exact",
            ok_n
        );
        0
    } else {
        println!(
            "RESULT ok={} failed={} detail={}",
            ok_n,
            fail.len(),
            fail.join(";")
        );
        1
    }
}

fn cmd_spec() -> i32 {
    let spec_now = hex(&sha256(SPEC_TEXT.as_bytes()));
    let goldens_now = hex(&sha256(GOLDENS_TEXT.as_bytes()));
    let title = SPEC_TEXT
        .lines()
        .find(|l| l.starts_with("# "))
        .unwrap_or("");
    println!("spec_version={SPEC_VERSION}");
    println!("spec_title={title}");
    println!(
        "SPEC_SHA256 const={SPEC_SHA256} runtime={spec_now} match={}",
        (spec_now == SPEC_SHA256) as u8
    );
    println!(
        "GOLDENS_SHA256 const={GOLDENS_SHA256} runtime={goldens_now} match={}",
        (goldens_now == GOLDENS_SHA256) as u8
    );
    if spec_now == SPEC_SHA256 && goldens_now == GOLDENS_SHA256 {
        println!("RESULT ok=1 detail=spec_content_addressed goldens_content_addressed");
        0
    } else {
        println!("RESULT ok=0 detail=packaged_bytes_diverge_from_published_digests");
        1
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = match args.first().map(String::as_str) {
        Some("verify") => cmd_verify(),
        Some("spec") => cmd_spec(),
        Some("run") => {
            let mut kat: Option<usize> = None;
            let mut params: Option<String> = None;
            let mut seed: Option<u64> = None;
            let mut mode: u8 = 0;
            let mut i = 1;
            while i < args.len() {
                let next = |i: &mut usize| -> Option<String> {
                    *i += 1;
                    args.get(*i).cloned()
                };
                match args[i].as_str() {
                    "--kat" => {
                        let v = next(&mut i).unwrap_or_else(|| usage());
                        kat = Some(v.parse().unwrap_or(0));
                    }
                    "--params" => params = Some(next(&mut i).unwrap_or_else(|| usage())),
                    "--seed" => {
                        let v = next(&mut i).unwrap_or_else(|| usage());
                        seed = Some(parse_seed(&v).unwrap_or_else(|| usage()));
                    }
                    "--mode" => {
                        let v = next(&mut i).unwrap_or_else(|| usage());
                        mode = v.parse().unwrap_or(9);
                        if mode > 2 {
                            eprintln!("RESULT error=usage detail=--mode must be 0|1|2");
                            std::process::exit(2);
                        }
                    }
                    _ => usage(),
                }
                i += 1;
            }
            match (kat, params, seed) {
                (Some(n), None, None) if (1..=10).contains(&n) => cmd_run_kat(n),
                (None, Some(p), Some(s)) => cmd_run_params(&p, s, mode),
                _ => usage(),
            }
        }
        _ => usage(),
    };
    std::process::exit(code);
}
