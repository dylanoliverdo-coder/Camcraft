//! #897: the drill table's shape - indexed in material order, windows
//! ordered, the feed rising with diameter and held inside handbook ranges.
//! Provenance: our own tests over our own numbers.

use super::*;

#[test]
fn the_table_is_indexed_in_all_order_and_windows_are_ordered() {
    assert_eq!(DRILL_TABLE.len(), WorkMaterial::ALL.len());
    for m in WorkMaterial::ALL {
        assert_eq!(DRILL_TABLE[m as usize].material, m);
        for tm in ToolMaterial::ALL {
            let w = vc_window(m, tm);
            assert!(w.0 > 0.0 && w.0 < w.1 && w.1 <= 400.0, "{m:?} {w:?}");
        }
        assert!(vc_window(m, ToolMaterial::Carbide).0 > vc_window(m, ToolMaterial::Hss).0, "{m:?}");
        let s = drill_row(m).feed_scale;
        assert!(s > 0.0 && s <= 1.6, "{m:?} {s}");
    }
}

#[test]
fn the_steel_feed_hits_its_anchors_and_rises_with_diameter() {
    for (d, f) in FEED_CURVE {
        let got = reference_feed(d).expect("anchor");
        assert!((got - f).abs() < 1e-12, "{d}: {got}");
    }
    // Between two anchors: halfway from 3 mm (0.04) to 6 mm (0.07).
    assert!((reference_feed(4.5).expect("mid") - 0.055).abs() < 1e-12);
    let mut last = 0.0;
    for i in 1..=600 {
        let d = f64::from(i) * 0.1;
        let f = reference_feed(d).expect("feed");
        assert!(f + 1e-12 >= last && f <= 0.28 + 1e-12, "{d}: {f}");
        last = f;
    }
    // Under the first anchor it falls to zero in proportion; past the
    // last it holds.
    assert!((reference_feed(0.25).expect("small") - 0.0025).abs() < 1e-12);
    assert_eq!(reference_feed(80.0), Some(0.28));
}

#[test]
fn a_diameter_that_makes_no_feed_is_none() {
    for d in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(reference_feed(d), None, "{d}");
        assert_eq!(feed_per_rev(WorkMaterial::MildSteel, ToolMaterial::Hss, d), None, "{d}");
    }
}

#[test]
fn a_six_mm_drill_in_steel_and_aluminium_feeds_as_the_handbook_ranges_say() {
    // Steel, HSS, 6 mm: 0.07 mm/rev; carbide takes 0.8 of it.
    assert!((feed_per_rev(WorkMaterial::MildSteel, ToolMaterial::Hss, 6.0).expect("f") - 0.07).abs() < 1e-12);
    assert!((feed_per_rev(WorkMaterial::MildSteel, ToolMaterial::Carbide, 6.0).expect("f") - 0.056).abs() < 1e-12);
    // Aluminium feeds heavier, stainless lighter, than steel.
    let f = |m| feed_per_rev(m, ToolMaterial::Hss, 6.0).expect("f");
    assert!(f(WorkMaterial::Aluminium6061) > f(WorkMaterial::MildSteel));
    assert!(f(WorkMaterial::Stainless304) < f(WorkMaterial::MildSteel));
    // Every row stays inside 0.005 to 0.45 mm/rev from 1 to 50 mm.
    for m in WorkMaterial::ALL {
        for d in [1.0, 3.0, 6.0, 12.0, 25.0, 50.0] {
            for tm in ToolMaterial::ALL {
                let f = feed_per_rev(m, tm, d).expect("f");
                assert!((0.005..=0.45).contains(&f), "{m:?} {d} {f}");
            }
        }
    }
}
