//! The universe: state layout and the pinned four-phase tick
//! (spasim-gpu-spec/v1 §2, §7, §8). std only, i64 fixed-point, no floats in
//! the update loop.

use crate::rng::Rng;
use crate::sha::Sha256;
use crate::spec::intent::*;
use crate::spec::MAGIC;
use crate::spec::*;

/// Per-universe SoA state (spec §2).
pub struct Universe {
    /// Tick counter.
    pub t: u64,
    /// Entity count.
    pub n: usize,
    /// Cumulative death events.
    pub dead: u64,
    /// Cumulative birth events.
    pub born: u64,
    /// fp positions.
    pub x: Vec<i64>,
    /// fp positions (y component).
    pub y: Vec<i64>,
    /// fp velocities (x).
    pub vx: Vec<i64>,
    /// fp velocities (y).
    pub vy: Vec<i64>,
    /// Health scalar (spec §3 table).
    pub health: Vec<i64>,
    /// Energy scalar (spec §3 table).
    pub energy: Vec<i64>,
    /// Per-entity intent code 0..15.
    pub intent: Vec<u8>,
    /// Scratch: entity lists bucketed by cell, ascending per cell.
    cell_of: Vec<u32>,
    counts: Vec<u32>,
    starts: Vec<u32>,
    cursor: Vec<u32>,
    list: Vec<u32>,
    best_idx: Vec<u32>,
    best_d2: Vec<i64>,
    minh_idx: Vec<u32>,
    minh: Vec<i64>,
    /// Per-universe RNG stream (spec §5).
    pub rng: Rng,
}

const NONE: u32 = u32::MAX;

impl Universe {
    /// Deterministic init from (seed, universe-index u, mode, n) — spec §5, §7.
    pub fn new(seed: u64, u: u64, mode: u8, n: usize) -> Self {
        assert!(n > 0 && n <= 4096, "N out of spec range");
        assert!(mode <= 2, "unknown mode");
        let mut rng = Rng::for_universe(seed, u);
        let mut x = vec![0i64; n];
        let mut y = vec![0i64; n];
        let mut vx = vec![0i64; n];
        let mut vy = vec![0i64; n];
        let mut health = vec![0i64; n];
        let energy = vec![EMAX; n];
        let mut intent = vec![0u8; n];
        for e in 0..n {
            let r0 = rng.next_u64();
            let r1 = rng.next_u64();
            let r2 = rng.next_u64();
            let r3 = rng.next_u64();
            let r4 = rng.next_u64();
            let _r5 = rng.next_u64(); // consumed and discarded (spec §7)
            match mode {
                MODE_CLUSTER => {
                    let sel = ((r0 >> 2) & 3) as usize;
                    const C: [(i64, i64); 4] = [
                        (1 << 29, 1 << 29),
                        (1 << 29, (1 << 30) + (1 << 28)),
                        ((1 << 30) + (1 << 28), 1 << 29),
                        ((1 << 30) + (1 << 28), (1 << 30) + (1 << 28)),
                    ];
                    let ox = ((r0 >> 4) & ((1 << 20) - 1)) as i64;
                    let oy = ((r1 >> 4) & ((1 << 20) - 1)) as i64;
                    x[e] = (C[sel].0 + ox) & XMASK;
                    y[e] = (C[sel].1 + oy) & XMASK;
                }
                _ => {
                    x[e] = (r0 & XMASK as u64) as i64;
                    y[e] = (r1 & XMASK as u64) as i64;
                }
            }
            let mut v_x = ((r2 & ((1u64 << 24) - 1)) as i64) - (1 << 23);
            let mut v_y = ((r3 & ((1u64 << 24) - 1)) as i64) - (1 << 23);
            if mode == MODE_FAST {
                v_x = clamp_v((v_x * 3) >> 1); // spec §7 pin: ASR(v*3, 1)
                v_y = clamp_v((v_y * 3) >> 1);
            }
            vx[e] = v_x;
            vy[e] = v_y;
            health[e] = 512 + ((r4 >> 8) & 255) as i64;
            intent[e] = ((r4 >> 16) & 15) as u8;
        }
        Self {
            t: 0,
            n,
            dead: 0,
            born: 0,
            x,
            y,
            vx,
            vy,
            health,
            energy,
            intent,
            cell_of: vec![0; n],
            counts: vec![0; NCELLS],
            starts: vec![0; NCELLS],
            cursor: vec![0; NCELLS],
            list: vec![0; n],
            best_idx: vec![NONE; n],
            best_d2: vec![i64::MAX; n],
            minh_idx: vec![NONE; n],
            minh: vec![i64::MAX; n],
            rng,
        }
    }

