//! Frozen constants of spasim-gpu-spec/v1 (spec §3, §4, §6).

/// The spec version string; part of every golden record.
pub const SPEC_VERSION: &str = "spasim-gpu-spec/v1";
/// Canonical-state magic (spec §2).
pub const MAGIC: &[u8; 6] = b"SSGPU1";

/// Fixed-point shift: 2^16 per world unit.
pub const POS_SHIFT: u32 = 16;
/// fp torus mask: coords live in [0, 2^31) fp = [0, 32768) units.
pub const XMASK: i64 = (1i64 << 31) - 1;
/// World side, units.
pub const W: i64 = 32768;
/// Half world (torus wrap-fix threshold), units.
pub const HALF_W: i64 = 16384;
/// Cell side, fp bits (x >> 24).
pub const CELL_SHIFT_FP: u32 = 24;
/// Grid side, cells.
pub const GRID_SIDE: u32 = 128;
/// Total cells.
pub const NCELLS: usize = 16384;
/// Velocity clamp, fp.
pub const VMAX: i64 = 1 << 24;
/// Axis thrust, fp.
pub const THRUST: i64 = 1 << 18;
/// Per-tick steer clamp, fp.
pub const STEER_MAX: i64 = 1 << 17;
/// Health cap.
pub const HMAX: i64 = 1000;
/// Energy cap.
pub const EMAX: i64 = 1000;
/// Collision damage per side.
pub const DMG: i64 = 16;
/// Energy regen per tick (phase D).
pub const REGEN_E: i64 = 2;
/// Health for REGEN intent.
pub const REGEN_H: i64 = 8;
/// Health for FEED intent.
pub const FEED_H: i64 = 4;
/// Collision squared-distance threshold, units^2 (48^2).
pub const COLL_R_SUM2: i64 = 2304;
/// splitmix64 / golden-ratio constant.
pub const GOLDEN: u64 = 0x9E37_79B9_7F4A_7C15;

/// Intent energy costs (spec §6).
pub const COST: [i64; 16] = [0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 1, 2, 2, 2, 1, 0];

/// Intent codes (spec §6).
pub mod intent {
    /// No motion intent.
    pub const IDLE: u8 = 0;
    /// Accelerate along +x.
    pub const THRUST_XP: u8 = 1;
    /// Accelerate along -x.
    pub const THRUST_XN: u8 = 2;
    /// Accelerate along +y.
    pub const THRUST_YP: u8 = 3;
    /// Accelerate along -y.
    pub const THRUST_YN: u8 = 4;
    /// Steer toward nearest same-cell entity.
    pub const SEEK: u8 = 5;
    /// Steer away from nearest same-cell entity.
    pub const FLEE: u8 = 6;
    /// Steer toward lowest-health same-cell entity.
    pub const PURSUE: u8 = 7;
    /// Steer away from lowest-health same-cell entity.
    pub const EVADE: u8 = 8;
    /// Double velocity before clamp.
    pub const BOOST: u8 = 9;
    /// Half velocity (arithmetic shift).
    pub const BRAKE: u8 = 10;
    /// Rotate velocity +90 deg (swap, negate).
    pub const SPIN: u8 = 11;
    /// Rotate velocity -90 deg (swap, negate).
    pub const SPIN_BACK: u8 = 12;
    /// Regenerate health at fixed cost.
    pub const REGEN: u8 = 13;
    /// Convert energy to health.
    pub const FEED: u8 = 14;
    /// Zero velocity.
    pub const HALT: u8 = 15;
}

/// Init/spawn modes (spec §7).
/// Init mode: uniform torus positions (spec §7).
pub const MODE_UNIFORM: u8 = 0;
/// Init mode: four cluster centres (spec §7).
pub const MODE_CLUSTER: u8 = 1;
/// Init mode: uniform positions, 1.5x velocities clamped to VMAX (spec §7).
pub const MODE_FAST: u8 = 2;
