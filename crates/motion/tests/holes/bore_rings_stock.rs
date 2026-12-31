//! #9019: a rings bore (the default Bore) under stock that stands over
//! the mouth. The caller names that stock for each hole
//! (`bore_carried`). The first rapid of that hole stops the plunge height
//! above it, never above the clearance plane, then the tool feeds down to
//! the mouth. The cut levels and the other holes do not move. The level
//! law's `stock_top` moves no rapid of a rings bore (#4131); a helical
//! bore starts above it already.
//!
//! Provenance: our own fixture over the kernel's plunge-height law
//! (public RS-274 R-plane practice). No vendor material consulted.
//!
//! Gate map: covers camcraft_motion::machining2d (bore), camcraft_motion::verify.

use camcraft_motion::cl::{Move, MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::links::Links;
use camcraft_motion::machining2d::{BoreHole, BoreParams, BoreStrategy, PassStart, bore, bore_carried};
use camcraft_motion::verify::{Mode, ToolGeom, VerifyContext, Warning, verify};

const MOUTH: f64 = 20.0;
const STOCK: f64 = 25.0;
const CLEAR: f64 = 40.0;

/// The issue's job: Ø20 hole, Ø10 end mill, mouth Z20, stock to Z25.
fn job(strategy: BoreStrategy) -> BoreParams {
    let mut links = Links::PLANAR;
    links.approach.stock_top = Some(STOCK);
    BoreParams {
        holes: vec![BoreHole {
            xy: Point2::new(0.0, 0.0),
            radius: 10.0,
            top_z: MOUTH,
            floor_z: 0.0,
            through: false,
            stepped: false,
        }],
        tool_diameter: 10.0,
        corner_radius: 0.0,
        stock_to_leave: 0.0,
        stepdown: 10.0,
        through_allowance: 0.0,
        clearance_z: CLEAR,
        retract_z: None,
        feed: 500.0,
        plunge_feed: 250.0,
        climb: true,
        tolerance: 0.01,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        links,
        strategy,
    }
}

fn disk(r: f64) -> Region {
    let pts = (0..64)
        .map(|k| {
            let t = std::f64::consts::TAU * f64::from(k) / 64.0;
            Point2::new(r * t.cos(), r * t.sin())
        })
        .collect();
    Region::new(vec![Loop::new(pts).unwrap()]).unwrap()
}

fn rapids_in_stock(t: &Toolpath) -> Vec<usize> {
    let region = disk(10.0);
    let tool = ToolGeom {
        radius: 5.0,
        nose_radius: 0.0,
        flute_len: 30.0,
        shank_radius: 5.0,
        shank_len: 40.0,
        holder_radius: 20.0,
        holder_len: 60.0,
    };
    verify(
        t,
        &VerifyContext {
            region: &region,
            stock: None,
            model: None,
            tool: &tool,
            cutter: None,
            mode: Mode::Area,
            stock_top_z: STOCK,
            clearance_z: CLEAR,
            stock_to_leave: 0.0,
            gouge_tol: 0.01,
            z_tol: 1e-6,
            finish_tol: None,
            fixtures: &[],
            spindle: None,
            ..Default::default()
        },
    )
    .into_iter()
    .filter_map(|w| match w {
        Warning::RapidInStock { at } => Some(at),
        _ => None,
    })
    .collect()
}

fn plunges(t: &Toolpath) -> Vec<&Move> {
    t.moves.iter().filter(|m| m.kind == MoveKind::Plunge).collect()
}

/// The rings job with `over` standing over its holes.
fn rings(p: &BoreParams, over: &[Option<f64>]) -> Toolpath {
    bore_carried(p, PassStart::Auto, over).expect("a legal rings bore")
}

/// The first rapid stops above the stock (Z25 + the 2 mm plunge), then a
/// feed reaches the mouth. Each later level steps from the cut, and each
/// plunge ends where it ends with no stock over the hole.
#[test]
fn rings_rapid_stops_above_stock_standing_over_the_hole() {
    let p = job(BoreStrategy::Rings);
    let plunge_h = p.links.approach.plunge_height;
    assert!((plunge_h - 2.0).abs() < 1e-9, "the default plunge height is 2 mm, got {plunge_h}");
    let plain = bore(&p).expect("a legal rings bore");
    assert!(!rapids_in_stock(&plain).is_empty(), "the plain plan rapids into the stock: the fixture must show the fault");
    let t = rings(&p, &[Some(STOCK)]);
    let (down, before) = (plunges(&t), plunges(&plain));
    assert!(down.len() >= 2, "two levels plunge: {:?}", t.moves);
    assert!((down[0].from.z - (STOCK + plunge_h)).abs() < 1e-6, "the rapid stops at Z {}", down[0].from.z);
    assert_eq!(rapids_in_stock(&t), Vec::<usize>::new());
    assert!((down[0].to.z - MOUTH).abs() < 1e-6, "the feed reaches the mouth, not Z {}", down[0].to.z);
    assert!((down[1].from.z - (MOUTH + plunge_h)).abs() < 1e-6, "the second rapid stops over the cut, not at Z {}", down[1].from.z);
    let ends = |v: &[&Move]| v.iter().map(|m| m.to.z).collect::<Vec<_>>();
    assert_eq!(ends(&down), ends(&before), "the levels do not move");
}

/// Stock at or under the mouth, stock that is not a number, no entry for
/// the hole: the plan is the plain one, move for move.
#[test]
fn no_stock_over_the_mouth_keeps_the_plain_plan() {
    let p = job(BoreStrategy::Rings);
    let plain = bore(&p).expect("a legal rings bore");
    assert!((plunges(&plain)[0].from.z - (MOUTH + 2.0)).abs() < 1e-6, "stock_top moves no rapid of a rings bore");
    for z in [None, Some(MOUTH), Some(MOUTH - 3.0), Some(f64::NAN), Some(f64::INFINITY), Some(f64::NEG_INFINITY)] {
        assert_eq!(rings(&p, &[z]), plain, "{z:?} moved the plan");
    }
}

#[test]
fn a_raised_rapid_never_starts_above_the_clearance_plane() {
    let t = rings(&job(BoreStrategy::Rings), &[Some(CLEAR + 60.0)]);
    let top = t.moves.iter().map(|m| m.from.z.max(m.to.z)).fold(f64::NEG_INFINITY, f64::max);
    assert!((top - CLEAR).abs() < 1e-6, "the path goes up to Z {top}");
    assert!((plunges(&t)[0].from.z - CLEAR).abs() < 1e-6, "the feed starts at clearance");
}

/// Each hole reads its own stock: the second is raised, the first is not.
#[test]
fn only_the_named_hole_is_raised() {
    let mut p = job(BoreStrategy::Rings);
    let first = p.holes[0];
    p.holes.push(BoreHole { xy: Point2::new(50.0, 0.0), ..first });
    let t = rings(&p, &[None, Some(STOCK)]);
    let start = |x: f64| plunges(&t).iter().find(|m| (m.to.x - x).abs() < 10.0).map(|m| m.from.z).expect("a plunge");
    assert!((start(0.0) - (MOUTH + 2.0)).abs() < 1e-6, "the first hole starts at Z {}", start(0.0));
    assert!((start(50.0) - (STOCK + 2.0)).abs() < 1e-6, "the second hole starts at Z {}", start(50.0));
}

/// A helix starts above `stock_top` by itself and reads no carried stock.
/// The rings job's 10 mm stepdown is too steep a helix: 5 mm is legal.
#[test]
fn a_helical_bore_ignores_the_carried_stock() {
    let mut p = job(BoreStrategy::Helical { spring_pass: false });
    p.stepdown = 5.0;
    let plain = bore(&p).expect("a legal helical bore");
    let rapid = plain.moves.iter().find(|m| m.kind == MoveKind::Rapid && m.to.z < m.from.z - 1e-9).expect("the rapid down");
    assert!((rapid.to.z - (STOCK + 2.0)).abs() < 1e-6, "the helix starts at Z {}", rapid.to.z);
    assert_eq!(rings(&p, &[Some(STOCK + 5.0)]), plain);
}
