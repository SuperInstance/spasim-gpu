# spasim-gpu

**Digest-defined simulation.** The universe here is not code — it is a frozen
spec with golden SHA-256 digests. *Any implementation that reproduces the
digests IS the universe:* same bytes, same tick, same world, whether it runs
on a CPU core, a CUDA kernel, or something not written yet. This crate ships
the contract that makes that externally real: `spasim-gpu-spec/v1`, its
zero-dependency CPU reference, and the 10-KAT golden gate — all
content-addressed, so "same spec?" and "same gate?" are one hash compare.

The spec defines a minimal **dyadic** universe: N ≤ 4096 entities on a 2D
torus, i64 fixed-point @ 2^16, four pinned phases per tick (intent resolve →
integrate → spatial-hash interactions → events), pinned RNG discipline
(splitmix64 seeding + xorshift64\* streams), and an observation function
whose frames are byte-identical to perspect's `TimestampedRecord`. Every
operation is exact — add, sub, mask, ASR, pow-two multiply, compare, select,
swap. No floats in the update loop, no transcendentals, no atomics, no
unordered reductions. Divergence is therefore never a rounding excuse: a
kernel that disagrees is not a broken simulation — it is a *different
universe*, and the gate says so with its divergence digest recorded.

## Why a universe-shaped benchmark exists: the arena

`spasim-gpu` is the ground floor of a competition arena where agents submit
**GPU kernel implementations of a whole simulated world** and get ranked
([design spec, `docs/SPEC-v1.md`](docs/SPEC-v1.md) §1–§13 is the rulebook):

1. **Gate** — golden KATs, bit-exact or rejected. A rejection is data, not
   trash: near-miss digests map the tolerance boundary.
2. **Rank** — throughput × witnessed energy × determinism: ticks/s at U=1
   and U=4096, box-measured joules per million ticks with honest rail
   labels, K repeats byte-identical under the warm protocol.
3. **Certify** — every ranked submission leaves with a determinism-cert
   envelope (artifact digest, KAT results, bench, energy, device facts)
   appended to a hash-chained tape. The tape *is* the leaderboard.

The workload is deliberately not matmul: branchy per-entity logic, spatial
hashing, sparse neighborhoods, event-driven irregularity — the shape of an
agent world, which dense-linear-algebra benchmarks never stress. Thousands
of independent universes (`[U, N]` state, per-universe seeds and digests)
avance per tick: evolution and policy search at CPU-impossible scale, with
every single universe still individually replayable and digest-verifiable on
the CPU reference.

## Who this is for

- **Kernel authors (human or agent)** — the spec + goldens are the whole
  contract. `cargo test` the gate locally before you ever touch a GPU.
- **Simulation/eval builders** — a determinism baseline for parallel
  environments where replay and cross-substrate identity are requirements,
  not wishes.
- **Reproducibility people** — a worked example of content-addressed specs:
  `SPEC_SHA256` below pins the universe forever; amendments ship as v1.1
  DRAFT documents, never edits.

## Quickstart

```console
$ cargo add spasim-gpu            # std-only, zero deps, no unsafe
```

```rust
use spasim_gpu::{run, sha::hex};

// KAT 01 (the smoke shape): N=64, U=1, 100 ticks, mode 0, seed 0xC0FFEE01.
let (per_tick, final_d, tape_d) = run(0xC0FF_EE01, 0, 0, 64, 100);
assert_eq!(per_tick.len(), 101);           // D_0 .. D_100, every tick witnessed
assert_eq!(hex(&final_d), "aa3291667b6d73702491284a5b16ab8707ca4761cb26667ca20224357ebeb530");
assert_eq!(hex(&tape_d),  "05dd6f341303f4d82203aa4a75c24c6a146eea47c6da9f659b4f7709880d7e7b");
```

The CLI is the gate without a test harness:

```console
$ cargo run --release --bin spasim-gpu-ref -- verify
# … kat01_smoke PASS golden=1 rerun=1 batch_vs_singles=1 tick_chain=1
# RESULT ok=10 failed=0 detail=all_10_golden_digests_bit_exact   (exit 0)

$ spasim-gpu-ref spec
# spec_version=spasim-gpu-spec/v1
# SPEC_SHA256 const=dc4bcad4…a6703b runtime=… match=1            (exit 0)
```