    /// Advance one tick: t+=1, phases A→B→C→D (spec §8).
    pub fn step(&mut self) {
        self.t += 1;
        self.phase_a();
        self.phase_b();
        self.phase_c();
        self.phase_d();
    }

    /// Phase A — intent resolve (spec §8.1): 1 draw/entity, ascending.
    /// Public for conformance harnesses (S2 gate drivers, independent
    /// re-implementations); a normal caller uses `step`.
    pub fn phase_a(&mut self) {
        for e in 0..self.n {
            let r = self.rng.next_u64();
            if r & 7 == 0 {
                self.intent[e] = ((r >> 3) & 15) as u8;
            }
            self.energy[e] -= COST[self.intent[e] as usize];
        }
    }

    /// Phase B — integrate (spec §8.2): local intents, clamp, move, cells.
    pub fn phase_b(&mut self) {
        for e in 0..self.n {
            match self.intent[e] {
                THRUST_XP => self.vx[e] += THRUST,
                THRUST_XN => self.vx[e] -= THRUST,
                THRUST_YP => self.vy[e] += THRUST,
                THRUST_YN => self.vy[e] -= THRUST,
                BOOST => {
                    self.vx[e] <<= 1;
                    self.vy[e] <<= 1;
                }
                BRAKE => {
                    self.vx[e] >>= 1; // native i64 ASR = floor div 2 (spec §8.5)
                    self.vy[e] >>= 1;
                }
                SPIN => {
                    let (a, b) = (self.vx[e], self.vy[e]);
                    self.vx[e] = -b;
                    self.vy[e] = a;
                }
                SPIN_BACK => {
                    let (a, b) = (self.vx[e], self.vy[e]);
                    self.vx[e] = b;
                    self.vy[e] = -a;
                }
                REGEN => self.health[e] = (self.health[e] + REGEN_H).min(HMAX),
                FEED => {
                    if self.energy[e] > 0 {
                        self.health[e] = (self.health[e] + FEED_H).min(HMAX);
                        self.energy[e] -= 1;
                    }
                }
                HALT => {
                    self.vx[e] = 0;
                    self.vy[e] = 0;
                }
                _ => {}
            }
        }
        for e in 0..self.n {
            self.vx[e] = clamp_v(self.vx[e]);
            self.vy[e] = clamp_v(self.vy[e]);
            self.x[e] = (self.x[e] + self.vx[e]) & XMASK;
            self.y[e] = (self.y[e] + self.vy[e]) & XMASK;
        }
        self.rebuild_cells();
    }

    /// Spec §8.2 B4: publish the cell index from CURRENT positions. Exposed so
    /// conforming implementations can drive phase C after their own B1–B3
    /// (the cell index is a pure function of x, y — no state is hidden).
    pub fn rebuild_cells(&mut self) {
        for e in 0..self.n {
            self.cell_of[e] =
                (((self.y[e] >> CELL_SHIFT_FP) << 7) | (self.x[e] >> CELL_SHIFT_FP)) as u32;
        }
    }

