//! Regression for 3D Pocket inter-level descents when `stepdown < plunge_height`:
//! stopping the rapid at `prev_z + plunge_height` and feeding vertically down to
//! `prev_z` before starting the helix/ramp/arc preserves the #3671 rapid margin
//! without spanning earlier cut levels above `prev_z` or triggering crossings
//! when a stepped part shifts the entry bore.
//!
//! Provenance: clean-room regression test over `machining3d::pocket3d` and
//! `verify::crossed_pairs`; no vendor material consulted.

use camcraft_motion::approach::Approach;
use camcraft_motion::cl::MoveKind;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::links::{Link, Links};
use camcraft_motion::machining2d::PocketStrategy;
use camcraft_motion::machining3d::{Entry3D, Pocket3DParams, pocket3d};
use camcraft_motion::verify::{Mode, ToolGeom, VerifyContext, Warning, crossed_pairs, verify};

fn pt(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn box_facets(min: [f64; 3], max: [f64; 3]) -> Vec<Triangle> {
    let v = |i: usize| pt([min[0], max[0]][i & 1], [min[1], max[1]][(i >> 1) & 1], [min[2], max[2]][(i >> 2) & 1]);
    let quad = |a: usize, b: usize, c: usize, d: usize| [Triangle::new(v(a), v(b), v(c)), Triangle::new(v(a), v(c), v(d))];
    let mut t = Vec::with_capacity(12);
    for q in [quad(4, 5, 7, 6), quad(0, 2, 3, 1), quad(0, 1, 5, 4), quad(2, 6, 7, 3), quad(1, 3, 7, 5), quad(2, 0, 4, 6)] {
        t.extend(q);
    }
    t
}

/// Compact stepped pocket: base slab Z 0..4 with stepped walls narrowing the
/// cutter-center room at Z 8 and Z 6.6 so consecutive levels shift their entry
/// bores inside the same tight pocket (`center` ~6 x 3.8 mm, `helix_radius` 1.27 mm,
/// `stepdown` 0.7 mm < `plunge_height` 2.0 mm). On unpatched main, inter-level
/// helices start 2.0 mm above `prev_z`, overlap prior levels' descents in Z and XY,
/// exhaust `find_clear_helix`, and fall back to an unchecked crossing zig-zag ramp.
fn stepped_pocket_part() -> (Vec<Triangle>, Region) {
    let mut tris = box_facets([-7.2, -5.2, 0.0], [7.2, 5.2, 4.0]);
    tris.extend(box_facets([5.6, -5.2, 4.0], [7.2, 5.2, 8.0]));
    tris.extend(box_facets([-7.2, -5.2, 4.0], [-5.8, 5.2, 6.6]));
    let fp = Region::new(vec![
        Loop::new(vec![
            Point2::new(-7.2, -5.2),
            Point2::new(7.2, -5.2),
            Point2::new(7.2, 5.2),
            Point2::new(-7.2, 5.2),
        ])
        .expect("footprint loop"),
    ])
    .expect("footprint region");
    (tris, fp)
}

fn params(strategy: PocketStrategy, entry: Entry3D, ramp_to_depth: bool) -> Pocket3DParams {
    let mut links = Links::ROUGH3D;
    links.approach = Approach {
        helix_angle: 3.0,
        helix_pitch: 0.4,
        ramp_angle: 3.0,
        ramp_feed: 150.0,
        plunge_feed: 120.0,
        plunge_height: 2.0,
        ramp_to_depth,
        ..Approach::DEFAULT
    };
    Pocket3DParams {
        pass_start: Default::default(),
        tool_diameter: 6.35,
        stepover: 0.6,
        stock_to_leave: 0.15,
        clearance_z: 22.0,
        top_z: 12.0,
        bottom_z: 4.0,
        stepdown: 0.7,
        feed: 360.0,
        plunge_feed: 120.0,
        climb: true,
        strategy,
        retract_z: Some(17.0),
        entry,
        helix_radius: 1.27,
        optimal_load: 0.15,
        links,
    }
}

/// Count inter-level `prior_plane` retries: `Rapid(x, y, pz + h) -> Plunge(x, y, pz)`
/// followed immediately by a descending non-rapid entry move whose kind matches `is_arm`.
fn count_prior_plane_retries(
    path: &camcraft_motion::cl::Toolpath,
    plunge_height: f64,
    is_arm: impl Fn(&camcraft_motion::cl::Move) -> bool,
) -> usize {
    let same_xy = |a: Point3, b: Point3| (a.x - b.x).abs() < 1e-6 && (a.y - b.y).abs() < 1e-6;
    path.moves
        .windows(3)
        .filter(|w| {
            let (rap, plg, arm) = (&w[0], &w[1], &w[2]);
            rap.kind == MoveKind::Rapid
                && plg.kind == MoveKind::Plunge
                && same_xy(rap.to, plg.from)
                && same_xy(plg.from, plg.to)
                && ((plg.from.z - plg.to.z) - plunge_height).abs() < 1e-3
                && is_arm(arm)
        })
        .count()
}

#[test]
fn small_stepdown_stepped_pocket_has_no_interlevel_crossings_and_keeps_rapid_margin() {
    let (tris, fp) = stepped_pocket_part();
    let tool = ToolGeom {
        radius: 3.175,
        nose_radius: 0.0,
        flute_len: 19.05,
        shank_radius: 3.175,
        shank_len: 30.0,
        holder_radius: 10.0,
        holder_len: 40.0,
    };
    let cx = VerifyContext {
        region: &fp,
        tool: &tool,
        stock_top_z: 12.0,
        clearance_z: 22.0,
        stock: Some(&fp),
        model: Some(&tris),
        plunge_stepdown: Some(0.7),
        gouge_tol: 0.01,
        z_tol: 1e-6,
        mode: Mode::Area,
        ..VerifyContext::default()
    };

    for strategy in [PocketStrategy::Adaptive, PocketStrategy::OffsetRings, PocketStrategy::Waterline] {
        let p = params(strategy, Entry3D::Helix, false);
        let path = pocket3d(&tris, &fp, &p).expect("stepped pocket generates");
        let crossed = crossed_pairs(&path, 0.01);
        assert!(
            crossed.is_empty(),
            "{strategy:?}: expected 0 crossing pairs, got {} ({:?}); notes: {:?}",
            crossed.len(),
            &crossed[..crossed.len().min(5)],
            path.notes
        );
        let blocking: Vec<_> = verify(&path, &cx).into_iter().filter(|w| w.blocks_post()).collect();
        assert!(blocking.is_empty(), "{strategy:?}: blocking warnings: {blocking:?}");
        assert!(
            !path.notes.iter().any(|n| n.contains("shell lifts legs")),
            "{strategy:?}: plain ladder must not emit shell fallback note: {:?}",
            path.notes
        );

        // #3671 rapid margin: once the first level (Z 11.3) has cut, no rapid may
        // descend closer than plunge_height (2.0 mm) to the lowest floor cut so far.
        let mut lowest_cut_z = 12.0_f64;
        for m in &path.moves {
            if m.kind == MoveKind::Rapid && m.to.z < m.from.z {
                let min_rapid = (lowest_cut_z + p.links.approach.plunge_height).min(p.retract_z.unwrap_or(p.clearance_z));
                assert!(
                    m.to.z >= min_rapid - 1e-6,
                    "{strategy:?}: rapid dropped to Z {:.3} below margin {:.3} over floor {:.3}",
                    m.to.z,
                    min_rapid,
                    lowest_cut_z
                );
            } else if m.kind == MoveKind::Feed {
                lowest_cut_z = lowest_cut_z.min(m.to.z);
            }
        }
    }
}

#[test]
fn fallback_zig_never_emits_crossing_under_ramp_to_depth() {
    let (tris, fp) = stepped_pocket_part();
    // Use Entry3D::Ramp with ramp_to_depth = true so every inter-level zig-zag
    // ramp starts at top_z + plunge_height (prior_plane disabled) and would cross
    // prior levels' moves unless try_push_zig rejects it and stands down to fallback.
    let p = params(PocketStrategy::Waterline, Entry3D::Ramp, true);
    let path = pocket3d(&tris, &fp, &p).expect("ramp_to_depth generates");
    let crossed = crossed_pairs(&path, 0.01);
    assert!(crossed.is_empty(), "ramp_to_depth must never emit crossing ramps: {crossed:?}");
    assert!(
        path.notes.iter().any(|n| n.contains("the ramp would cross an earlier cut")),
        "expected crossing ramp to stand down with named fallback note, got {:?}",
        path.notes
    );
    let tool = ToolGeom {
        radius: 3.175,
        nose_radius: 0.0,
        flute_len: 19.05,
        shank_radius: 3.175,
        shank_len: 30.0,
        holder_radius: 10.0,
        holder_len: 40.0,
    };
    let cx = VerifyContext {
        region: &fp,
        tool: &tool,
        stock_top_z: 12.0,
        clearance_z: 22.0,
        stock: Some(&fp),
        model: Some(&tris),
        gouge_tol: 0.01,
        z_tol: 1e-6,
        mode: Mode::Area,
        ..VerifyContext::default()
    };
    let cross_warns: Vec<_> = verify(&path, &cx)
        .into_iter()
        .filter(|w| matches!(w, Warning::Crossing { .. }))
        .collect();
    assert!(cross_warns.is_empty(), "no Crossing warnings expected: {cross_warns:?}");
}

#[test]
fn ramp_arc_and_non_center_cutting_descents_avoid_interlevel_crossings() {
    use camcraft_motion::plunge_law::{Solid, first_solid_plunge};

    let (tris, fp) = stepped_pocket_part();
    let tool = ToolGeom {
        radius: 3.175,
        nose_radius: 0.0,
        flute_len: 19.05,
        shank_radius: 3.175,
        shank_len: 30.0,
        holder_radius: 10.0,
        holder_len: 40.0,
    };
    let cx = VerifyContext {
        region: &fp,
        tool: &tool,
        stock_top_z: 12.0,
        clearance_z: 22.0,
        stock: Some(&fp),
        model: Some(&tris),
        plunge_stepdown: Some(0.7),
        gouge_tol: 0.01,
        z_tol: 1e-6,
        mode: Mode::Area,
        ..VerifyContext::default()
    };

    // Zig-zag Ramp, Diagonal Ramp (`ramp_angle = 0.0`), and Vertical Arc entries.
    for (label, entry, ramp_angle) in [
        ("zig-ramp", Entry3D::Ramp, 3.0),
        ("diag-ramp", Entry3D::Ramp, 0.0),
        ("arc", Entry3D::Arc, 3.0),
    ] {
        let mut p = params(PocketStrategy::Waterline, entry, false);
        p.links.approach.ramp_angle = ramp_angle;
        let path = pocket3d(&tris, &fp, &p).unwrap_or_else(|e| panic!("{label}: {e}"));
        let crossed = crossed_pairs(&path, 0.01);
        assert!(crossed.is_empty(), "{label}: expected 0 crossings, got {:?}", &crossed[..crossed.len().min(5)]);
        let blocking: Vec<_> = verify(&path, &cx).into_iter().filter(|w| w.blocks_post()).collect();
        assert!(blocking.is_empty(), "{label}: blocking warnings: {blocking:?}");
        let retries = count_prior_plane_retries(&path, p.links.approach.plunge_height, |m| {
            m.kind == MoveKind::Feed && m.to.z < m.from.z - 1e-6 && (m.to.x - m.from.x).hypot(m.to.y - m.from.y) > 1e-6
        });
        if label == "zig-ramp" {
            assert!(retries >= 1, "zig-ramp must exercise prior_plane retry, got 0 (notes: {:?})", path.notes);
        }
    }

    // Non-center-cutting tool (`center_cutting = false`): inter-level vertical air
    // approach down to `prev_z` lands on an already-cleared column (never into solid).
    let mut p_ncc = params(PocketStrategy::Waterline, Entry3D::Helix, false);
    p_ncc.links.approach.center_cutting = false;
    let path_ncc = pocket3d(&tris, &fp, &p_ncc).expect("non-center-cutting stepped pocket generates");
    assert!(crossed_pairs(&path_ncc, 0.01).is_empty(), "non-center-cutting must have 0 crossings");
    let blocking: Vec<_> = verify(&path_ncc, &cx).into_iter().filter(|w| w.blocks_post()).collect();
    assert!(blocking.is_empty(), "non-center-cutting blocking warnings: {blocking:?}");
    let solid = Solid { top: 12.0, footprint: Some(&fp) };
    assert_eq!(first_solid_plunge(&path_ncc, 3.175, &solid), None, "non-center-cutting must not plunge into solid");
}

#[test]
fn keep_down_arc_transition_and_entry_keeps_rapid_margin() {
    let (tris, fp) = stepped_pocket_part();
    let tool = ToolGeom {
        radius: 3.175,
        nose_radius: 0.0,
        flute_len: 19.05,
        shank_radius: 3.175,
        shank_len: 30.0,
        holder_radius: 10.0,
        holder_len: 40.0,
    };
    let cx = VerifyContext {
        region: &fp,
        tool: &tool,
        stock_top_z: 12.0,
        clearance_z: 22.0,
        stock: Some(&fp),
        model: Some(&tris),
        plunge_stepdown: Some(0.7),
        gouge_tol: 0.01,
        z_tol: 1e-6,
        mode: Mode::Area,
        ..VerifyContext::default()
    };
    for (retract_z, check_verify) in [(17.0, true), (12.0, false)] {
        for strategy in [PocketStrategy::OffsetRings, PocketStrategy::Adaptive] {
            if !check_verify && strategy != PocketStrategy::OffsetRings {
                continue;
            }
            for (label, entry, transition) in [
                ("arc-transition", Entry3D::Helix, Some(Entry3D::Arc)),
                ("arc-entry", Entry3D::Arc, None),
            ] {
                if !check_verify && label != "arc-transition" {
                    continue;
                }
                let mut p = params(strategy, entry, false);
                p.retract_z = Some(retract_z);
                p.links.level = Link::KeepDown;
                p.links.transition = transition;
                let path = pocket3d(&tris, &fp, &p).unwrap_or_else(|e| panic!("{strategy:?} {label}: {e}"));
                let crossed = crossed_pairs(&path, 0.01);
                assert!(crossed.is_empty(), "{strategy:?} {label} retract={retract_z}: crossed={crossed:?}");
                if check_verify && label == "arc-transition" {
                    let blocking: Vec<_> = verify(&path, &cx).into_iter().filter(|w| w.blocks_post()).collect();
                    assert!(blocking.is_empty(), "{strategy:?} {label} retract={retract_z}: {blocking:?}");
                }
                let mut lowest_cut_z = p.top_z;
                for m in &path.moves {
                    if m.kind == MoveKind::Rapid && m.to.z < m.from.z - 1e-6 {
                        let min_rapid = (lowest_cut_z + p.links.approach.plunge_height)
                            .min(p.retract_z.unwrap_or(p.clearance_z));
                        assert!(
                            m.to.z >= min_rapid - 1e-6,
                            "{strategy:?} {label} retract={retract_z}: rapid from ({:.3}, {:.3}, {:.3}) to ({:.3}, {:.3}, {:.3}) below margin {:.3} over floor {:.3}",
                            m.from.x,
                            m.from.y,
                            m.from.z,
                            m.to.x,
                            m.to.y,
                            m.to.z,
                            min_rapid,
                            lowest_cut_z
                        );
                    } else if m.kind == MoveKind::Feed {
                        lowest_cut_z = lowest_cut_z.min(m.to.z);
                    }
                }
            }
        }
    }
}
