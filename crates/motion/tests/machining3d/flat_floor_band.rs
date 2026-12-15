//! #5446: a flat floor's level stays on that floor. It does not add a
//! full lap over the rest of the region, and a flat within one axial
//! allowance of a ladder plane takes that plane's place on the floor only.
//! Provenance: our own fixture, from the issue's two blocks. No vendor mesh.
//!
//! Gate map (#5446): covers camcraft_motion::machining3d (ladder, floor_levels).

use camcraft_motion::cl::MoveKind;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::machining2d::PocketStrategy;
use camcraft_motion::machining3d::{Entry3D, Pocket3DParams, pocket3d};
use camcraft_motion::verify::{Mode, ToolGeom, VerifyContext, Warning, verify};

fn box_facets(min: [f64; 3], max: [f64; 3]) -> Vec<Triangle> {
    let v = |i: usize| {
        Point3::new(
            [min[0], max[0]][i & 1],
            [min[1], max[1]][(i >> 1) & 1],
            [min[2], max[2]][(i >> 2) & 1],
        )
    };
    let quad = |a: usize, b: usize, c: usize, d: usize| -> [Triangle; 2] {
        [
            Triangle::new(v(a), v(b), v(c)),
            Triangle::new(v(a), v(c), v(d)),
        ]
    };
    let mut t = Vec::with_capacity(12);
    t.extend(quad(4, 5, 7, 6));
    t.extend(quad(0, 2, 3, 1));
    t.extend(quad(0, 1, 5, 4));
    t.extend(quad(2, 6, 7, 3));
    t.extend(quad(1, 3, 7, 5));
    t.extend(quad(2, 0, 4, 6));
    t
}

/// Block 120 x 80 x 25 with pocket A (50 x 40, floor Z-20, x 10..60,
/// y 20..60) and pocket B (30 x 20, floor Z-6.7, x 75..105, y 30..50).
/// The walls run from the deep floor up to Z0 with both holes open, and
/// pocket B's floor is its own slab, so the only up-facing face at
/// Z-6.7 is that floor. The boxes overlap by 0.5 so a slice does not
/// weld two corners into one edge.
fn two_pockets() -> Vec<Triangle> {
    let mut f = Vec::new();
    f.extend(box_facets([0.0, 0.0, -25.0], [120.0, 80.0, -20.0]));
    f.extend(box_facets([-0.5, -0.5, -20.5], [10.5, 80.5, 0.0]));
    f.extend(box_facets([59.5, -0.5, -20.5], [75.5, 80.5, 0.0]));
    f.extend(box_facets([104.5, -0.5, -20.5], [120.5, 80.5, 0.0]));
    f.extend(box_facets([10.0, -0.5, -20.5], [60.0, 20.5, 0.0]));
    f.extend(box_facets([10.0, 59.5, -20.5], [60.0, 80.5, 0.0]));
    f.extend(box_facets([75.0, -0.5, -20.5], [105.0, 30.5, 0.0]));
    f.extend(box_facets([75.0, 49.5, -20.5], [105.0, 80.5, 0.0]));
    f.extend(box_facets([75.0, 30.0, -20.0], [105.0, 50.0, -6.7]));
    f
}

fn footprint() -> Region {
    Region::new(vec![
        Loop::new(vec![
            Point2::new(0.0, 0.0),
            Point2::new(120.0, 0.0),
            Point2::new(120.0, 80.0),
            Point2::new(0.0, 80.0),
        ])
        .unwrap(),
    ])
    .unwrap()
}

fn params(leave: f64) -> Pocket3DParams {
    Pocket3DParams {
        pass_start: Default::default(),
        links: camcraft_motion::links::Links::ROUGH3D,
        tool_diameter: 10.0,
        stepover: 4.0,
        stock_to_leave: leave,
        clearance_z: 5.0,
        top_z: 0.0,
        bottom_z: -25.0,
        stepdown: 5.0,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        strategy: PocketStrategy::OffsetRings,
        retract_z: None,
        entry: Entry3D::Plunge,
        helix_radius: 2.0,
        optimal_load: 0.4,
    }
}

fn feed_at(
    path: &camcraft_motion::cl::Toolpath,
    z: f64,
) -> impl Iterator<Item = &camcraft_motion::cl::Move> {
    path.moves.iter().filter(move |m| {
        m.kind == MoveKind::Feed && (m.to.z - z).abs() < 1e-3 && (m.from.z - m.to.z).abs() < 1e-3
    })
}

