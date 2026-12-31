//! #8330 and #8795 together: the ramp on the rounded ring and the feed back
//! to a stay-down arc, where one of them alone leaves a cut that is too
//! deep; the same descents beside a "Do not touch" item; and the named
//! stand-ins. No feed cuts deeper than one stepdown.
//!
//! Provenance: the test rows on PR #8337 and PR #8824, our own fixtures and
//! the height map of `contour_blend_ramp`; no vendor material consulted.
//!
//! Gate map: covers camcraft_motion::machining2d (contour, contour_link,
//! contour_way_cut, contour_stay_ramp, contour_avoid_emit).

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::Region;
use camcraft_motion::links::Links;
use camcraft_motion::machining2d::{ContourParams, Lead, Side, contour, contour_avoid};

use super::contour_blend_arc::{arc_params, box_item};
use super::contour_blend_ramp::{assert_one_stepdown, frame, keep_down, l_shape, lifts, params, ring};

/// A through hole of `w` x `h` mm, cut inside.
fn hole(w: f64, h: f64) -> Region {
    let (x, y) = (w * 0.5, h * 0.5);
    Region::new(vec![ring(&[(-x, -y), (x, -y), (x, y), (-x, y)])]).expect("hole")
}

/// `p` with a tool that may not plunge, and a ramp at `angle` degrees.
fn no_plunge(mut p: ContourParams, angle: f64) -> ContourParams {
    p.links.approach.center_cutting = false;
    p.links.ramp_angle = angle;
    p
}

/// The levels whose stay-down ramp onto the ring in the hole was refused,
/// read from their notes ("no stay-down ramp onto Z .. on the ring at (x, y)").
fn refused_levels(t: &Toolpath) -> Vec<f64> {
    const SAID: &str = "no stay-down ramp onto Z ";
    let mut out = Vec::new();
    for n in t.notes.iter().filter_map(|n| n.split_once(SAID).map(|(_, r)| r)) {
        let num = |s: &str| s.trim().parse::<f64>().expect("a number in the note");
        let (z, rest) = n.split_once(" on the ring at (").expect("the ring's seam");
        let (x, rest) = rest.split_once(',').expect("x");
        let (y, _) = rest.split_once(')').expect("y");
        if num(x).abs() < 17.0 && num(y).abs() < 17.0 {
            out.push(num(z));
        }
    }
    out.sort_by(f64::total_cmp);
    out.dedup();
    out
}

/// #8800: each refused level of the ring in the hole goes up to the retract
/// plane or higher before it cuts below the level above. A refused ramp
/// falls back to the entry from above; were the refusal ignored, the tool
/// would feed one stepdown down along the ring's first segment, and the
/// note would still say that it retracts.
fn assert_each_refused_level_lifts(t: &Toolpath, p: &ContourParams, case: &str) {
    // The cut levels below the top, one stepdown apart, ending at Bottom Z.
    let mut levels: Vec<f64> = (1..).map(|k| p.top_z - f64::from(k) * p.stepdown).take_while(|&z| z > p.bottom_z + 1e-6).collect();
    levels.push(p.bottom_z);
    let (levels, retract) = (&levels[..], p.retract_z);
    let refused = refused_levels(t);
    assert!(!refused.is_empty(), "{case}: a level of the hole is refused: {:?}", t.notes);
    let in_hole = |x: f64, y: f64| x.abs() < 17.0 && y.abs() < 17.0;
    let (mut level, mut lifted, mut checked) = (f64::INFINITY, true, Vec::new());
    for (i, m) in t.moves.iter().enumerate().filter(|(_, m)| in_hole(m.to.x, m.to.y)) {
        if m.to.z >= retract - 1e-6 {
            lifted = true;
        }
        let below = levels.iter().copied().filter(|&z| z < level - 1e-6).fold(f64::NEG_INFINITY, f64::max);
        let on_level = levels.iter().any(|&z| (m.to.z - z).abs() < 1e-6);
        if m.kind == MoveKind::Feed && m.from.z == m.to.z && on_level {
            level = level.min(m.to.z);
            lifted = false;
        } else if m.kind != MoveKind::Rapid && level.is_finite() && m.to.z < level - 1e-6 && refused.iter().any(|&z| (z - below).abs() < 1e-3) {
            assert!(lifted, "{case}: move {i} {:?} -> {:?} cuts below Z {level:.3} with no lift since that level", m.from, m.to);
            if !checked.contains(&below.to_bits()) {
                checked.push(below.to_bits());
            }
        }
    }
    assert_eq!(checked.len(), refused.len(), "{case}: each refused level {refused:?} is entered");
}

