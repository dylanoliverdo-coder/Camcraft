//! Pins of the multi-axis Deburr (#1894): the flank lies on the
//! chamfer plane, steep edges break, Axis4 keeps the rotary plane, and
//! the holder escape tilts or refuses by name.

use crate::cl::{MoveKind, Toolpath};
use crate::finishing3d::{deburr, DeburrBreak, DeburrEdges, DeburrParams, UnreachableEdges};
use crate::geometry::{cube, Point3, Triangle};
use crate::machining2d::GenError;

use super::avoid::{shank_hits_at, Shank};
use super::deburr_axis::{multiaxis_deburr, multiaxis_deburr_with_obstacles, AxisDeburrParams, DeburrBand, DeburrObstacle};
use super::deburr_pose::DeburrAxisMode;

fn boxy() -> Vec<Triangle> {
    cube(Point3::ZERO, Point3::new(40.0, 40.0, 15.0)).facets.to_vec()
}

fn base() -> DeburrParams {
    DeburrParams {
        width: 0.5,
        tip_angle_deg: 90.0,
        clearance_z: 30.0,
        top_z: 15.0,
        bottom_z: 1.0,
        feed: 400.0,
        plunge_feed: 100.0,
        min_edge_angle_deg: 0.0,
        exclude_holes: false,
        hole_min_diameter: 0.0,
        hole_max_diameter: 0.0,
        unreachable: UnreachableEdges::SkipWithNote,
        sizing: DeburrBreak::default(),
    }
}

fn params(mode: DeburrAxisMode, max_tilt_deg: f64) -> AxisDeburrParams {
    AxisDeburrParams {
        base: base(),
        mode,
        lead_deg: 0.0,
        lag_deg: 0.0,
        max_tilt_deg,
        tool_diameter: 6.0,
        shank: None,
        bands: None,
        rotary: Point3::new(1.0, 0.0, 0.0),
    }
}

fn run(facets: &[Triangle], p: &AxisDeburrParams) -> Result<Toolpath, GenError> {
    multiaxis_deburr(facets, p, &DeburrEdges::default())
}

fn feeds(path: &Toolpath) -> impl Iterator<Item = (Point3, [f64; 3])> + '_ {
    path.moves.iter().filter(|m| m.kind == MoveKind::Feed).filter_map(|m| Some((m.to, m.axis?)))
}

#[test]
fn level_top_edge_stands_the_axis_upright_on_the_3d_chamfer_line() {
    // A 90-deg cone on the 90-deg top-front edge (y = 0, z = 15): the
    // natural pose is vertical, and the tip stands on the 3D Deburr's
    // chamfer line z - y = 15 - s, s = w / (2 sin 45).
    let path = run(&boxy(), &params(DeburrAxisMode::Axis5, 30.0)).expect("the box breaks");
    let s = 0.5 / (2.0 * 45f64.to_radians().sin());
    let front: Vec<_> = feeds(&path).filter(|(p, _)| p.y < 0.0 && p.z > 10.0 && p.x > 1.0 && p.x < 39.0).collect();
    assert!(!front.is_empty(), "the top-front edge is ridden");
    for (p, a) in front {
        assert!((a[2] - 1.0).abs() < 1e-9, "upright axis on a level 90-deg edge, got {a:?}");
        assert!((p.z - p.y - (15.0 - s)).abs() < 1e-9, "tip on the chamfer line, got {p:?}");
    }
}

#[test]
fn vertical_corner_edges_break_where_the_3d_deburr_skips_them() {
    let flat = deburr(&boxy(), &base()).expect("the 3D ride runs");
    assert!(flat.notes.iter().any(|n| n.contains("steeper than the cone's flank")), "{:?}", flat.notes);
    assert!(flat.breaks.iter().all(|b| b.edge.windows(2).all(|w| (w[1].z - w[0].z).abs() < 1e-9)));

    let path = run(&boxy(), &params(DeburrAxisMode::Axis5, 45.0)).expect("the tilted ride runs");
    let vertical = path.breaks.iter().filter(|b| b.edge.windows(2).all(|w| (w[1].z - w[0].z).abs() > 1e-6)).count();
    assert_eq!(vertical, 4, "each vertical corner edge declares a framed break");
    for b in &path.breaks {
        assert!(b.is_sane() && b.volume.is_some(), "a framed, sane break: {b:?}");
    }
    // The tilt on a vertical edge is the most upright one inside the cap.
    let tilted = feeds(&path).filter(|(_, a)| a[2] < 0.99).collect::<Vec<_>>();
    assert!(!tilted.is_empty());
    assert!(tilted.iter().all(|(_, a)| a[2] > 0.5), "a vertical edge leans the axis well up");
}

