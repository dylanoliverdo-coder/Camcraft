//! #5621 motion pins: a closed chamfer band whose tip offset loses short spans.
//!
//! Gate map (#5621): covers motion::machining2d::chamfer and geometry::geo2d::Region.
//!
//! The band is the reporter's shape (refusal 3 of #5621): an arch round an
//! R22.5 crown, 5 mm wide, with a 1.5 mm wide leg 2 mm long under each
//! foot. With Side Inside and a 1.5 mm tip offset the cone axis has no room
//! in the legs (they are narrower than twice the offset).

use camcraft_motion::cl::MoveKind;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::machining2d::{ChamferParams, chamfer};

const R_IN: f64 = 22.5;
const R_OUT: f64 = 27.5;
const LEG_W: f64 = 1.5;
const LEG_L: f64 = 2.0;
const TIP: f64 = 1.5;

fn arc(r: f64, from_deg: i32, to_deg: i32) -> Vec<Point2> {
    let step = if to_deg >= from_deg { 1 } else { -1 };
    let mut out = Vec::new();
    let mut a = from_deg;
    loop {
        let t = f64::from(a).to_radians();
        out.push(Point2::new(r * t.cos(), r * t.sin()));
        if a == to_deg {
            break;
        }
        a += step;
    }
    out
}

/// The band outline, counter-clockwise.
fn band_points() -> Vec<Point2> {
    let mut pts = vec![
        Point2::new(R_IN, -LEG_L),
        Point2::new(R_IN + LEG_W, -LEG_L),
        Point2::new(R_IN + LEG_W, 0.0),
    ];
    pts.extend(arc(R_OUT, 0, 180));
    pts.extend([
        Point2::new(-(R_IN + LEG_W), 0.0),
        Point2::new(-(R_IN + LEG_W), -LEG_L),
        Point2::new(-R_IN, -LEG_L),
    ]);
    pts.extend(arc(R_IN, 180, 0));
    pts
}

fn band() -> Region {
    Region::new(vec![Loop::new(band_points()).expect("band loop")]).expect("band region")
}

fn params() -> ChamferParams {
    ChamferParams {
        width: 1.0,
        angle_deg: 45.0,
        minimum_cone_radius: TIP,
        clearance_z: 40.0,
        retract_z: None,
        top_z: 21.025,
        feed: 1600.0,
        plunge_feed: 400.0,
        climb: true,
        inside: true,
    }
}

fn seg_dist(p: Point2, a: Point2, b: Point2) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len2 = dx * dx + dy * dy;
    let t = if len2 == 0.0 {
        0.0
    } else {
        (((p.x - a.x) * dx + (p.y - a.y) * dy) / len2).clamp(0.0, 1.0)
    };
    let (qx, qy) = (a.x + t * dx, a.y + t * dy);
    ((p.x - qx).powi(2) + (p.y - qy).powi(2)).sqrt()
}

fn boundary_dist(p: Point2, ring: &[Point2]) -> f64 {
    (0..ring.len())
        .map(|i| seg_dist(p, ring[i], ring[(i + 1) % ring.len()]))
        .fold(f64::INFINITY, f64::min)
}

/// Below the foot line by more than the 0.011 mm restore tube (and the
/// sharp corner it fills at each step into a leg).
fn in_leg(q: Point2) -> bool {
    q.y < -0.05
}

#[test]
fn the_offset_band_survives_as_one_loop_without_its_legs() {
    let offset = band().offset(-TIP).expect("offset");
    assert_eq!(offset.loops().len(), 1, "the crown keeps one ring");
    assert!(
        offset.loops()[0].points().iter().all(|q| q.y > -1e-6),
        "the legs are narrower than twice the tip offset and vanish"
    );
}

#[test]
fn a_band_with_short_legs_cuts_the_crown_and_names_the_skipped_legs() {
    let path = chamfer(&band(), &params()).expect("the crown generates");
    let ring = band_points();
    let tip_z = params().tip_z();
    let feeds: Vec<_> = path.moves.iter().filter(|m| m.kind == MoveKind::Feed).collect();
    assert!(!feeds.is_empty());
    // Gouge check: every cutting move stays in the band, at the tip depth,
    // and never comes nearer the drawn boundary than the tip offset.
    let region = band();
    for m in &feeds {
        let q = Point2::new(m.to.x, m.to.y);
        assert!((m.to.z - tip_z).abs() < 1e-9, "one level: {m:?}");
        assert!(region.contains(q), "the cone axis stays in the band: {q:?}");
        let d = boundary_dist(q, &ring);
        // Allowance: the 5 um round-join flattening and the micron lattice.
        assert!(d >= TIP - 6e-3, "the cone axis keeps the tip offset: {q:?} at {d}");
        assert!(!in_leg(q), "no move enters a leg: {q:?}");
    }
    // The promise: the break covers the crown and only the crown.
    assert!(!path.breaks.is_empty());
    for b in &path.breaks {
        for q in &b.edge {
            assert!(!in_leg(Point2::new(q.x, q.y)), "no break on a skipped leg: {q:?}");
            assert!((q.z - params().top_z).abs() < 1e-12);
        }
        assert!((b.depth - 1.0).abs() < 1e-9);
    }
    let crown = |r: f64| {
        (10..=170).step_by(10).all(|deg| {
            let t = f64::from(deg).to_radians();
            let p = Point2::new(r * t.cos(), r * t.sin());
            path.breaks.iter().any(|b| {
                b.edge.windows(2).any(|w| {
                    seg_dist(p, Point2::new(w[0].x, w[0].y), Point2::new(w[1].x, w[1].y)) < 1e-3
                })
            })
        })
    };
    assert!(crown(R_IN), "the inner crown edge carries the break");
    assert!(crown(R_OUT), "the outer crown edge carries the break");
    // Each skipped stretch is named.
    let notes = path.notes.join("\n");
    assert!(
        notes.contains("tip offset of 1.5 mm") && notes.contains("skips"),
        "the skipped stretches are named: {notes}"
    );
    // One note for each leg (it runs down the inner side, round the leg and
    // up to the step), and one for each short stretch of the outer arc next
    // to the band's square corner at the foot, where the cone axis stands
    // 2.15 mm off the arc and the round trip does not restore the curve.
    assert_eq!(path.notes.len(), 4, "{notes}");
    for leg_end in ["to X24.000 Y-0.013", "from X-24.000 Y-0.016"] {
        assert!(notes.contains(leg_end), "a leg is named ({leg_end}): {notes}");
    }
    assert_eq!(notes.matches("skips 0.874 mm").count(), 2, "{notes}");
}
