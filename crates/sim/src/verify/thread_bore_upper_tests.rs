//! #10167: upper feature wall/underside refusal above `top` and slow-cone
//! radius-drift refusal across manifold seams (through and blind bores).
//!
//! Provenance: clean-room synthetic mesh fixtures over our solid law.

use super::*;

fn law_r(faces: &[Triangle], bore: ThreadBore, m: Move, radius: f64, flute: f64, shank: f64, holder: f64) -> Vec<Warning> {
    let geom = ToolGeom { radius, nose_radius: 0.0, flute_len: flute, shank_radius: shank, shank_len: 4.0, holder_radius: holder, holder_len: 20.0 };
    let path = Toolpath { moves: vec![m], ..Toolpath::default() };
    solid_hits_threaded(&path, faces, &Cutter::flat(&geom), &SolidLaw { step: 0.25, allow: 0.01, hole_walls: false }, &[], &[bore])
}

#[test]
fn an_upper_feature_wall_above_entry_is_refused_for_through_and_blind_bores() {
    let sti = ThreadBore { xy: Point2::new(0.0, 0.0), minor: 1.5648, major: 1.8354, top: 20.0, exit: Some(12.0), opening_floor: None, wall: None, insert: Some(1.5) };
    let blind = ThreadBore { exit: None, opening_floor: Some(12.0), ..sti };
    let blind_no_floor = ThreadBore { exit: None, opening_floor: None, ..sti };
    // On the band of the circle: only the height refuses it.
    let upper_tri = Triangle::new(Point3::new(1.55, 0.0, 20.0), Point3::new(1.55, 0.0, 32.0), Point3::new(1.55 * 0.999, 0.1, 32.0));
    for b in [sti, blind, blind_no_floor] {
        assert_eq!(b.reach(&upper_tri), None, "upper vertical wall above top must not be excused");
    }

    let add_block = |tris: &mut Vec<Triangle>, r: f64, z0: f64, z1: f64| {
        let mut p = Plate(Vec::new());
        p.band((r, z1), (6.0, z1), |_| UP);
        p.band((r, z1), (r, z0), |a| Point3::new(-a.cos(), -a.sin(), 0.0));
        p.band((6.0, z1), (6.0, z0), |a| Point3::new(a.cos(), a.sin(), 0.0));
        p.band((r, z0), (6.0, z0), |_| DOWN);
        tris.extend(p.0);
    };
    let mut upper_and_ear = Vec::new();
    add_block(&mut upper_and_ear, 1.5, 12.0, 20.0);
    add_block(&mut upper_and_ear, 1.6, 20.0, 32.0);
    let m3_tool = 0.9;
    let r = sti.major - m3_tool;
    let helix_upper = Move::new(MoveKind::Feed, Point3::new(r, 0.0, 18.0), Point3::new(0.0, r, 18.125), Some(300.0))
        .with_arc(Point2::new(0.0, 0.0), true);
    for b in [sti, blind, blind_no_floor] {
        assert!(!law_r(&upper_and_ear, b, helix_upper, m3_tool, 15.0, 0.5, 0.5).is_empty(), "upper D3.2 plate must be refused");
    }

    let mut two_bodies_same_r = Vec::new();
    add_block(&mut two_bodies_same_r, 1.5, 12.0, 20.0);
    add_block(&mut two_bodies_same_r, 1.5, 20.0, 32.0);
    assert!(!law_r(&two_bodies_same_r, sti, helix_upper, m3_tool, 15.0, 0.5, 0.5).is_empty(), "separate upper body at same radius must be refused");

    let mut ear_only = Vec::new();
    add_block(&mut ear_only, 1.5, 12.0, 20.0);
    assert_eq!(law_r(&ear_only, sti, helix_upper, m3_tool, 15.0, 0.5, 0.5), Vec::new(), "ear alone stays clean");
    let mut wide_upper = ear_only;
    add_block(&mut wide_upper, 1.9, 20.0, 32.0);
    assert_eq!(law_r(&wide_upper, sti, helix_upper, m3_tool, 15.0, 0.5, 0.5), Vec::new(), "wide upper plate stays clean");
}

#[test]
fn an_upper_plate_underside_above_entry_is_refused_while_sloped_entry_stays_clean() {
    let sti = ThreadBore { xy: Point2::new(0.0, 0.0), minor: 1.5648, major: 1.8354, top: 20.0, exit: Some(12.0), opening_floor: None, wall: None, insert: Some(1.5) };
    let (a, b) = (
        Point3::new(1.5, 0.0, 24.0),
        Point3::new(1.5 * (std::f64::consts::TAU / 96.0).cos(), 1.5 * (std::f64::consts::TAU / 96.0).sin(), 24.0),
    );
    let underside = Triangle::new(a, Point3::new(4.0, 0.0, 24.0), b);
    assert_eq!(sti.reach(&underside), None, "underside facet at Z24 above top Z20 must not be excused");
    let sloped_entry = Triangle::new(
        Point3::new(1.5, 0.0, 20.0),
        Point3::new(1.5 * (std::f64::consts::TAU / 96.0).cos(), 1.5 * (std::f64::consts::TAU / 96.0).sin(), 20.0),
        Point3::new(4.0, 0.0, 21.0),
    );
    assert!(sti.reach(&sloped_entry).is_some(), "sloped entry face rising from Z20 must stay excused");
}