#[test]
fn axis4_keeps_every_axis_in_the_rotary_plane_and_skips_the_corners() {
    let path = run(&boxy(), &params(DeburrAxisMode::Axis4, 45.0)).expect("the rotary ride runs");
    let n = path.moves.iter().filter_map(|m| m.axis).inspect(|a| assert!(a[0].abs() < 1e-9, "axis off the YZ plane: {a:?}")).count();
    assert!(n > 0);
    assert!(path.notes.iter().any(|m| m.contains("no pose inside the max tilt, the rotary plane")), "{:?}", path.notes);
}

#[test]
fn skipped_stretches_count_on_the_path_and_a_complete_ride_counts_zero() {
    // #5942: Axis4 has no pose for the vertical corners and skips them.
    let skip = run(&boxy(), &params(DeburrAxisMode::Axis4, 45.0)).expect("the rotary ride runs");
    assert!(skip.skipped > 0, "the corner stretches are counted: {:?}", skip.notes);
    let whole = run(&boxy(), &params(DeburrAxisMode::Axis5, 45.0)).expect("the tilted ride runs");
    assert_eq!(whole.skipped, 0, "every stretch has a pose: {:?}", whole.notes);
}

#[test]
fn axis4_about_y_keeps_every_axis_square_to_the_stated_rotary() {
    // #3568: a B rotary about Y. A 60-deg cone leans 15 deg on the
    // top edges along Y (in the XZ plane); the edges along X need A.
    let mut p = params(DeburrAxisMode::Axis4, 45.0);
    p.base.tip_angle_deg = 60.0;
    p.rotary = Point3::new(0.0, 1.0, 0.0);
    let path = run(&boxy(), &p).expect("the B ride runs");
    let axes: Vec<[f64; 3]> = path.moves.iter().filter_map(|m| m.axis).collect();
    assert!(axes.iter().all(|a| a[1].abs() < 1e-9), "an axis off the XZ plane: {axes:?}");
    assert!(axes.iter().any(|a| a[0].abs() > 0.1), "the ride leans about Y: {axes:?}");
}

#[test]
fn a_rotary_axis_that_is_not_unit_is_refused_at_the_door() {
    let mut p = params(DeburrAxisMode::Axis4, 45.0);
    p.rotary = Point3::new(0.0, 0.0, 0.0);
    let err = run(&boxy(), &p).expect_err("no rotary line");
    assert!(format!("{err:?}").contains("unit Axis4 rotary axis"), "{err:?}");
}

#[test]
fn axis4_keeps_the_tangent_upright_pose_whatever_the_last_bit_of_the_half_angle() {
    // #6305: a level 90-deg edge along Y under a 90-deg cone and an A
    // axis about X. The upright axis is the one rotary-plane pose: a
    // tangent root `q = sin(h) n.x / (cos(h) |c.x|) = 1`. The window
    // mouth's walls give `n.x` one ulp above `|c.x|`; glibc and macOS
    // round sin(45) one ulp under cos(45), the MSVC runtime rounds it
    // equal, and `q` came out one ulp past 1 there. The cross carries
    // those bits and the half-angle is swept a few ulps each way.
    use super::deburr_pose::{Cross, Lean};
    let s = std::f64::consts::FRAC_1_SQRT_2;
    let c = f64::from_bits(s.to_bits() - 1);
    let cr = Cross { o1: Point3::new(-0.5, 0.0, -0.5), c: Point3::new(-c, 0.0, c), n: Point3::new(s, 0.0, s), wedge_deg: 90.0 };
    let t = Point3::new(0.0, 1.0, 0.0);
    let quarter = 45f64.to_radians();
    for ulps in -4i64..=4 {
        let half = f64::from_bits(quarter.to_bits().wrapping_add_signed(ulps));
        let lean = Lean { mode: DeburrAxisMode::Axis4, half, flank: 3.0 / half.sin(), lean: 0.0, max_tilt_deg: 85.0, rotary: Point3::new(1.0, 0.0, 0.0) };
        let poses = lean.candidates(&cr, t, cr.chord(1.0));
        let first = poses.first().unwrap_or_else(|| panic!("half {half:e} ({ulps} ulps) drops the upright pose"));
        assert!((first.a[2] - 1.0).abs() < 1e-9, "half {half:e}: upright, got {:?}", first.a);
        assert!(first.a[0].abs() < 1e-9, "half {half:e}: in the rotary plane, got {:?}", first.a);
    }
    // Control: a real miss of the rotary plane still has no pose. Tip
    // the edge's cross 1 deg about Y and no axis square to X lays the
    // flank on it.
    let (sn, cs) = 46f64.to_radians().sin_cos();
    let tipped = Cross { c: Point3::new(-cs, 0.0, sn), n: Point3::new(sn, 0.0, cs), ..cr };
    let lean = Lean { mode: DeburrAxisMode::Axis4, half: quarter, flank: 3.0 / quarter.sin(), lean: 0.0, max_tilt_deg: 85.0, rotary: Point3::new(1.0, 0.0, 0.0) };
    assert!(lean.candidates(&tipped, t, cr.chord(1.0)).is_empty(), "a 1-deg miss of the rotary plane stays refused");
}