#[test]
fn a_shallow_floor_level_does_not_lap_the_deeper_pocket() {
    let facets = two_pockets();
    let path = pocket3d(&facets, &footprint(), &params(0.3)).expect("two pockets plan");
    // Pocket B's floor is Z-6.7. With 0.3 leave the level is Z-6.4.
    // Pocket A is x 10..60. A full lap at Z-6.4 reaches it. The floor
    // band (tool radius 5) stays at x >= 70.
    assert!(
        feed_at(&path, -5.0).any(|m| m.to.x < 60.0),
        "Z-5 still cuts pocket A"
    );
    let shallow: Vec<_> = feed_at(&path, -6.4).collect();
    assert!(!shallow.is_empty(), "Z-6.4 cuts pocket B");
    for m in &shallow {
        assert!(
            m.from.x >= 70.0 - 1e-3 && m.to.x >= 70.0 - 1e-3,
            "Z-6.4 feed {:?} reaches pocket A",
            (m.from, m.to)
        );
    }
}

/// Posts whose tops are Z-2 and Z-5 on a block floor at Z-10.
fn posts() -> Vec<Triangle> {
    let mut f = box_facets([0.0, 0.0, -12.0], [80.0, 40.0, -10.0]);
    f.extend(box_facets([8.0, 8.0, -10.0], [22.0, 22.0, -2.0]));
    f.extend(box_facets([40.0, 8.0, -10.0], [54.0, 22.0, -5.0]));
    f
}

fn post_footprint() -> Region {
    Region::new(vec![
        Loop::new(vec![
            Point2::new(0.0, 0.0),
            Point2::new(80.0, 0.0),
            Point2::new(80.0, 40.0),
            Point2::new(0.0, 40.0),
        ])
        .unwrap(),
    ])
    .unwrap()
}

#[test]
fn a_flat_within_the_allowance_of_a_ladder_plane_is_not_a_second_full_lap() {
    let mut p = params(0.3);
    p.bottom_z = -10.0;
    p.top_z = 0.0;
    let path = pocket3d(&posts(), &post_footprint(), &p).expect("posts plan");
    // Post top Z-5 plus 0.3 leave is Z-4.7. The ladder plane Z-5 is 0.3
    // under it, so it gives that band up. The centre stays about one
    // allowance outside the face (x 40..54, y 8..22): near enough that
    // the ring is not a second inset, far enough that the metal does
    // not re-enter the face.
    let mut near = f64::MAX;
    for m in feed_at(&path, -5.0) {
        for i in 0..=8 {
            let t = i as f64 / 8.0;
            let x = m.from.x + (m.to.x - m.from.x) * t;
            let y = m.from.y + (m.to.y - m.from.y) * t;
            near = near.min(dist_out(x, y, 40.0, 8.0, 54.0, 22.0));
        }
    }
    assert!(
        near >= 5.0 - 0.15,
        "Z-5 comes {near:.3} mm from the post face; the tool metal would re-enter it"
    );
    assert!(
        near <= 5.0 + 0.3 + 0.5,
        "Z-5 stays {near:.3} mm from the post; the band was inset twice"
    );
    assert!(
        feed_at(&path, -5.0).any(|m| m.to.x < 30.0),
        "Z-5 still cuts the floor away from the post"
    );
    assert!(
        feed_at(&path, -4.7).any(|m| m.to.x > 40.0 && m.to.x < 54.0),
        "Z-4.7 cuts the post top"
    );
}

#[test]
fn a_flat_level_on_an_open_floor_stays_in_its_band() {
    let mut p = params(0.3);
    p.bottom_z = -10.0;
    p.top_z = 0.0;
    let path = pocket3d(&posts(), &post_footprint(), &p).expect("posts plan");
    // No outer wall: the part section under each post top is only that
    // post. Its level must not lap the open floor round it (#5446). The
    // band is the face grown by radius 5 plus leave 0.3.
    let band = 5.0 + 0.3 + 1e-3;
    let posts = [(-1.7, [8.0, 8.0, 22.0, 22.0]), (-4.7, [40.0, 8.0, 54.0, 22.0])];
    for (z, post) in posts {
        let moves: Vec<_> = feed_at(&path, z).collect();
        assert!(!moves.is_empty(), "Z{z} cuts its post top");
        for m in moves {
            for q in [m.from, m.to] {
                let d = dist_out(q.x, q.y, post[0], post[1], post[2], post[3]);
                assert!(
                    d <= band,
                    "Z{z} feed at ({:.2}, {:.2}) is {d:.2} mm off its post",
                    q.x,
                    q.y
                );
            }
        }
    }
}