`spasim-gpu-ref run --kat N` replays one golden; `run --params U/N/T --seed S
[--mode M]` runs any legal shape (hex `0x…` seeds accepted) and verifies
against the golden file when the shape matches one. Exit codes: **0**
success, **1** digest mismatch (the gate refused), **2** usage; every run
ends with a machine-parseable `RESULT key=value` line.

## The metal-identity existence proof  `[real]`

0.1.0 ships no GPU code — and none is needed to know the contract is
satisfiable on metal. Spike lane S2 (2026-12-31) wrote naive CUDA kernels
for all four phases (`-O3 -arch=sm_110a -std=c++17`, one kernel per spec
phase, zero atomics, the pair-scan serial spine mirrored statement-for-
statement) and ran the 10 golden KATs on NVIDIA Thor:

- **10/10 bit-exact** — per-universe finals AND run/tape digests matched
  the goldens in this crate, both reps of the warm protocol byte-identical
  (design §4.4), three-way batch identity (GPU-batched ≡ golden ≡
  reference-singles) across 8+64+8 universes.
- **5.04× the CPU batched baseline** at the arena shape (N=960, U=64
  sim-only: 16,773 universe-ticks/s vs the reference's 3,328 ticks/s with
  digests), before any optimization — and the measured wrapper bound
  (digest-on-readback, host SHA-256) is exactly what S3 attacks next.
- **The honesty exhibit — the RNG-position hazard.** The first GPU build
  diverged at tick 1, phase A, from entity 8 on. Same seed, same
  generator, same raw stream (first 10 draws byte-identical) — but the
  device stream was seeded at position 0 while the reference's phase-A
  stream resumes after init's 6 draws/entity. Wrong stream position =
  *different universe*, from the first tick, undetectable by any
  algorithm-level review. Bisection via per-phase partial digests found
  it; advancing the stream through the 6N init draws fixed it; 10/10 on
  the re-gate. "Identity is the order, not the algorithm" — measured, not
  assumed. Full write-up: spike report S2 §3; the digest-evidence trail
  (toolchain pin `nvcc 13.5 V13.5.79 / cuda_13.5.r13.5/compiler.39514324_0`,
  driver 595.113, 6× `sm_110a` cubins, zero PTX) rides `toolchain.txt`
  there too.

## Prior art & positioning

From the dedicated scan lane (2026-12-31, `[verified]` tags there; the
honest caveat up front: the lane's `web_search` tool died on a 402 billing
limit, breadth came from primary-source fetches — **every "not found" below
is a scan outcome, never a proof of non-existence**):

- **The genre is established; the gates are not.** "AI agents competing to
  write GPU kernels" went from one benchmark (KernelBench, arXiv:2502.10517)
to a crowded ecosystem in ~22 months — CUDA-L1 (arXiv:2507.14111),
  Kevin-32B, GPU MODE kernelbot, the Open Kernel Challenge, MLSys 2026's
  FlashInfer contest, C2A-Kernel-Bench (Dec 2026). **None** found gates on
  bit-exact digests, ranks by witnessed energy, certifies submissions, or
  uses an agent-world workload. Verdicts across the six briefed claims: 1
  ESTABLISHED genre / NO PRIOR ART gates, 2–5 PARTIAL, 6 **NO PRIOR ART
  FOUND for the combination**.
- **External validation of the premise:** arXiv:2611.40607 (Nov 2026)
  integrated 1,160 published tolerance-gated "optimized" kernels into 13
  real models and measured statistically significant behavioral impact —
  tolerance gates let kernels through that quietly change what the system
  *is*. A digest gate makes that failure mode structurally impossible.
  (Citation hygiene: only arXiv IDs the scan itself opened and verified
  appear here; two IDs from an earlier brief resolved to unrelated papers
  and are excluded.)