    /// Phase C — spatial hash + interactions (spec §8.3).
    pub fn phase_c(&mut self) {
        for c in self.counts.iter_mut() {
            *c = 0;
        }
        for e in 0..self.n {
            self.counts[self.cell_of[e] as usize] += 1;
        }
        let mut run = 0u32;
        for c in 0..NCELLS {
            self.starts[c] = run;
            self.cursor[c] = run;
            run += self.counts[c];
        }
        for e in 0..self.n {
            let c = self.cell_of[e] as usize;
            self.list[self.cursor[c] as usize] = e as u32;
            self.cursor[c] += 1;
        }
        for e in 0..self.n {
            self.best_idx[e] = NONE;
            self.best_d2[e] = i64::MAX;
            self.minh_idx[e] = NONE;
            self.minh[e] = i64::MAX;
        }
        // Pair scan: cell ascending, i ascending, j ascending (pinned order).
        for c in 0..NCELLS {
            let s = self.starts[c] as usize;
            let en = s + self.counts[c] as usize;
            for ai in s..en {
                let i = self.list[ai] as usize;
                for aj in ai + 1..en {
                    let j = self.list[aj] as usize;
                    let (dxu, dyu) = self.delta_units(i, j);
                    let d2 = dxu * dxu + dyu * dyu;
                    // record targets (both directions)
                    if better_d2(d2, j as u32, self.best_d2[i], self.best_idx[i]) {
                        self.best_d2[i] = d2;
                        self.best_idx[i] = j as u32;
                    }
                    if better_d2(d2, i as u32, self.best_d2[j], self.best_idx[j]) {
                        self.best_d2[j] = d2;
                        self.best_idx[j] = i as u32;
                    }
                    let (hi, hj) = (self.health[i], self.health[j]);
                    if better_h(hj, j as u32, self.minh[i], self.minh_idx[i]) {
                        self.minh[i] = hj;
                        self.minh_idx[i] = j as u32;
                    }
                    if better_h(hi, i as u32, self.minh[j], self.minh_idx[j]) {
                        self.minh[j] = hi;
                        self.minh_idx[j] = i as u32;
                    }
                    // collision: swap velocities, damage (spec §8.3)
                    if d2 < COLL_R_SUM2 {
                        self.vx.swap(i, j);
                        self.vy.swap(i, j);
                        self.health[i] -= DMG;
                        self.health[j] -= DMG;
                    }
                }
            }
        }
        // Steering pass, entity ascending (after ALL pairs).
        for e in 0..self.n {
            let (tgt, sign) = match self.intent[e] {
                SEEK | FLEE => (
                    self.best_idx[e],
                    if self.intent[e] == SEEK { 1i64 } else { -1i64 },
                ),
                PURSUE | EVADE => (
                    self.minh_idx[e],
                    if self.intent[e] == PURSUE {
                        1i64
                    } else {
                        -1i64
                    },
                ),
                _ => (NONE, 0),
            };
            if tgt == NONE {
                continue;
            }
            let ti = tgt as usize;
            let (dxu, dyu) = self.delta_units(e, ti);
            self.vx[e] = clamp_v(self.vx[e] + clamp_steer(sign * (dxu << 14)));
            self.vy[e] = clamp_v(self.vy[e] + clamp_steer(sign * (dyu << 14)));
        }
    }

    /// Phase D — events (spec §8.4), entity ascending.
    pub fn phase_d(&mut self) {
        for e in 0..self.n {
            if self.energy[e] < 0 {
                self.energy[e] = 0;
            } else {
                self.energy[e] = (self.energy[e] + REGEN_E).min(EMAX);
            }
            if self.health[e] <= 0 {
                self.dead += 1;
                self.born += 1;
                let r0 = self.rng.next_u64();
                let r1 = self.rng.next_u64();
                let r2 = self.rng.next_u64();
                let r3 = self.rng.next_u64();
                let r4 = self.rng.next_u64();
                self.x[e] = (r0 & XMASK as u64) as i64;
                self.y[e] = (r1 & XMASK as u64) as i64;
                self.vx[e] = ((r2 & ((1u64 << 24) - 1)) as i64) - (1 << 23);
                self.vy[e] = ((r3 & ((1u64 << 24) - 1)) as i64) - (1 << 23);
                self.health[e] = 512 + ((r4 >> 8) & 255) as i64;
                self.intent[e] = ((r4 >> 16) & 15) as u8;
                self.energy[e] = EMAX;
            }
        }
    }

    /// Torus delta from entity i to entity j, in UNITS (spec §8.3).
    fn delta_units(&self, i: usize, j: usize) -> (i64, i64) {
        (
            wrap_units((self.x[j] - self.x[i]) >> POS_SHIFT),
            wrap_units((self.y[j] - self.y[i]) >> POS_SHIFT),
        )
    }

    /// Canonical state bytes (spec §2).
    pub fn canonical_bytes(&self) -> Vec<u8> {
        let mut b = Vec::with_capacity(32 + 49 * self.n);
        b.extend_from_slice(MAGIC);
        b.extend_from_slice(&(self.n as u16).to_le_bytes());
        b.extend_from_slice(&self.t.to_le_bytes());
        b.extend_from_slice(&self.dead.to_le_bytes());
        b.extend_from_slice(&self.born.to_le_bytes());
        for arr in [
            &self.x,
            &self.y,
            &self.vx,
            &self.vy,
            &self.health,
            &self.energy,
        ] {
            for v in arr {
                b.extend_from_slice(&v.to_le_bytes());
            }
        }
        b.extend_from_slice(&self.intent);
        b
    }

