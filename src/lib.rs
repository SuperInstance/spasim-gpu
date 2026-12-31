//! # spasim-gpu
//!
//! **Digest-defined simulation.** The universe is a frozen spec
//! ([`golden::SPEC_TEXT`]), not any implementation: *any implementation that
//! reproduces the golden digests IS the universe.* This crate packages the
//! three artifacts that make that externally real:
//!
//! 1. **The spec** — `spasim-gpu-spec/v1`: byte-exact SoA state (§2), i64
//!    fixed-point @ 2^16 on a 2^31-fp torus (§3–4), pinned RNG discipline
//!    (§5), 16 action primitives (§6), four-phase tick A→B→C→D (§8), an
//!    observation function (§9), and batch semantics (§10). The packaged
//!    file is content-addressed: [`golden::SPEC_SHA256`] — "same spec?" is
//!    one hash compare, forever.
//! 2. **The CPU reference** — a zero-dependency (std only, no unsafe)
//!    implementation of every spec rule: [`spec`] (constants), [`rng`]
//!    (splitmix64 seeding + xorshift64* stream), [`sim`] ([`Universe`],
//!    [`Batch`], [`run`], [`run_batch`]), [`sha`] (streaming SHA-256),
//!    [`observe`] (E5/E6-lineage frames).
//! 3. **The golden-KAT harness** — 10 known-answer tests
//!    ([`golden::GOLDENS_TEXT`], content-addressed as
//!    [`golden::GOLDENS_SHA256`]) that every conforming implementation must
//!    reproduce bit-exactly: finals, per-universe tapes, batched-vs-singles
//!    identity, re-run determinism.
//!
//! Existence proof that the contract is satisfiable on metal: naive CUDA
//! kernels (`-O3 -arch=sm_110a -std=c++17`, NVIDIA Thor) reproduced all 10
//! KATs bit-exactly in spike lane S2 — see the README; GPU kernels are a
//! later release, 0.1.0 is spec + reference + KATs.
//!
//! Layout mirrors the spec sections: `spec` (§3, §4, §6, §7), `rng` (§5),
//! `sim` (§2, §7, §8, §10), `sha` (§2), `observe` (§9), `golden` (§11).
//!
//! # Quickstart
//!
//! Reproduce a golden final digest (KAT 01, the smoke shape) from the
//! reference:
//!
//! ```
//! use spasim_gpu::{run, sha::hex};
//!
//! let (per_tick, final_d, tape_d) = run(0xC0FF_EE01, 0, 0, 64, 100);
//! assert_eq!(per_tick.len(), 101); // D_0 .. D_100, every tick witnessed
//! assert_eq!(
//!     hex(&final_d),
//!     "aa3291667b6d73702491284a5b16ab8707ca4761cb26667ca20224357ebeb530"
//! );
//! assert_eq!(
//!     hex(&tape_d),
//!     "05dd6f341303f4d82203aa4a75c24c6a146eea47c6da9f659b4f7709880d7e7b"
//! );
//! ```
//!
//! Batch semantics (spec §10): U universes from one scenario seed step
//! independently — per-universe digests are invariant under U (KAT 03):
//!
//! ```
//! use spasim_gpu::{run, run_batch, sha::hex};
//!
//! let batched = run_batch(0xC0FF_EE03, 0, 64, 8, 100);
//! let (single_final, single_tape) = {
//!     let (_d, f, r) = run(0xC0FF_EE03, 0, 0, 64, 100);
//!     (f, r)
//! };
//! assert_eq!(batched[0].0, single_final); // batched ≡ singles, per universe
//! assert_eq!(batched[0].1, single_tape);
//! assert_eq!(
//!     hex(&batched[7].0),
//!     "e07b1be5aee6618544ae2d93d747199231cea9819dda8a31b8ec7caea0cbaf9c"
//! );
//! ```
//!
//! The CLI mirror of both (`spasim-gpu-ref run --kat 1`, `verify`, `spec`)
//! ships with this crate; `verify` is the whole gate in one exit code.
#![forbid(unsafe_code)]
#![deny(rust_2018_idioms)]
#![warn(missing_docs)]

pub mod golden;
pub mod observe;
pub mod rng;
pub mod sha;
pub mod sim;
pub mod spec;

pub use observe::observe_records;
pub use rng::Rng;
pub use sha::{hex, sha256, Sha256};
pub use sim::{run, run_batch, Batch, Universe};