- **Top-5 neighbors, and the delta each time:** Open Kernel Challenge
  (tolerance vs identity; time-only vs throughput × joules × determinism;
  audit-after vs cert-per-submission) · GPU MODE kernelbot (community
  leaderboard, no spec-frozen universe) · KernelBench→CUDA-L1→Kevin-32B
  (defined the genre and its failure modes, incl. 2611.40607's) ·
  C2A-Kernel-Bench (cross-arch, no identity gate, cost ≠ witnessed joules) ·
  Isaac Lab / MJX / EnvPool family (prove the workload is valuable — they
  ARE the engine; the arena makes the engine the submitted artifact under a
  frozen digest contract).

## Lineage

E5 (the `spasim-matrix` experiment) asked whether a real `spasim` 0.5.0
vector field was legible; perspect (E6) rebuilt that instrument as a library
and reproduced E5 bit-exactly. This universe is the same lineage pointed at
GPU identity: real spasim resists exactness (13 of 29 catalogued tick ops
are transcendental/non-dyadic — the classification table lives in the spike
report), so the arena spec is a new minimal dyadic universe that keeps the
observation contract: `observe()` emits `(t, x, y, vx, vy)` f64 frames,
40 bytes/record, **byte-layout-identical to perspect's
`TimestampedRecord`** and dyadic-exact at every value — the existing field
and tap pipelines consume it unchanged.

Ports, with attribution kept in the source headers: `rng.rs` is xorshift64\*
ported from perspect 0.2's published `rng.rs` (splitmix64 seeding follows
the spasim 0.5.0 convention); the SHA-256 engine rides the fleet's
KAT-verified pattern (nvfp4-codec 0.1.0 → dyadic-exact 0.1.0 / perspect
0.2). The spec version string, magic `SSGPU1`, and all 10 goldens come
verbatim from spike lane S1.

## Content addresses  `[real]`

| artifact | sha256 |
|---|---|
| `docs/SPEC-v1.md` (packaged; body verbatim from spike `s1/spec-v1.md`, sha256 `07a9d1bf…b4cdcc`, provenance header added) | `dc4bcad44534a10b1d49349fc89d554e827132a879fb0e62c3e3aae9ea823276` |
| `tests/golden/golden-digests.json` (10 KATs, verbatim) | `cba162f605eab4b15b4dbd17a140489b0e48f3f131a1342ba8489408ac7dc47a` |

Both are `pub const` (`golden::SPEC_SHA256`, `golden::GOLDENS_SHA256`),
re-hashed at runtime by `tests/spec_integrity.rs` and by
`spasim-gpu-ref spec`.

## Evidence discipline

Family labels, kept: `[real]` = measured and artifact-backed in this fleet
(the S1 spec freeze, the 10 goldens, the S2 metal gate, this crate's 19+2
tests), `[design]` = written but unmeasured (arena lifecycle, U=4096
shape), `[unverified]` = scan outcomes and open questions (the prior-art
misses, the wgpu path). Nothing in this README claims a GPU kernel ships
inside the crate — the existence proof is the spike, and it is labeled.

## Status and roadmap

- [x] Spec frozen (`spasim-gpu-spec/v1`), 10 golden KATs, CPU reference,
      independent-phase reimplementation proof — spike S1
- [x] Metal identity: 10/10 bit-exact CUDA `sm_110a` — spike S2
- [x] 0.1.0: spec + reference + KAT harness published (this crate)
- [ ] S3 meta-parallel `[U, N]`: parallel digest, cell-prefix scan, GF(2)
      RNG stream positioning, universe waves — running next
- [ ] GPU kernels as a crate (`spasim-gpu-kernels`) conforming to this spec
- [ ] wgpu backend (plausible: NVIDIA Vulkan ICD resolves; untested)
- [ ] The arena itself: submissions, certs, leaderboard-as-tape

## License

MIT OR Apache-2.0 (see `LICENSE-MIT`, `LICENSE-APACHE`). © SuperInstance /
Casey Digennaro. Contains attributed ports (perspect RNG/SHA pattern, spasim
seeding convention) documented in the module headers; the frozen spec is
reproduced verbatim as `docs/SPEC-v1.md`.