#[test]
fn refuse_names_the_unreachable_corner_edges() {
    let mut p = params(DeburrAxisMode::Axis4, 45.0);
    p.base.unreachable = UnreachableEdges::Refuse;
    let err = run(&boxy(), &p).expect_err("the vertical corners have no rotary-plane pose");
    assert!(format!("{err:?}").contains("set to Refuse"), "{err:?}");
}

#[test]
fn lead_beyond_the_tilt_cap_is_refused_at_the_door() {
    let mut p = params(DeburrAxisMode::Axis5, 10.0);
    p.lead_deg = 20.0;
    let err = run(&boxy(), &p).expect_err("lean outside the cap");
    assert!(format!("{err:?}").contains("lead minus lag"), "{err:?}");
}

/// A plate with a tall post in front of its top-front edge, and a tool
/// whose holder stands over the post when the axis is upright.
fn plate_and_post() -> (Vec<Triangle>, AxisDeburrParams) {
    let mut f = cube(Point3::ZERO, Point3::new(40.0, 40.0, 10.0)).facets.to_vec();
    f.extend(cube(Point3::new(18.0, -12.0, 0.0), Point3::new(22.0, -8.0, 60.0)).facets.iter().copied());
    let mut p = params(DeburrAxisMode::Axis5, 0.0);
    p.base.top_z = 10.0;
    p.base.clearance_z = 70.0;
    p.shank = Some(Shank { flute_len: 8.0, shank_r: 4.0, shank_len: 12.0, holder_r: 8.0, holder_len: 40.0 });
    (f, p)
}

#[test]
fn the_holder_over_a_post_refuses_by_name_without_tilt() {
    let (f, mut p) = plate_and_post();
    p.base.unreachable = UnreachableEdges::Refuse;
    let err = run(&f, &p).expect_err("no tilt room past the post");
    let msg = format!("{err:?}");
    assert!(msg.contains("blocked by the shank or holder") && !msg.contains("; 0 blocked"), "{msg}");
}

#[test]
fn the_holder_tilts_clear_of_the_post_inside_the_cap() {
    let (f, mut p) = plate_and_post();
    p.max_tilt_deg = 60.0;
    let path = run(&f, &p).expect("the escape finds room");
    let sh = p.shank.expect("a shank");
    let boxes: Vec<[f64; 6]> = f
        .iter()
        .map(|t| {
            [
                t.a.x.min(t.b.x.min(t.c.x)),
                t.a.y.min(t.b.y.min(t.c.y)),
                t.a.z.min(t.b.z.min(t.c.z)),
                t.a.x.max(t.b.x.max(t.c.x)),
                t.a.y.max(t.b.y.max(t.c.y)),
                t.a.z.max(t.b.z.max(t.c.z)),
            ]
        })
        .collect();
    // Every posed move on the plate's front edge stands clear, and the
    // stretch in front of the post leans.
    let front: Vec<_> = feeds(&path).filter(|(q, _)| q.y < 0.0 && q.y > -3.0 && q.z > 7.0).collect();
    assert!(!front.is_empty(), "the plate's front edge is ridden");
    for (tip, a) in &front {
        let c = Point3::new(tip.x + 3.0 * a[0], tip.y + 3.0 * a[1], tip.z + 3.0 * a[2]);
        assert!(!shank_hits_at(c, *a, 3.0, &sh, &f, &boxes), "a posed move touches at {tip:?} {a:?}");
    }
    assert!(front.iter().any(|(q, a)| (q.x - 20.0).abs() < 4.0 && a[2] < 0.99), "the axis leans at the post");
}

