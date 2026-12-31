//! #6575: a SolidCraft design in cm, m, in or ft imports its final body at
//! its true size. SolidCraft keeps the bodies in millimetres whatever the
//! design unit, so the reader reads the body as stored. Each fixture
//! `testdata/models/design_units_<unit>.sc` is the same 1 x 2 x 3 in box at
//! the origin, in a design whose unit is <unit>: 25.4 x 50.8 x 76.2 mm.
//! Provenance: our own designs, made for this test with solidcraft-cli
//! 0.50.0 (`document.units`, then `solid.box` with "1 in", "2 in", "3 in").

use super::import;

const UNITS: [&str; 4] = ["in", "cm", "m", "ft"];
const MAX_MM: [f64; 3] = [25.4, 50.8, 76.2];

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
fn a_design_in_each_other_design_unit_imports_at_its_true_size() {
    for unit in UNITS {
        let i = match import(&fixture(&format!("design_units_{unit}.sc"))) {
            Ok(i) => i,
            Err(e) => panic!("{unit}: {e}"),
        };
        assert_eq!(i.units, unit);
        assert_eq!(i.solid.name, "Body1");
        let (lo, hi) = (i.solid.measure.min, i.solid.measure.max);
        for a in 0..3 {
            assert!(lo[a].abs() < 1e-6, "{unit}: min {lo:?}, want the origin");
            assert!(
                (hi[a] - MAX_MM[a]).abs() < 1e-6,
                "{unit}: max {hi:?}, want {MAX_MM:?} mm"
            );
        }
        let volume = MAX_MM[0] * MAX_MM[1] * MAX_MM[2];
        assert!(
            (i.solid.measure.volume - volume).abs() < 1e-6 * volume,
            "{unit}: volume {} mm3, want {volume}",
            i.solid.measure.volume
        );
    }
}