/// Posts whose tops are Z-2.8 and Z-7.8: with 0.3 leave their levels are
/// Z-2.5 and Z-7.5, the planes a half-step ladder would have. The ladder
/// of this op is the 5 mm one (Z-5, Z-10), so both levels stay flat
/// bands: a height that matches a finer ladder is no regular plane.
#[test]
fn flat_levels_do_not_turn_into_a_half_step_ladder() {
    let mut f = box_facets([0.0, 0.0, -12.0], [80.0, 40.0, -10.0]);
    f.extend(box_facets([8.0, 8.0, -10.0], [22.0, 22.0, -2.8]));
    f.extend(box_facets([40.0, 8.0, -10.0], [54.0, 22.0, -7.8]));
    let mut p = params(0.3);
    p.bottom_z = -10.0;
    p.top_z = 0.0;
    let path = pocket3d(&f, &post_footprint(), &p).expect("posts plan");
    let band = 5.0 + 0.3 + 1e-3;
    let posts = [(-2.5, [8.0, 8.0, 22.0, 22.0]), (-7.5, [40.0, 8.0, 54.0, 22.0])];
    for (z, post) in posts {
        let moves: Vec<_> = feed_at(&path, z).collect();
        assert!(!moves.is_empty(), "Z{z} cuts its post top");
        for m in moves {
            for q in [m.from, m.to] {
                let d = dist_out(q.x, q.y, post[0], post[1], post[2], post[3]);
                assert!(d <= band, "Z{z} feed at ({:.2}, {:.2}) is {d:.2} mm off its post", q.x, q.y);
            }
        }
    }
}

/// Closed pocket, walls up to Z0, one post whose top is Z-2. The stock
/// outside that post stands at Z0 until a level cuts the whole floor.
fn walled_post() -> Vec<Triangle> {
    let mut f = box_facets([0.0, 0.0, -12.0], [80.0, 40.0, -10.0]);
    f.extend(box_facets([-0.5, -0.5, -10.5], [4.0, 40.5, 0.0]));
    f.extend(box_facets([76.0, -0.5, -10.5], [80.5, 40.5, 0.0]));
    f.extend(box_facets([0.0, -0.5, -10.5], [80.0, 4.0, 0.0]));
    f.extend(box_facets([0.0, 36.0, -10.5], [80.0, 40.5, 0.0]));
    f.extend(box_facets([30.0, 10.0, -10.0], [50.0, 30.0, -2.0]));
    f
}

#[test]
fn a_flat_band_does_not_rapid_the_next_level_into_uncut_stock() {
    let mut p = params(0.3);
    p.bottom_z = -10.0;
    p.top_z = 0.0;
    p.entry = Entry3D::Helix;
    p.links.approach.plunge_height = 0.5;
    let facets = walled_post();
    let region = post_footprint();
    let path = pocket3d(&facets, &region, &p).expect("walled post plan");
    // The flat band at Z-1.7 does not clear the floor. A later entry
    // must not rapid through the stock that band left at Z0.
    let tool = ToolGeom {
        radius: 5.0,
        nose_radius: 0.0,
        flute_len: 30.0,
        shank_radius: 5.0,
        shank_len: 40.0,
        holder_radius: 20.0,
        holder_len: 60.0,
    };
    let cx = VerifyContext {
        region: &region,
        stock: None,
        model: Some(&facets),
        tool: &tool,
        cutter: None,
        mode: Mode::Area,
        stock_top_z: 0.0,
        clearance_z: p.clearance_z,
        stock_to_leave: p.stock_to_leave,
        gouge_tol: 0.01,
        z_tol: 1e-6,
        finish_tol: None,
        fixtures: &[],
        spindle: None,
        ..Default::default()
    };
    let into: Vec<_> = verify(&path, &cx)
        .into_iter()
        .filter(|w| matches!(w, Warning::RapidInStock { .. }))
        .collect();
    assert!(
        into.is_empty(),
        "rapid through stock the flat band left standing: {into:?}"
    );
}

/// Distance (mm) from `(x, y)` to the rectangle. Negative when inside.
fn dist_out(x: f64, y: f64, min_x: f64, min_y: f64, max_x: f64, max_y: f64) -> f64 {
    let dx = if x < min_x {
        min_x - x
    } else if x > max_x {
        x - max_x
    } else {
        0.0
    };
    let dy = if y < min_y {
        min_y - y
    } else if y > max_y {
        y - max_y
    } else {
        0.0
    };
    if dx == 0.0 && dy == 0.0 {
        -((x - min_x).min(max_x - x).min((y - min_y).min(max_y - y)))
    } else {
        (dx * dx + dy * dy).sqrt()
    }
}