#[test]
fn a_run_ends_where_the_chamfer_plane_turns_at_a_corner() {
    // A square sheet's four rims chain into one loop. When adjacent rims
    // share one upright axis (no lead), #5943 joins them at the mitre
    // without dragging the tip across any corner; when a lean gives each
    // rim a distinct axis (no joint), the piece still ends at each corner
    // so the tip never drags across it.
    let (a, b, c, d) = (
        Point3::new(0.0, 0.0, 15.0),
        Point3::new(40.0, 0.0, 15.0),
        Point3::new(40.0, 40.0, 15.0),
        Point3::new(0.0, 40.0, 15.0),
    );
    let sheet = [Triangle { a, b, c }, Triangle { a, b: c, c: d }];
    // Unjoined corners (distinct leaned axes): each piece keeps one plane.
    let mut leaned = params(DeburrAxisMode::Axis5, 30.0);
    leaned.lead_deg = 10.0;
    let split = run(&sheet, &leaned).expect("the leaned sheet breaks");
    assert_eq!(split.breaks.len(), 4, "each rim is its own piece without a shared axis");
    for br in &split.breaks {
        let frames = &br.volume.as_ref().expect("a framed cap").frames;
        let n0 = frames[0].outward;
        for f in frames {
            let dot_n = n0[0] * f.outward[0] + n0[1] * f.outward[1] + n0[2] * f.outward[2];
            assert!(dot_n > 10f64.to_radians().cos() - 1e-9, "an unjoined run turns its chamfer plane: {n0:?} to {:?}", f.outward);
        }
    }
    // Joined corners (one upright axis): one closed piece turned at the mitre.
    let joined = run(&sheet, &params(DeburrAxisMode::Axis5, 30.0)).expect("the upright sheet breaks");
    assert_eq!(joined.breaks.len(), 1, "one closed mitred loop round the upright sheet");
    let setback = 0.5 / (2.0 * 45f64.to_radians().sin());
    let off = 3.0 - (15.0 - feeds(&joined).next().expect("a feed").0.z);
    assert!((15.0 - feeds(&joined).next().expect("a feed").0.z - off - setback).abs() < 1e-9);
    for (tip, _) in feeds(&joined).filter(|(q, _)| q.z < 15.0) {
        let dx = (0.0 - tip.x).max(tip.x - 40.0).max(0.0);
        let dy = (0.0 - tip.y).max(tip.y - 40.0).max(0.0);
        let dist = dx.hypot(dy);
        assert!(dist >= off - 1e-9, "mitred sheet tip {tip:?} drags across corner (dist {dist} < {off})");
    }
}

#[test]
fn obstacle_tilts_clear_or_refuses_naming_fixture_and_extra_band() {
    let f = boxy();
    let clamp = cube(Point3::new(18.0, -9.0, 0.0), Point3::new(22.0, -5.0, 60.0)).facets.to_vec();
    let obstacles = [DeburrObstacle { name: "front_clamp", facets: &clamp }];
    let mut p = params(DeburrAxisMode::Axis5, 0.0);
    p.base.clearance_z = 50.0;
    p.base.unreachable = UnreachableEdges::Refuse;
    p.shank = Some(Shank { flute_len: 8.0, shank_r: 4.0, shank_len: 12.0, holder_r: 8.0, holder_len: 40.0 });
    // Upright (0 deg tilt) strikes front_clamp and names it.
    let err = multiaxis_deburr_with_obstacles(&f, &p, &DeburrEdges::default(), &obstacles, &[])
        .expect_err("upright holder hits front_clamp");
    let msg = format!("{err:?}");
    assert!(msg.contains("front_clamp"), "refusal should name blocking fixture: {msg}");

    // With tilt headroom, segments near front_clamp tilt clear (rather than skipping the edge).
    p.max_tilt_deg = 45.0;
    p.base.unreachable = UnreachableEdges::SkipWithNote;
    let path = multiaxis_deburr_with_obstacles(&f, &p, &DeburrEdges::default(), &obstacles, &[])
        .expect("tilted pose dodges front_clamp");
    assert!(
        feeds(&path).any(|(pt, a)| pt.y < 1.0 && pt.z > 12.0 && (pt.x - 20.0).abs() < 8.0 && a[2] < 0.99),
        "tool axis tilts near front_clamp to avoid it"
    );

    // Extra spindle band (wide above holder) strikes a high jaw and names it.
    let jaw = cube(Point3::new(15.0, -18.0, 65.0), Point3::new(25.0, -14.0, 95.0)).facets.to_vec();
    let jaw_obs = [DeburrObstacle { name: "high_jaw", facets: &jaw }];
    let spindle_band = [DeburrBand { z: 60.0, radius: 20.0, length: 40.0 }];
    let mut p_jaw = params(DeburrAxisMode::Axis5, 0.0);
    p_jaw.base.clearance_z = 110.0;
    p_jaw.base.unreachable = UnreachableEdges::Refuse;
    p_jaw.shank = p.shank;
    let err_jaw = multiaxis_deburr_with_obstacles(&f, &p_jaw, &DeburrEdges::default(), &jaw_obs, &spindle_band)
        .expect_err("spindle band strikes high_jaw");
    assert!(format!("{err_jaw:?}").contains("high_jaw"), "{err_jaw:?}");
}

