//! #9462: the rows of the raised rapid that #8657 left without a test: the smoothing
//! deviation in the clearance of the protected items, and the limit of the copies.
//! Provenance: our own fixtures and heights; no vendor material consulted.

use super::*;

/// The raised holder ends at Z 115: 90 mm over the tip, which rides at Z 25. The item has a
/// clearance of 1 mm. The later checks add `AVOID_PAD` (0.02 mm) to it, and the control may leave
/// the path by 0.005 mm (tolerance 0.01 mm, half of it). So the underside of the item must stand at
/// 115 + 1 + 0.02 + 0.005 = Z 116.025 or higher. The rows: 116.022 is 0.003 mm short with the
/// deviation (0.002 mm over the clearance without it), 116.03 is 0.005 mm clear. The option of
/// the post is off in the first row and on in the second: the deviation counts in both.
#[test]
fn a_raised_rapid_clears_the_items_with_the_smoothing_deviation() {
    for (on, under, up) in [(false, 116.022, false), (true, 116.022, false), (false, 116.03, true), (true, 116.03, true)] {
        let (world, mut h) = parts(PLAIN);
        if on {
            let options = PostOptions { smoothing: true, ..posting::post_options(&world) };
            h.execute(&world, SetPostOptions::new(&world, options).expect("options"));
        }
        protect(&world, &mut h, &[(p(-1.0, 36.0, under), p(1.0, 60.0, 118.0))]);
        let t = made(&world, &mut h);
        if up {
            assert!(gap(&t).iter().any(|z| (z - 25.0).abs() < 1e-6), "option {on}, Z {under}: {:?}", gap(&t));
        } else {
            stays(&t, &format!("option {on}, Z {under}"));
        }
    }
}

/// A folder of 256 copies is judged one by one. With 257 no rapid rises, as before #8648, and
/// the path says so where a rapid was kept low. The copies stand 400 mm apart along Y, and
/// nothing is in the way. The last row has its rapids at Z 30, over the plane of the lift (Z 25):
/// there is nothing to raise, and the path says nothing.
#[test]
fn more_than_256_copies_keep_the_rapids_low_and_say_so() {
    for (count, retract, rises) in [(256, 22.0, true), (257, 22.0, false), (257, 30.0, false)] {
        let (world, mut h) = parts(Heights(60.0, retract, 20.0, 15.0, 5.0, None));
        let kind = PatternKind::Linear { dir: [0.0, 1.0, 0.0], count, spacing: 400.0 };
        h.execute(&world, CreatePatternFolder::new(&world, &kind, PatternOrder::ByTool, &[OP.to_owned()]).expect("folder"));
        let t = made(&world, &mut h);
        let said = t.notes.iter().any(|n| n.contains("more than 256 places"));
        let left = t.notes.iter().any(|n| n == TAB_LIFT_LEFT);
        if rises {
            assert!(gap(&t).iter().any(|z| (z - 25.0).abs() < 1e-6) && !said && !left, "{count} copies: {:?} {:?}", gap(&t), t.notes);
        } else if retract < 25.0 {
            stays(&t, "257 copies");
            assert!(said, "{:?}", t.notes);
        } else {
            let planes = gap(&t);
            assert!(!planes.is_empty() && planes.iter().all(|z| (z - 30.0).abs() < 1e-6), "{planes:?}");
            assert!(!said && !left, "nothing to raise, nothing said: {:?}", t.notes);
        }
    }
}
