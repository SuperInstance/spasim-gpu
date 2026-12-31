# Changelog

All notable changes to `spasim-gpu` are documented here. The format follows
Keep a Changelog; the project uses Semantic Versioning. The SPEC itself is
versioned separately (`spasim-gpu-spec/v1`) and is content-addressed by
`SPEC_SHA256` — a release that carries the same spec hash ships the same
universe, whatever else changed.

## 0.1.0 — 2026-12-31

First public release: the frozen spec, the CPU reference implementation, and
the golden-KAT harness packaged so the digest-defined arena is externally
real. GPU kernels are NOT in this release (see README roadmap); 0.1.0 is
spec + reference + KATs — the contract any future implementation signs up to.

### Added

- `docs/SPEC-v1.md` — `spasim-gpu-spec/v1` verbatim from the frozen spike
  file (provenance header added; body byte-identical), content-addressed as
  `golden::SPEC_SHA256`.
- `tests/golden/golden-digests.json` — the 10 golden KATs verbatim
  (`spasim-gpu-s1` spike output; embedded in the crate, cross-checked against
  the spec-version string and content-addressed as `golden::GOLDENS_SHA256`).
- Library (std-only, zero deps, `forbid(unsafe_code)`): `spec` (frozen
  constants), `rng` (splitmix64 seeding + xorshift64* stream, ported with
  attribution from perspect 0.2), `sha` (streaming SHA-256, KAT-verified,
  fleet lineage via nvfp4-codec), `sim` (`Universe`/`Batch`, `run`,
  `run_batch`), `observe` (E5/E6-lineage `TimestampedRecord`-identical f64
  frames), `golden` (embedded artifacts + KAT parser).
- Test suite = the KAT gate: `tests/golden.rs` (all 10 golden digests
  reproduce: finals, tapes, per-universe, batched-vs-singles identity, re-run
  determinism, per-tick digest chain vs streaming tape), `tests/independent.rs`
  (independent phase-B reimplementation from spec text alone — the
  spec-implementability proof), `tests/spec_integrity.rs` (published content
  addresses match the packaged files), sha256 KATs and streaming-boundary
  battery (unit), RNG seeding/decorrelation (unit), doctests (quickstart).
- CLI `spasim-gpu-ref`: `run --kat N | run --params U/N/T --seed S [--mode M]`,
  `verify`, `spec`. `RESULT key=value` lines; exit 0 success, 1 digest
  mismatch/verify failure, 2 usage error.
- README with the arena positioning: digest-defined simulation, the S2
  metal-identity existence proof (10/10 bit-exact on sm_110a + the RNG
  stream-position hazard exhibit), arena lifecycle (gate → rank → certify),
  prior-art deltas, lineage, roadmap.