#[test]
fn straight_hole_with_entry_declared_under_mouth_stays_clean_across_splits() {
    let sti_through = ThreadBore { xy: Point2::new(0.0, 0.0), minor: 1.5648, major: 1.8354, top: 18.0, exit: Some(8.0), opening_floor: None, wall: None, insert: Some(1.5) };
    let sti_blind = ThreadBore { exit: None, opening_floor: Some(8.0), ..sti_through };
    let m3_tool = 0.9;
    let r = sti_through.major - m3_tool;
    let helix_mouth = Move::new(MoveKind::Feed, Point3::new(r, 0.0, 17.5), Point3::new(0.0, r, 17.625), Some(300.0))
        .with_arc(Point2::new(0.0, 0.0), true);

    let make_split = |seam: Option<f64>| {
        let mut p = Plate(Vec::new());
        p.band((1.5, 20.0), (6.0, 20.0), |_| UP);
        if let Some(s) = seam {
            p.band((1.5, 20.0), (1.5, s), |a| Point3::new(-a.cos(), -a.sin(), 0.0));
            p.band((1.5, s), (1.5, 8.0), |a| Point3::new(-a.cos(), -a.sin(), 0.0));
        } else {
            p.band((1.5, 20.0), (1.5, 8.0), |a| Point3::new(-a.cos(), -a.sin(), 0.0));
        }
        p.band((6.0, 20.0), (6.0, 8.0), |a| Point3::new(a.cos(), a.sin(), 0.0));
        p.band((1.5, 8.0), (6.0, 8.0), |_| DOWN);
        p.0
    };
    for seam in [None, Some(18.0), Some(18.05), Some(17.9)] {
        let faces = make_split(seam);
        for b in [sti_through, sti_blind] {
            assert_eq!(law_r(&faces, b, helix_mouth, m3_tool, 0.4, 0.5, 0.5), Vec::new(), "short-flute split {seam:?} must stay clean");
        }
    }
    let at_top_through = ThreadBore { top: 20.0, ..sti_through };
    let at_top_blind = ThreadBore { top: 20.0, ..sti_blind };
    for seam in [None, Some(19.95), Some(18.0)] {
        let faces = make_split(seam);
        for b in [at_top_through, at_top_blind] {
            assert_eq!(law_r(&faces, b, helix_mouth, m3_tool, 4.0, 0.5, 0.5), Vec::new(), "top=20 split {seam:?} must stay clean");
        }
    }
}

#[test]
fn slow_cone_drift_to_wider_wall_is_refused_below_exit_and_above_entry() {
    let sti = ThreadBore { xy: Point2::new(0.0, 0.0), minor: 1.5648, major: 1.8354, top: 20.0, exit: Some(12.0), opening_floor: None, wall: None, insert: Some(1.5) };
    let m3_tool = 0.9;
    let r = sti.major - m3_tool;
    let lower_cone = plate_through(&[(1.5, 20.0), (1.5, 12.0), (1.575, 11.24), (1.575, 0.0)], 3.0);
    let helix_low = Move::new(MoveKind::Feed, Point3::new(r, 0.0, 9.5), Point3::new(0.0, r, 9.625), Some(300.0))
        .with_arc(Point2::new(0.0, 0.0), true);
    assert!(!law_r(&lower_cone, sti, helix_low, m3_tool, 3.0, 0.5, 0.5).is_empty(), "slow cone below exit must refuse lower wall");

    let mut profile = vec![(1.5, 20.0), (1.5, 12.0)];
    for step in 1..=10 {
        let frac = step as f64 / 10.0;
        profile.push((1.5 + 0.075 * frac, 12.0 - 0.76 * frac));
    }
    profile.push((1.575, 0.0));
    let multi_cone = plate_through(&profile, 3.0);
    assert!(!law_r(&multi_cone, sti, helix_low, m3_tool, 3.0, 0.5, 0.5).is_empty(), "multi-ring slow cone must refuse lower wall");

    let mut upper_cone = Plate(Vec::new());
    upper_cone.band((1.575, 32.0), (6.0, 32.0), |_| UP);
    upper_cone.band((1.575, 32.0), (1.575, 20.76), |a| Point3::new(-a.cos(), -a.sin(), 0.0));
    upper_cone.band((1.575, 20.76), (1.5, 20.0), |a| Point3::new(-a.cos(), -a.sin(), 0.0));
    upper_cone.band((1.5, 20.0), (1.5, 12.0), |a| Point3::new(-a.cos(), -a.sin(), 0.0));
    upper_cone.band((6.0, 32.0), (6.0, 12.0), |a| Point3::new(a.cos(), a.sin(), 0.0));
    upper_cone.band((1.5, 12.0), (6.0, 12.0), |_| DOWN);
    let helix_hi = Move::new(MoveKind::Feed, Point3::new(r, 0.0, 21.5), Point3::new(0.0, r, 21.625), Some(300.0))
        .with_arc(Point2::new(0.0, 0.0), true);
    assert!(!law_r(&upper_cone.0, sti, helix_hi, m3_tool, 3.0, 0.5, 0.5).is_empty(), "slow cone above entry must refuse upper wall");
}
