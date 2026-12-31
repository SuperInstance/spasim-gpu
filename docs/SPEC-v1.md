<!-- PROVENANCE (packaging 2026-12-31, spasim-gpu 0.1.0): the body below is byte-identical
     to the frozen spike spec ~/spasim-gpu-spike/s1/spec-v1.md
     (sha256 07a9d1bf485756737b2dad1acaa5342dd28c97b745a015428de5df6062b4cdcc),
     apart from this header block. The published digest SPEC_SHA256 (src/golden.rs,
     README) is the sha256 of THIS packaged copy. FROZEN: v1 digests are identities
     forever (spec §13). Amendments never edit this file — they ship as
     spasim-gpu-spec/v1.1 DRAFT documents (the S2 §7 mode-2 wording nit is the known
     draft candidate); 'same spec?' is answered by one hash compare. -->

# spasim-gpu-spec/v1 — THE MINIMAL DYADIC UNIVERSE (frozen)

Spec version string: `spasim-gpu-spec/v1`. This document is the universe
(design §2.1: "the spec, not any implementation, is the universe"). Two
independent implementations that follow every rule below MUST produce
identical digests. Anything underspecified here is a spec bug to freeze
before S2, not a liberty for implementations.

Lineage: this is design §5 option (b) — a NEW minimal universe in the spasim
spirit, chosen because real spasim 0.5.0 dynamics are irreducibly
transcendental (classification table in ../REPORT.md §S1.1). It preserves the
E5/E6 pipeline: states are observable as `(t, x, y, vx, vy)` f64 records,
dyadic-exactly converted from the fixed-point state (see §9).

## 1. Scope and shape

- One universe = `N` entities, `0 < N <= 4096`, SoA fixed-point state (§2).
- U universes advance independently; there is NO cross-universe interaction.
- World: 2D torus, side `W = 32768` units, coordinates in `[0, W)`.
- All quantities are i64 fixed-point with power-of-two scales, or plain
  integers. The entire simulation is exact dyadic arithmetic: add, sub, two's
  complement `&`-mask, signed arithmetic shift right (ASR, see §8.5), left
  shift, comparison, select, swap, multiply by power-of-two constants, and
  multiply of two i64 bounded far below 2^62. NO division (except ASR), NO
  floats in the update loop, NO transcendentals, NO atomics, NO nondeterministic
  iteration order anywhere. (Design §2.2/§4 hazard catalogue: reductions
  within one tick touch at most `2^15` small integer terms in pinned
  ascending order; there is no cross-entity unordered accumulation.)

## 2. State layout (byte-exact canonical form)