    /// D_t — sha256 of the canonical state bytes (spec §2).
    pub fn state_digest(&self) -> [u8; 32] {
        crate::sha::sha256(&self.canonical_bytes())
    }
}

/// A batch of U independent universes (spec §10).
pub struct Batch {
    /// Universes, index = u.
    pub universes: Vec<Universe>,
}

impl Batch {
    /// Build U universes from one scenario seed (spec §5, §10).
    pub fn new(seed: u64, mode: u8, n: usize, u: usize) -> Self {
        Self {
            universes: (0..u as u64)
                .map(|i| Universe::new(seed, i, mode, n))
                .collect(),
        }
    }

    /// Step every universe one tick, u ascending (spec §10).
    pub fn step(&mut self) {
        for uni in self.universes.iter_mut() {
            uni.step();
        }
    }
}

/// Run a scenario; returns (per-tick digests D_0..D_T, final, run/tape).
pub fn run(
    seed: u64,
    u: u64,
    mode: u8,
    n: usize,
    ticks: u32,
) -> (Vec<[u8; 32]>, [u8; 32], [u8; 32]) {
    let mut uni = Universe::new(seed, u, mode, n);
    let mut digests = Vec::with_capacity(ticks as usize + 1);
    let mut tape = Sha256::new();
    let d0 = uni.state_digest();
    digests.push(d0);
    tape.update(&d0);
    for _ in 0..ticks {
        uni.step();
        let d = uni.state_digest();
        digests.push(d);
        tape.update(&d);
    }
    let final_d = *digests.last().unwrap();
    (digests, final_d, tape.finalize())
}

/// Run a batched scenario; returns per-universe (final, run) digests.
pub fn run_batch(seed: u64, mode: u8, n: usize, u: usize, ticks: u32) -> Vec<([u8; 32], [u8; 32])> {
    let mut b = Batch::new(seed, mode, n, u);
    let mut tapes: Vec<Sha256> = (0..u).map(|_| Sha256::new()).collect();
    // D_0 for each universe (spec §2 tape start)
    for (i, uni) in b.universes.iter().enumerate() {
        tapes[i].update(&uni.state_digest());
    }
    let finals: Vec<[u8; 32]> = b.universes.iter().map(|uni| uni.state_digest()).collect();
    if ticks == 0 {
        let mut out = Vec::new();
        for (f, tp) in finals.into_iter().zip(tapes) {
            out.push((f, tp.finalize()));
        }
        return out;
    }
    let mut finals = finals;
    for _ in 0..ticks {
        b.step();
        for (i, uni) in b.universes.iter().enumerate() {
            finals[i] = uni.state_digest();
            tapes[i].update(&finals[i]);
        }
    }
    let mut out = Vec::new();
    for (f, tp) in finals.into_iter().zip(tapes) {
        out.push((f, tp.finalize()));
    }
    out
}

/// Distance-target update rule (spec §8.3): smaller d2 wins; tie -> smaller
/// entity index. cur_idx == NONE means no target recorded yet.
fn better_d2(d2: i64, cand: u32, cur_d2: i64, cur_idx: u32) -> bool {
    d2 < cur_d2 || (d2 == cur_d2 && (cur_idx == NONE || cand < cur_idx))
}

/// Health-target update rule (spec §8.3): smaller health wins; tie -> smaller
/// entity index. Health is read LIVE (pair order matters — spec pins it).
fn better_h(h: i64, cand: u32, cur_h: i64, cur_idx: u32) -> bool {
    h < cur_h || (h == cur_h && (cur_idx == NONE || cand < cur_idx))
}

// Explicit compare/select kept (not `i64::clamp`) so this stays a
// statement-for-statement mirror of spec §8.2 B2 for auditors.
#[allow(clippy::manual_clamp)]
fn clamp_v(v: i64) -> i64 {
    if v > VMAX {
        VMAX
    } else if v < -VMAX {
        -VMAX
    } else {
        v
    }
}

#[allow(clippy::manual_clamp)] // same reason as `clamp_v` (spec §8.3)
fn clamp_steer(v: i64) -> i64 {
    if v > STEER_MAX {
        STEER_MAX
    } else if v < -STEER_MAX {
        -STEER_MAX
    } else {
        v
    }
}

/// Wrap a signed unit delta into [-HALF_W, HALF_W) (spec §8.3).
fn wrap_units(d: i64) -> i64 {
    if d >= HALF_W {
        d - W
    } else if d < -HALF_W {
        d + W
    } else {
        d
    }
}
