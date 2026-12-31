//! #6304: SolidCraft 0.53.0 and later save the body record as version 5.
//! The reader accepts versions 4 and 5 and refuses the others by name.
//! Both fixtures are our own design `filleted_block.sc` (SolidCraft 0.48.1),
//! saved again by `solidcraft-cli 0.59.0 run --in <copy> --save <fixture>`:
//! the 40 x 30 x 20 block with a 3 mm round and a 2 to 5 mm variable round.
//! The modeller measured 23858.637 mm3.
//! - `filleted_block_0_59.sc`: the copy has the design's "Certify geometry"
//!   setting on (`certify_geometry: true` in document.json, cache removed).
//!   SolidCraft builds every blend with its bound proved and lists no face
//!   as unchecked.
//! - `filleted_block_0_59_fast.sc`: the copy as it is, with the setting off
//!   (SolidCraft's default). The cache lists face 7, the variable round, as
//!   unchecked, and solidcore cannot prove it.
//!
//! Provenance: our own design, saved again by a SolidCraft release for this test.

use camcraft_kernel::machining_mesh::machining_mesh;
use solidcore::kernel::CancelToken;
use solidcore_record::brep::{Surface, VERSION};

use super::import;

/// The modeller's own volume of the design, mm3 (Solidcraft `measure`).
const MODELLER_VOLUME: f64 = 23_858.637_478_691_86;

fn fixture(name: &str) -> Vec<u8> {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../testdata/models")
        .join(name);
    match std::fs::read(&path) {
        Ok(b) => b,
        Err(e) => panic!("{}: {e}", path.display()),
    }
}

#[test]
fn a_certified_design_saved_by_solidcraft_0_59_imports_like_its_0_48_copy() {
    let old = match import(&fixture("filleted_block.sc")) {
        Ok(i) => i,
        Err(e) => panic!("the 0.48.1 design is refused: {e}"),
    };
    let new = match import(&fixture("filleted_block_0_59.sc")) {
        // The fixture is the certified 0.59.0 save (see the header).
        Ok(i) => i,
        Err(e) => panic!("the 0.59.0 design is refused: {e}"),
    };
    println!(
        "old: app {} design {} units {} version {} faces {} volume {}",
        old.app,
        old.design,
        old.units,
        old.solid.record.version,
        old.solid.record.faces.len(),
        old.solid.measure.volume
    );
    println!(
        "new: app {} design {} units {} version {} faces {} volume {}",
        new.app,
        new.design,
        new.units,
        new.solid.record.version,
        new.solid.record.faces.len(),
        new.solid.measure.volume
    );
    assert_eq!(new.app, "0.59.0");
    assert_eq!(new.design, "filleted_block");
    assert_eq!(new.units, "mm");
    assert_eq!(
        new.solid.record.version, 5,
        "the 0.59.0 body record is version 5"
    );
    assert_eq!(
        old.solid.record.version, 4,
        "the 0.48.1 body record is version 4"
    );
    let (a, b) = (new.solid.measure.volume, old.solid.measure.volume);
    assert!(
        (a - MODELLER_VOLUME).abs() < 1e-6 * MODELLER_VOLUME,
        ".sc 0.59 volume {a}, modeller {MODELLER_VOLUME}"
    );
    assert!(
        (a - b).abs() < 1e-6 * b,
        ".sc 0.59 volume {a}, .sc 0.48 volume {b}"
    );
    assert_eq!(
        new.solid.record.faces.len(),
        old.solid.record.faces.len(),
        "the same faces"
    );
    let blends = new
        .solid
        .record
        .faces
        .iter()
        .filter(|f| matches!(f.surface, Surface::Blend { .. }))
        .count();
    assert!(
        blends > 0,
        "the design keeps its variable round as a blend face"
    );
    // The boxes are the block's: each side within 1e-3 mm.
    let want = ([-20.0, -15.0, 0.0], [20.0, 15.0, 20.0]);
    for ax in 0..3 {
        assert!(
            (new.solid.measure.min[ax] - want.0[ax]).abs() < 1e-3,
            "min {:?}",
            new.solid.measure.min
        );
        assert!(
            (new.solid.measure.max[ax] - want.1[ax]).abs() < 1e-3,
            "max {:?}",
            new.solid.measure.max
        );
    }
    // What toolpaths read: the machining meshes of the two saves agree.
    let tol = 0.005;
    let mesh = |s, what: &str| match machining_mesh(s, tol, &CancelToken::new()) {
        Ok(m) => m,
        Err(e) => panic!("the {what} body does not mesh: {e}"),
    };
    let (mn, mo) = (mesh(&new.solid, "0.59.0"), mesh(&old.solid, "0.48.1"));
    println!("mesh new {:?}\nmesh old {:?}", mn.report, mo.report);
    assert_eq!(mn.report.open_sides, 0, "{:?}", mn.report);
    assert!(
        mn.report.deviation.largest() <= tol,
        "{:?}",
        mn.report.deviation
    );
    assert_eq!(
        mn.report.triangles, mo.report.triangles,
        "the same machining mesh"
    );
    assert!(
        (mn.report.volume - mo.report.volume).abs() < 1e-9 * a,
        "mesh volumes {} and {}",
        mn.report.volume,
        mo.report.volume
    );
}

/// SolidCraft built this blend with "Certify geometry" off and solidcore
/// cannot prove it, so the import refuses it by name.
#[test]
fn a_0_59_blend_that_does_not_prove_is_refused_by_name() {
    super::refused(
        "unchecked blend",
        &fixture("filleted_block_0_59_fast.sc"),
        "does not certify its net",
    );
}

#[test]
fn a_body_record_version_above_5_is_refused_by_name() {
    let (record, _) = super::blend::filleted_block();
    let mut body = super::blend::encoded(record);
    // Unsigned integer (tag 4) value 5 of the key "version", per the body
    // binary envelope (docs/native-brep.md): length u32 LE, bytes, tag, u64 LE.
    let mut pattern = 7u32.to_le_bytes().to_vec();
    pattern.extend_from_slice(b"version");
    pattern.push(4u8);
    pattern.extend_from_slice(&(VERSION as u64).to_le_bytes());
    let hits: Vec<usize> = body
        .windows(pattern.len())
        .enumerate()
        .filter(|(_, w)| *w == pattern.as_slice())
        .map(|(i, _)| i)
        .collect();
    assert_eq!(
        hits.len(),
        1,
        "the version-5 pattern occurs {} times, at {:?}",
        hits.len(),
        hits
    );
    let at = hits[0] + pattern.len() - 8;
    body[at..at + 8].copy_from_slice(&(VERSION as u64 + 1).to_le_bytes());
    super::refused(
        "version 6",
        &super::blend::design_with_body(body),
        "unsupported version",
    );
}