/// Row A, and the refusal of the "Do not touch" emitter: a ramp that needs
/// more than 64 laps lifts, by name, and the item far away changes nothing.
/// At Bottom Z 26 the last step is short and its ramp fits; at Bottom Z 24.5
/// it is a full stepdown too, so two levels in a row are refused.
#[test]
fn a_refused_ramp_lifts_the_same_way_beside_a_do_not_touch_item() {
    let angle = (4.0_f64 / (64.0 * 112.0 - 1.0)).atan().to_degrees();
    let far = box_item([200.0, 0.0, 10.0], [204.0, 4.0, 30.0]);
    for (bottom_z, refused) in [(26.0, vec![28.5]), (24.5, vec![24.5, 28.5])] {
        for (lead, climb) in [Lead::None, Lead::Linear { length: 5.0 }].into_iter().flat_map(|l| [(l, true), (l, false)]) {
            let links = Links { ramp_angle: angle, ..keep_down(Entry3D::Ramp) };
            let p = ContourParams { lead, climb, bottom_z, ..params(Entry3D::Ramp, true, links) };
            let row = format!("Bottom Z {bottom_z}, {lead:?}, climb {climb}");
            let plain = contour(&frame(), &p).expect("a legal contour");
            let beside = contour_avoid(&frame(), &p, &far).expect("a legal contour");
            for (name, t) in [("plain", &plain), ("Do not touch", &beside)] {
                let case = format!("{name}, {row}");
                assert!(t.notes.iter().any(|n| n.contains("rounded corners is too short")), "{case}: {:?}", t.notes);
                assert!(t.is_chained() && t.all_finite(), "{case}");
                assert_one_stepdown(t, &case);
                assert_eq!(refused_levels(t), refused, "{case}: the refused levels");
                assert_each_refused_level_lifts(t, &p, &case);
            }
            assert!(lifts(&plain) > 0, "{row}: the level lifts");
            assert_eq!(lifts(&beside), lifts(&plain), "{row}: the same retracts beside the item");
        }
    }
}

/// Row B: where the first arc is a ramp instead, the ramp leaves the corners
/// standing, and the next arc must not feed back through them.
#[test]
fn an_arc_after_a_ramp_on_the_rounded_ring_cuts_one_stepdown() {
    for angle in [1.0, 3.0, 20.0] {
        for (w, h) in [(12.0, 12.0), (14.0, 14.0), (12.0, 18.0)] {
            for bottom in [26.0, 24.5] {
                let p = no_plunge(arc_params(true, Lead::Arc { radius: 2.0 }, bottom), angle);
                let t = contour(&hole(w, h), &p).expect("a legal contour");
                assert_one_stepdown(&t, &format!("hole {w} x {h}, ramp {angle} deg, Bottom Z {bottom}"));
            }
        }
    }
}

/// Row B2: a hole with no room for the arc, and a tool that may not plunge:
/// the ramp that stands in runs on the rounded ring.
#[test]
fn the_ramp_that_stands_in_for_an_arc_cuts_one_stepdown() {
    let mut ramped = 0;
    for (w, h) in [(8.0, 8.0), (8.0, 14.0), (10.0, 10.0), (12.0, 12.0), (18.0, 24.0)] {
        for lead in [Lead::None, Lead::Arc { radius: 1.5 }] {
            let p = no_plunge(arc_params(true, lead, 28.5), 20.0);
            let t = contour(&hole(w, h), &p).expect("a legal contour");
            assert_one_stepdown(&t, &format!("hole {w} x {h}, {lead:?}"));
            ramped += usize::from(t.notes.iter().any(|n| n.contains("ramped along the ring instead")));
        }
    }
    assert!(ramped > 0, "the rows reach the ramp that stands in");
}

/// Row C: an item near the inside corner that Blend turns rounds, with its
/// top at each level and between two of them.
#[test]
fn a_ramp_beside_an_item_near_the_rounded_corner_cuts_one_stepdown() {
    for gap in [5.5, 8.0, 12.0] {
        for top in [27.0, 30.0, 32.5, 36.0] {
            for climb in [true, false] {
                let at = 3.0 + gap * 0.5_f64.sqrt();
                let item = box_item([at, at, 10.0], [at + 4.0, at + 4.0, top]);
                let p = ContourParams { climb, side: Side::Outside, ..params(Entry3D::Ramp, true, keep_down(Entry3D::Ramp)) };
                let t = contour_avoid(&l_shape(), &p, &item).expect("a legal contour");
                assert_one_stepdown(&t, &format!("item at {gap} mm, top Z {top}, climb {climb}"));
            }
        }
    }
}

/// A star whose thin last level has no arc with a cut chord: the stand-in
/// takes over, and the note names the uncut stock.
#[test]
fn the_stand_in_for_an_arc_names_the_uncut_stock() {
    let pts: Vec<(f64, f64)> = (0..10)
        .map(|i| {
            let (r, a) = (if i % 2 == 0 { 20.0 } else { 11.0 }, f64::from(i) * 36.0_f64.to_radians());
            (r * a.cos(), r * a.sin())
        })
        .collect();
    let star = Region::new(vec![ring(&pts)]).expect("star");
    for (plunges, stand_in) in [(true, "plunged on the ring there"), (false, "ramped along the ring instead")] {
        let mut p = arc_params(true, Lead::Linear { length: 1.5 }, 25.4);
        p.links.approach.center_cutting = plunges;
        let t = contour(&star, &p).expect("a legal contour");
        assert!(
            t.notes.iter().any(|n| n.contains("left more than one stepdown of stock on the arc's lead chord") && n.contains(stand_in)),
            "{stand_in}: {:?}",
            t.notes
        );
        assert_one_stepdown(&t, stand_in);
    }
}
