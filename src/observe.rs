//! Observation function (spec §9): the E5/E6 lineage door.
//!
//! Emits perspect-compatible `TimestampedRecord` byte frames: u64 t LE, then
//! four f64 bit-patterns LE `(x, y, vx, vy)` — each fixed-point value is
//! divided by 2^16, a dyadic operation that is EXACT in f64 for all in-range
//! values (|v| < 2^53). Matches `perspect::digest::encode_records` layout.

use crate::sim::Universe;

/// Canonical record stream for the universe's CURRENT state: one record per
/// entity, ascending. 40 bytes each (8 + 4*8).
pub fn observe_records(uni: &Universe) -> Vec<u8> {
    let mut out = Vec::with_capacity(40 * uni.n);
    for e in 0..uni.n {
        out.extend_from_slice(&uni.t.to_le_bytes());
        for v in [uni.x[e], uni.y[e], uni.vx[e], uni.vy[e]] {
            let f = v as f64 / 65536.0; // exact: division by 2^16
            out.extend_from_slice(&f.to_bits().to_le_bytes());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spec::{MODE_UNIFORM, VMAX};

    #[test]
    fn records_are_exact_and_well_formed() {
        let uni = Universe::new(99, 0, MODE_UNIFORM, 16);
        let bytes = observe_records(&uni);
        assert_eq!(bytes.len(), 40 * 16);
        for e in 0..16 {
            let mut t = [0u8; 8];
            t.copy_from_slice(&bytes[e * 40..e * 40 + 8]);
            assert_eq!(u64::from_le_bytes(t), 0);
            for f in 0..4 {
                let mut b = [0u8; 8];
                b.copy_from_slice(&bytes[e * 40 + 8 + f * 8..e * 40 + 16 + f * 8]);
                let v = f64::from_bits(u64::from_le_bytes(b));
                assert!(v.is_finite());
                if f >= 2 {
                    assert!(v.abs() <= VMAX as f64 / 65536.0);
                }
            }
        }
    }
}
