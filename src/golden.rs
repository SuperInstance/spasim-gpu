//! Content-addressed artifacts + the machine-readable golden-KAT harness
//! (spec §11).
//!
//! Two frozen files ride inside this crate, byte-verbatim from the spike
//! that froze them (`~/spasim-gpu-spike/s1/`):
//!
//! - `docs/SPEC-v1.md` — the spec itself ([`SPEC_TEXT`]), digest
//!   [`SPEC_SHA256`]. Provenance header notes it is the spike file
//!   (sha256 `07a9d1bf…b4cdcc`) plus header; amendments ship as v1.1
//!   DRAFT documents, never edits here.
//! - `tests/golden/golden-digests.json` — the 10 KATs ([`GOLDENS_TEXT`]),
//!   digest [`GOLDENS_SHA256`].
//!
//! Any future "same spec?" / "same goldens?" question — across releases,
//! forks, arena submissions — is answered by one hash compare against the
//! constants below. The packaged integrity test (`tests/spec_integrity.rs`)
//! re-hashes the embedded bytes at runtime and asserts both constants.

/// sha256 of the packaged `docs/SPEC-v1.md` (the frozen spec, provenance
/// header included). This is the content address of the universe contract:
/// same hash ⇔ same spec, forever.
pub const SPEC_SHA256: &str = "dc4bcad44534a10b1d49349fc89d554e827132a879fb0e62c3e3aae9ea823276";

/// sha256 of the packaged `tests/golden/golden-digests.json` (the 10 golden
/// KATs, verbatim from the spike). Same hash ⇔ same gate.
pub const GOLDENS_SHA256: &str = "cba162f605eab4b15b4dbd17a140489b0e48f3f131a1342ba8489408ac7dc47a";

/// The frozen spec document, embedded verbatim (see [`SPEC_SHA256`]).
pub const SPEC_TEXT: &str = include_str!("../docs/SPEC-v1.md");

/// The golden KAT file, embedded verbatim (see [`GOLDENS_SHA256`]). One KAT
/// per line with fixed field order, as emitted by the spike's `katgen`.
pub const GOLDENS_TEXT: &str = include_str!("../tests/golden/golden-digests.json");

/// One golden known-answer test (spec §11): inputs + expected digests.
#[derive(Clone, Debug)]
pub struct Kat {
    /// KAT name, e.g. `kat01_smoke`.
    pub name: String,
    /// Scenario seed (spec §5).
    pub seed: u64,
    /// Init mode 0|1|2 (spec §7).
    pub mode: u8,
    /// Entity count N (spec §1).
    pub n: usize,
    /// Tick count T.
    pub ticks: u32,
    /// Universe count U (spec §10).
    pub u: usize,
    /// True for multi-universe batched entries.
    pub batched: bool,
    /// Expected `D_T` (hex) for universe 0.
    pub final_digest: String,
    /// Expected run/tape digest (hex) for universe 0.
    pub run_digest: String,
    /// Expected finals, index = u.
    pub per_universe_final: Vec<String>,
    /// Expected run/tape digests, index = u.
    pub per_universe_run: Vec<String>,
}

fn field_str(line: &str, key: &str) -> String {
    let pat = format!("\"{key}\": \"");
    let i = line.find(&pat).unwrap_or_else(|| panic!("{key}: missing"));
    let rest = &line[i + pat.len()..];
    rest[..rest.find('"').unwrap()].to_string()
}

fn field_num(line: &str, key: &str) -> u64 {
    let pat = format!("\"{key}\": ");
    let i = line.find(&pat).unwrap_or_else(|| panic!("{key}: missing"));
    let rest = &line[i + pat.len()..];
    let end = rest.find(|c: char| !c.is_ascii_digit()).unwrap();
    rest[..end].parse().unwrap()
}

fn field_bool(line: &str, key: &str) -> bool {
    let pat = format!("\"{key}\": ");
    let i = line.find(&pat).unwrap_or_else(|| panic!("{key}: missing"));
    line[i..].starts_with(&format!("\"{key}\": true"))
}

fn field_hex_array(line: &str, key: &str) -> Vec<String> {
    let pat = format!("\"{key}\": [");
    let i = line.find(&pat).unwrap_or_else(|| panic!("{key}: missing"));
    let rest = &line[i + pat.len()..];
    let close = rest.find(']').unwrap();
    rest[..close]
        .split('\"')
        .filter(|s| s.len() == 64)
        .map(|s| s.to_string())
        .collect()
}

/// Parse the embedded golden file into KAT descriptors. The parser is
/// deliberately field-order-agnostic on the values it needs; the file's
/// fixed shape (one KAT per line) is pinned by [`GOLDENS_SHA256`].
///
/// Panics on malformed input — the file is content-addressed, so a panic
/// here means the packaged bytes are not the frozen bytes.
pub fn parse_kats(text: &str) -> Vec<Kat> {
    assert!(
        text.contains(&format!(
            "\"spec_version\": \"{}\"",
            crate::spec::SPEC_VERSION
        )),
        "goldens carry the spec version"
    );
    let mut out = Vec::new();
    for line in text.lines() {
        if !line.contains("\"name\":") {
            continue;
        }
        out.push(Kat {
            name: field_str(line, "name"),
            seed: field_num(line, "seed"),
            mode: field_num(line, "mode") as u8,
            n: field_num(line, "n") as usize,
            ticks: field_num(line, "ticks") as u32,
            u: field_num(line, "u") as usize,
            batched: field_bool(line, "batched"),
            final_digest: field_str(line, "final_digest"),
            run_digest: field_str(line, "run_digest"),
            per_universe_final: field_hex_array(line, "per_universe_final"),
            per_universe_run: field_hex_array(line, "per_universe_run"),
        });
    }
    assert_eq!(out.len(), 10, "KAT count frozen at 10");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_goldens_parse() {
        let kats = parse_kats(GOLDENS_TEXT);
        assert_eq!(kats[0].name, "kat01_smoke");
        assert_eq!(kats[9].name, "kat10_batch_cluster");
        assert_eq!(kats[3].u, 64);
        assert!(kats[2].batched && !kats[0].batched);
    }

    #[test]
    fn spec_text_carries_the_frozen_version() {
        assert!(SPEC_TEXT.contains(&format!(
            "Spec version string: `{}`",
            crate::spec::SPEC_VERSION
        )));
        assert!(SPEC_TEXT.contains("SSGPU1"));
    }
}