Per universe, arrays of length N, each element i64 unless noted:
`x, y, vx, vy, health, energy` (fixed-point scales §3), `intent` (u8, value
0..15), plus scalars `t` (u64 tick counter), `dead` (u64 cumulative respawn
events), `born` (u64 cumulative birth/respawn events; `born == dead` after
each tick's event phase, both start 0).

Canonical state bytes `S(state)` for digesting — this exact order, little-endian:

```
  6 bytes  magic   b"SSGPU1"
  2 bytes  N       u16 LE
  8 bytes  t       u64 LE
  8 bytes  dead    u64 LE
  8 bytes  born    u64 LE
  8*N     x       i64 LE each
  8*N     y       i64 LE
  8*N     vx      i64 LE
  8*N     vy      i64 LE
  8*N     health  i64 LE
  8*N     energy  i64 LE
  1*N     intent  u8   (0..15)
  total = 32 + 49*N bytes
```

### Digest algorithm

- `D_t = sha256(S(state_after_phase_D_of_tick_t))` for `t >= 1`, and
  `D_0 = sha256(S(initial_state))`.
- `final_digest = D_T` (32 raw bytes, reported as 64 lowercase hex).
- `run_digest` (tape digest) `= sha256(D_0 || D_1 || ... || D_T)` — the
  32-byte digests concatenated in tick order. Every intermediate state is
  therefore witnessed; two runs match on `run_digest` iff every per-tick
  state matched.
- sha256 is FIPS 180-4 exactly, ported from the fleet's published
  KAT-verified pattern (perspect `digest.rs` / dyadic-exact `sha256.rs`,
  both derived from nvfp4-codec 0.1.0). Streaming update must produce the
  same value as one-shot (self-test requirement).

## 3. Fixed-point scales (all powers of two)

| quantity | scale | range | notes |
|---|---|---|---|
| x, y | 2^16 per unit (`POS = 1<<16`) | `[0, 1<<31)` fp = `[0, 32768)` units | world side `W = 1<<15` units |
| vx, vy | 2^16 per unit-per-tick | clamped to `[-VMAX, VMAX]`, `VMAX = 1<<24` | ±256 units/tick |
| health | 1 | init 800±, cap `HMAX = 1000` | dead iff `health <= 0` after phase D check |
| energy | 1 | cap `EMAX = 1000` | costs in §6 |
| thrust | `THRUST = 1<<18` fp | = 4 units/tick per thrust tick | |
| steer max | `STEER_MAX = 1<<17` fp | = ±8 units/tick clamp per tick | |

## 4. Constants (pinned)

```
POS_SHIFT   = 16            ; XMASK = (1<<31)-1 (fp torus mask)
W           = 32768         ; HALF_W = 16384
CELL_UNITS  = 256           ; CELL_SHIFT_FP = 24 (cell in fp = 2^24)
GRID_SIDE   = 128           ; NCELLS = 16384
VMAX        = 1<<24  (16777216)
THRUST      = 1<<18  (262144)
STEER_MAX   = 1<<17  (131072)
HMAX        = 1000
EMAX        = 1000
DMG         = 16            ; collision damage per side
REGEN_E     = 2             ; energy/tick in phase D
REGEN_H     = 8             ; health for intent REGEN
FEED_H      = 4             ; health for intent FEED
COLL_R_SUM  = 48            ; collision if d2 < 48*48 = 2304 (units^2)
GOLDEN      = 0x9E3779B97F4A7C15
```

## 5. RNG discipline (pinned)

- Per-universe generator: **xorshift64\*** exactly as published in perspect
  0.2 `src/rng.rs` (state: `x ^= x>>12; x ^= x<<25; x ^= x>>27; out = x *
  0x2545F4914F6CDD1D`), zero state replaced by `GOLDEN`.
- Per-universe seeding: the universe index `u` (0-based) and scenario seed
  `seed` produce the initial state via **splitmix64** decorrelation, per the
  spasim `rng.rs::Rng::new` convention (itself two splitmix64 steps):
  `z0 = seed; z = z0 + GOLDEN; z = smix(z); z = smix(z + GOLDEN)` — the FIRST
  output of `smix(seed + GOLDEN)`... precisely: define `smix(w)` = one
  splitmix64 output at counter w. The universe RNG initial state =
  `smix(seed + u*GOLDEN)`, where `smix(k)` is: `z = k + GOLDEN; z ^= z>>30;
  z *= 0xBF58476D1CE4E5B9; z ^= z>>27; z *= 0x94D049BB133111EB; z ^= z>>31`.
  (Additions/multiplications are wrapping u64.) If the result is 0, the
  xorshift64* `new` rule replaces it with GOLDEN.
- Draw counts are pinned; the stream is per-universe and consumed strictly in
  the orders below (so batch-vs-single is identity, design §4.6):
  1. **Init** (§7): exactly **6 draws per entity**, entity index ascending.
  2. **Phase A** (§8.1): exactly **1 draw per entity**, index ascending.
  3. **Phase D respawn** (§8.4): exactly **5 draws per death**, entity index
     ascending (order of death discovery = index order).
  No other phase draws. All domain mapping from draws uses MASKS ONLY
  (power-of-two), never modulo-by-constant nor multiplication (no bias, no
  inexactness): `v = (draw >> k) & mask` forms below.

## 6. Action primitives (16, pinned)

Intent codes 0..15; energy cost table `COST[16]` (applied in phase A, AFTER
mutation, per entity): `[0,1,1,1,1,2,2,2,2,3,1,2,2,2,1,0]` for intents
`IDLE, THRUST_XP, THRUST_XN, THRUST_YP, THRUST_YN, SEEK, FLEE, PURSUE,
EVADE, BOOST, BRAKE, SPIN, SPIN_BACK, REGEN, FEED, HALT`.

| # | name | effect (applied in phase B1 unless neighbor-dependent) |
|---|---|---|
| 0 | IDLE | nothing |
| 1 | THRUST_XP | `vx += THRUST` |
| 2 | THRUST_XN | `vx -= THRUST` |
| 3 | THRUST_YP | `vy += THRUST` |
| 4 | THRUST_YN | `vy -= THRUST` |
| 5 | SEEK | steer toward nearest entity in own cell (§8.3) — phase C |
| 6 | FLEE | steer away from nearest entity in own cell — phase C |
| 7 | PURSUE | steer toward min-health entity in own cell — phase C |
| 8 | EVADE | steer away from min-health entity in own cell — phase C |
| 9 | BOOST | `vx = vx<<1; vy = vy<<1` (before clamp) |
| 10 | BRAKE | `vx = ASR(vx,1); vy = ASR(vy,1)` |
| 11 | SPIN | `(vx,vy) = (-vy, vx)` |
| 12 | SPIN_BACK | `(vx,vy) = (vy, -vx)` |
| 13 | REGEN | `health = min(health + REGEN_H, HMAX)` |
| 14 | FEED | if `energy > 0`: `health = min(health + FEED_H, HMAX)`; `energy -= 1` (this −1 is on TOP of COST[14]=1, total 2) |
| 15 | HALT | `vx = 0; vy = 0` |

Note on SPIN/SPIN_BACK: 90° rotation by swap+negate — the exact-arithmetic
substitute for heading trig. `-(i64::MIN)` cannot occur: velocities are
clamped to ±VMAX before negation (§8.2 ordering).

## 7. Initialization (deterministic from seed)

For entity `e` in `0..N`, draws `r0..r5` (stream order e=0,1,...):

- `mode 0 UNIFORM`: `x = r0 & ((1<<31)-1)`; `y = r1 & ((1<<31)-1)`.
- `mode 1 CLUSTER` (collision-cluster regime): four cluster centres, chosen
  by `sel = (r0 >> 2) & 3` in order
  `(cxp, cyp) = (2^29, 2^29), (2^29, 2^30 + 2^28), (2^30 + 2^28, 2^29), (2^30 + 2^28, 2^30 + 2^28)`.
  Offsets `ox = (r0 >> 4) & ((1<<20) - 1)`, `oy = (r1 >> 4) & ((1<<20) - 1)`
  (0..2^20 fp = 0..16 units). Then `x = (cxp + ox) & XMASK`, `y = (cyp + oy)
  & XMASK`.
- `mode 2 FAST`: positions as UNIFORM; velocities see below doubled then
  clamped to ±VMAX exactly (extreme-velocity regime).

Velocities (all modes): `vx = (i64)((r2 & ((1<<24)-1)) - (1<<23))` (range
`[-2^23, 2^23)` fp = ±128 units/tick); `vy` same from `r3`; if mode 2:
`vx = ASR(vx*3, 1)` then clamp (i.e. 1.5× toward VMAX; `vx*3` ≤ 3·2^23,
exact); same vy. [Pin: multiply by 3 is exact dyadic-times-integer; clamp
§8.2 rule.]

`health = 512 + ((r4 >> 8) & 255)` (512..767); `intent = (r4 >> 16) & 15`;
`energy = EMAX = 1000` for all entities at init. (r5 is consumed and DISCARDED
at init — draw-count pinning only; this is deliberate: it decorrelates the
first phase-A stream from init.)

`t = 0; dead = 0; born = 0`. State is complete: `D_0 = sha256(S(init))`.

## 8. Tick — phase order is pinned A → B → C → D

### 8.1 Phase A — intent resolve (entity index ascending, 1 draw each)
```
r = next_u64()
if (r & 7) == 0 { intent[e] = (r >> 3) & 15 }   # 1/8 mutation
energy[e] -= COST[intent[e]]                     # may go negative, fix in D
```

### 8.2 Phase B — integrate (pure per-entity, index order irrelevant; ALL
velocity reads/writes for entity e use ONLY e's own state — order-free)
```
B1 per e: apply intents 1..4,9..15 (§6). (5..8 deferred to C.)
B2 clamp: if vx[e] >  VMAX { vx[e] =  VMAX }; if vx[e] < -VMAX { vx[e] = -VMAX }; same vy
B3 move: x[e] = (x[e] + vx[e]) & XMASK ; y[e] = (y[e] + vy[e]) & XMASK
     (two's-complement AND = exact mod 2^31 for negative intermediates)
B4 publish cell: cx = x >> 24; cy = y >> 24; c = cy*128 + cx  (0..16383)
```

### 8.3 Phase C — spatial hash + interactions
Hash built on POST-B positions (this tick's new x,y):
```
counts[c]  = number of entities in cell c           (scan e=0..N-1)
starts[c]  = exclusive prefix sum over counts, c ascending (u32 add, pinned order)
list       = scatter entities, e ASCENDING order     (so each cell's list is
             ascending by entity index — the fixed reduction order)
```
Then per cell `c`, per ordered pair `(i, j)` with `i < j` in the cell list
(i ascending outer, j ascending inner):
- torus delta in UNITS: `dxu = ((x[j] - x[i]) >> 16)` then wrap-fix:
  `if dxu >= HALF_W { dxu -= W } else if dxu < -HALF_W { dxu += W }`; same
  `dyu`. (Both operands fp, difference in (-2^31, 2^31), ASR by 16 is exact
  floor-div by 2^16; wrap-fix gives `dxu ∈ [-16384, 16384)`.)
- `d2 = dxu*dxu + dyu*dyu` (≤ 2^29, exact).
- Record for each of i, j: `best[(i)] = argmin (d2, entity index)` over its
  cell-pairs (SEEK/FLEE target); `minh[(i)] = argmin (health, entity index)`
  (PURSUE/EVADE target). Ties broken by SMALLER entity index. Scan order
  pinned: cell ascending, i ascending, j ascending; update rule: replace best
  iff `d2 < best_d2` OR (`d2 == best_d2` AND `candidate < best_idx`); health
  target replace iff `health < best_health` OR (`==` AND `candidate <
  best_idx`). A cell of 1 entity contributes no pairs (entity keeps
  self-queries skipped: candidate != self always here).
- Collision: if `d2 < 2304`: SWAP `vx[i] <-> vx[j]`, `vy[i] <-> vy[j]`
  (equal-mass elastic in i64 — exact); `health[i] -= DMG; health[j] -= DMG`;
  `dead` is NOT incremented here (phase D owns death). Damage applies even at
  health ≤ 0 (they respawn in phase D the same tick).
- For each pair, FIRST record both entities' targets, THEN apply the
  collision swap+damage (using CURRENT health — earlier pairs in this cell may
  have already damaged it). Determinism = fixed pair order, not physics
  symmetry. After ALL cells are processed (targets recorded, collisions
  applied), apply steering ONCE per entity with intents 5..8, entity ascending:
  `if e has a recorded target t (SEEK/FLEE/PURSUE/EVADE)`: sign `s = +1` for
  SEEK/PURSUE else `-1`; recompute torus delta `(dxu, dyu)` in UNITS to the
  target's CURRENT position (post-swap velocities don't move positions; use
  the stored `x[target]`, `y[target]`); `vx[e] += clamp_num(s * (dxu << 14), ±STEER_MAX)`;
  `vy[e] += clamp_num(s * (dyu << 14), ±STEER_MAX)`; then RE-CLAMP vx,vy to
  ±VMAX (same rule as B2). (`dxu << 14` ≤ 2^28, sum before clamp ≤ 2^28+2^24,
  all exact in i64.)

### 8.4 Phase D — events (entity index ascending)
```
for e in 0..N:
  if energy[e] < 0: energy[e] = 0
  else: energy[e] = min(energy[e] + REGEN_E, EMAX)
  if health[e] <= 0:
     dead += 1; born += 1
     # respawn: exactly 5 draws, field order (x, y, vx, vy, mix)
     x = r0 & XMASK
     y = r1 & XMASK
     vx = (i64)((r2 & ((1<<24)-1)) - (1<<23))
     vy = (i64)((r3 & ((1<<24)-1)) - (1<<23))
     health = 512 + ((r4 >> 8) & 255)
     intent = (r4 >> 16) & 15
     energy = EMAX
# state complete: D_t = sha256(S(state))  (t incremented BEFORE digest:
# the canonical bytes carry the post-tick t)
```
`t += 1` happens at START of the tick (before phase A). So state after tick
t has scalar `t` equal to the tick number. `D_0` is the init state with `t=0`.

### 8.5 ASR pin
`ASR(v, k)` = arithmetic shift right = floor division by `2^k` (sign-
preserving toward negative infinity), matching Rust `i64 >> k` on all
platforms. Conforming C++/CUDA kernels MUST NOT rely on implementation-defined
signed `>>` under `-std=c++17`; the pinned portable form is
`asr(v, k) = (v >= 0) ? (v >> k) : (~((~v) >> k))` — identity: floor of
`v / 2^k` for every i64 `v` and `k ∈ [0, 63]`. The reference tests this
identity against native `>>` over sampled negative values.

## 9. Observation function (E5/E6 lineage)

`observe(state, t)`: for each entity e ascending, emit a perspect-compatible
record: `t` as u64 LE, then 4 f64s (u64 bit patterns LE): `x = (state.x[e] as
f64) / 65536.0`, `y` same, `vx = (state.vx[e] as f64) / 65536.0`, `vy` same.
Every value ≤ 2^31 magnitude is exactly representable in f64 and the divide
is by 2^16 (dyadic) — the conversion is EXACT. The byte layout matches
perspect `encode_records` (TimestampedRecord) so the field/tap pipeline
consumes it unchanged. (Field ordering `(x, y, vx, vy)` — the same quadruple
E5/E6 sampled from real spasim.)

## 10. Batch semantics (U universes)

`step_batch(states, [U,N])`: universes are stepped `u = 0..U-1`, each running
phases A→D in full, with ITS OWN rng (seeded per §5). Universe u reads no
memory written by u' != u. Consequence (tested): the digest of universe u at
any tick is invariant under U, under ordering, and under interleaving —
`run([U,N]) ≡ U × run([1,N])` per-universe. Implementations MAY parallelise
across u and across entities within phases B/D (data-race-free by layout) but
MUST NOT parallelise inside a cell's pair scan (§8.3 fixed order) — cell
scans are the serial spine; on GPU this is a per-cell serial kernel loop or
an ordered segmented pass (S2 concern; digest rule is the pair order, not
the hardware schedule).

## 11. Scenario descriptor (KAT inputs)

A KAT is fully defined by `(seed: u64, mode: u8, N: u16, ticks: u32,
U: u16, batched: bool)` plus the spec version. For batched runs, universe u
uses seed derivation of §5 (same `seed`, per-u decorrelation). JSON fields:
`name, seed (decimal u64), mode (0|1|2), n, ticks, u, batched,
final_digest (D_T hex), run_digest (tape hex), per_universe_final
([hex; u])`. Per-universe tape digests are optional for consumers but the
reference emits `per_universe_final` for batched entries.

## 12. Determinism hazard compliance map (design §4)

1. atomics — none exist in the spec's arithmetic (§1); banned in conforming kernels.
2. FMA — irrelevant: zero float ops in the update loop; `-fmad` flag moot for int paths.
3. reduction order — pinned pair scans (§8.3) and prefix sums (§8.3).
4. cold/warm — CPU reference is deterministic cold; GPU gate adopts warm protocol at S2.
5. denormals/FTZ — impossible (no FP); toolchain facts still ride the cert.
6. batch invariance — §10 + §5 stream discipline make it a KAT class (verified).

## 13. Frozen-ness

Changes to anything above bump the spec version; v1 digests remain identities
forever. Digest header magic `SSGPU1` pins v1 bytes; a v2 universe cannot
collide with v1 digests by construction.