/// The rapids of a path at or above `z`: (from, to).
fn rapids_at(path: &Toolpath, z: f64) -> Vec<(Point3, Point3)> {
    path.moves.windows(2).filter(|w| w[1].kind == MoveKind::Rapid && w[0].to.z >= z && w[1].to.z >= z).map(|w| (w[0].to, w[1].to)).collect()
}

/// The plan distance from `m` to the segment `a`-`b`.
fn plan_dist(m: Point3, (a, b): (Point3, Point3)) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 { (((m.x - a.x) * dx + (m.y - a.y) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
    (a.x + t * dx - m.x).hypot(a.y + t * dy - m.y)
}

#[test]
fn a_fixture_on_the_rapid_between_two_pieces_drops_the_piece_and_is_named() {
    // #5810: the rapid in air from one piece to the next is checked
    // against the obstacles too, not only each stretch's own cut,
    // plunge and exit. A post stands on the longest rapid of the free
    // path, out of reach of every feed and plunge.
    let f = boxy();
    let mut p = params(DeburrAxisMode::Axis5, 45.0);
    let free = run(&f, &p).expect("the box breaks");
    let z = p.base.clearance_z;
    let (a, b) = rapids_at(&free, z - 1e-9)
        .into_iter()
        .max_by(|x, y| plan_dist(x.0, (x.1, x.1)).total_cmp(&plan_dist(y.0, (y.1, y.1))))
        .expect("pieces are joined by rapids");
    assert!(plan_dist(a, (b, b)) > 12.0, "a long rapid between two pieces: {a:?} -> {b:?}");
    let m = Point3::new(0.5 * (a.x + b.x), 0.5 * (a.y + b.y), z);
    let reach = 0.5 * p.tool_diameter + 1.0 + 0.5;
    let work = free.moves.windows(2).filter(|w| w[1].kind != MoveKind::Rapid).map(|w| (w[0].to, w[1].to));
    assert!(work.clone().all(|s| plan_dist(m, s) > reach), "the post is out of reach of every feed and plunge");
    let post = cube(Point3::new(m.x - 1.0, m.y - 1.0, z - 2.0), Point3::new(m.x + 1.0, m.y + 1.0, z + 10.0)).facets.to_vec();
    let obstacles = [DeburrObstacle { name: "post", facets: &post }];

    let path = multiaxis_deburr_with_obstacles(&f, &p, &DeburrEdges::default(), &obstacles, &[]).expect("other pieces still cut");
    assert!(path.notes.iter().any(|n| n.contains("strikes post")), "the skip note names the post: {:?}", path.notes);
    assert!(rapids_at(&path, z - 1e-9).iter().all(|&s| plan_dist(m, s) > 1.0 + 0.5 * p.tool_diameter), "no rapid crosses the post");
    assert!(feeds(&path).count() > 0, "the other pieces are still ridden");

    p.base.unreachable = UnreachableEdges::Refuse;
    let err = multiaxis_deburr_with_obstacles(&f, &p, &DeburrEdges::default(), &obstacles, &[]).expect_err("Refuse stops the ride");
    assert!(format!("{err:?}").contains("post"), "{err:?}");
}


#[path = "deburr_safety_tests.rs"]
mod safety;

#[path = "deburr_degenerate_tests.rs"]
mod degenerate;

// #5637: a holder outline swept band by band; the refusal names it.
#[path = "deburr_bands_tests.rs"]
mod bands;

#[path = "deburr_loop_tests.rs"]
mod loop_pass;

#[path = "deburr_convex_tests.rs"]
mod convex_pass;

#[path = "deburr_unreached_tests.rs"]
mod unreached;

#[path = "deburr_runout_tests.rs"]
mod runout;
