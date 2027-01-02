//! #7667: programs of Rotary Contour that the flute read must leave alone,
//! from the operation to the posted text, each beside one that it holds:
//!
//! - a round bar with a wide keyway: the ball in the open slot is not in
//!   the part. With a keyway that the leaning flute does not fit, it cuts
//!   0.56 mm into the keyway's edge: held;
//! - a round bar along Y on the built-in horizontal 5-axis machine, whose B
//!   turns without end: the post counts B on past 180. The flute is long, so
//!   that the field law, which reads the letters, is silent. With a stated travel
//!   of B the post turns back through the part: held.
//!
//! Provenance: our own fixtures, machine files and posts. No vendor
//! material consulted.

use flecs_ecs::prelude::World;

use camcraft_app::commands::{AddTool, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, LoadMachine, SetSetupWcsFromPivot, SetStock};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::machine::parse_mch;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::verify::Warning;
use camcraft_app::{model, posting};

use super::rotary_parallel_non_round::MICROARC;

const FANUC: &str = include_str!("../../../../assets/posts/fanuc.cps");
const TORMACH: &str = include_str!("../../../../assets/posts/tormach.cps");
const HORIZONTAL: &str = include_str!("../../../../assets/machines/horizontal-ab-5axis-g550style.mch");

/// A round bar along X from -4 to 4, closed ends, with a keyway `w` to
/// either side of the top down to `floor` (none: a plain bar).
fn bar(r: f64, keyway: Option<(f64, f64)>) -> Vec<Triangle> {
    let (w, floor) = keyway.unwrap_or((0.0, r));
    let (n, a) = (48, (w / r).asin());
    let mut o: Vec<(f64, f64)> = (0..=n).map(|k| (a + (std::f64::consts::TAU - 2.0 * a) * f64::from(k) / f64::from(n)).sin_cos()).map(|(s, c)| (r * s, r * c)).collect();
    match keyway {
        Some(_) => o.extend([(-w, floor), (w, floor)]),
        None => o.truncate(n as usize),
    }
    let at = |x: f64, (y, z): (f64, f64)| Point3::new(x, y, z);
    let edges: Vec<_> = o.iter().copied().zip(o.iter().copied().cycle().skip(1)).collect();
    // An end is a fan about the axis. The axis does not see the metal beside
    // the keyway's walls: that is a fan about the floor's corner.
    let off_top = |(y, z): (f64, f64)| f64::atan2(y.abs(), z);
    let blind = off_top((w, floor));
    let mut end: Vec<[(f64, f64); 3]> = Vec::new();
    for &(p, q) in &edges {
        if keyway.is_none() || off_top(p).min(off_top(q)) >= blind {
            end.push([(0.0, 0.0), p, q]);
            continue;
        }
        let corner = (w.copysign(p.0), floor);
        if p == corner || q == corner {
            continue; // the wall
        }
        end.push([corner, p, q]);
        // The last edge of that fan closes it to the axis.
        if off_top(q) >= blind {
            end.push([(0.0, 0.0), corner, q]);
        } else if off_top(p) >= blind {
            end.push([(0.0, 0.0), p, corner]);
        }
    }
    let (l, h) = (-4.0, 4.0);
    let sides = edges.iter().flat_map(|&(p, q)| [Triangle::new(at(l, p), at(h, q), at(l, q)), Triangle::new(at(l, p), at(h, p), at(h, q))]);
    let ends = end.iter().flat_map(|&[a, b, c]| [Triangle::new(at(l, a), at(l, b), at(l, c)), Triangle::new(at(h, a), at(h, c), at(h, b))]);
    sides.chain(ends).collect()
}

/// The contour rings of `part` (outermost radius `r`) along `axis` with the
/// catalog ball `ball` of radius `rb`, `flute` mm of flute or more, on `machine`.
fn rings(part: Vec<Triangle>, r: f64, axis: [f64; 3], (ball, rb, flute): (&str, f64, f64), mount: impl FnOnce(&World) -> LoadMachine) -> World {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    let mut tool = catalog().into_iter().find(|(n, _)| *n == ball).map(|(_, t)| t).expect("catalog ball");
    tool.flute_len = tool.flute_len.max(flute);
    h.execute(&world, AddTool::new(&world, ball, tool).expect("tool"));
    h.execute(&world, mount(&world));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
    h.execute(&world, SetSetupWcsFromPivot::new(&world, "Setup1", Some([0.0; 3])).expect("pivot"));
    h.execute(&world, ImportModel::from_mesh("bar", Mesh::from_facets(part)));
    let stock = StockShape::FromModel { source: "bar".into() };
    h.execute(&world, SetStock::new(&world, stock, Location::default()).expect("stock"));
    let params = OpParams::RotaryContour {
        tolerance: 0.1,
        chord_tolerance: None,
        clearance_z: Height::fixed(r + rb + 10.0),
        retract_z: None,
        top_z: Height::fixed(r),
        bottom_z: Height::fixed(1.0),
        clearance_r: None,
        retract_r: None,
        top_r: None,
        bottom_r: None,
        feed: 250.0,
        plunge_feed: 100.0,
        climb: true,
        lead_deg: 0.0,
        lag_deg: 0.0,
        max_tilt_deg: 180.0,
        stated_axis: Some(axis),
        pass_lead: Default::default(),
        picks: Default::default(),
    };
    h.execute(&world, CreateOperation::new(&world, "RC", ball, SrcRef::Entity("bar".into()), params).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "RC").expect("generate"));
    world
}

fn blocking(world: &World) -> Vec<Warning> {
    let e = model::find_by_name(world, "RC").expect("op");
    let cached = model::toolpath_of(world, &e).expect("a cached path");
    cached.warnings.into_iter().filter(|w| w.blocks_post()).collect()
}

/// The program the post script writes, or its refusal.
fn post(world: &World, name: &str, cps: &str) -> Result<String, String> {
    let out = std::env::temp_dir().join(format!("camcraft-7667-bars-{}-{name}.nc", std::process::id()));
    let posted = posting::post_script(world, &out, cps);
    let text = std::fs::read_to_string(&out);
    let _ = std::fs::remove_file(&out);
    posted.map(|_| text.expect("a written program"))
}

/// The widest step between the words of `letter` in the program and the
/// highest word. The first turn and the return to 0 at the end are no cuts.
fn widest(nc: &str, letter: char) -> (f64, f64) {
    let words: Vec<f64> = nc.lines().filter(|l| !l.trim_start().starts_with(['(', '%'])).flat_map(str::split_whitespace).filter_map(|w| w.strip_prefix(letter).and_then(|v| v.parse().ok())).collect();
    let step = words.windows(2).skip(1).filter(|w| w[1] != 0.0).map(|w| (w[1] - w[0]).abs()).fold(0.0, f64::max);
    (step, words.iter().copied().fold(0.0, f64::max))
}

const X: [f64; 3] = [1.0, 0.0, 0.0];

#[test]
fn a_contour_in_an_open_keyway_posts_and_one_into_its_edge_is_held() {
    let on = |w: &World| LoadMachine::builtin(w, MICROARC).expect("machine");
    let world = rings(bar(14.788, Some((6.901, 9.188))), 14.788, X, ("BN-0600", 3.0, 0.0), on);
    assert_eq!(blocking(&world), vec![], "the slot is air");
    post(&world, "wide", TORMACH).unwrap_or_else(|e| panic!("posts: {e}"));

    let world = rings(bar(7.567, Some((2.621, 3.3176))), 7.567, X, ("BN-0300", 1.5, 0.0), on);
    let found = blocking(&world);
    assert!(!found.is_empty() && found.iter().all(|w| matches!(w, Warning::Gouge { .. })), "the keyway's edge: {found:?}");
    post(&world, "narrow", TORMACH).expect_err("held");
}

#[test]
fn a_ring_round_a_bar_along_y_posts_where_b_counts_on_and_is_held_where_it_turns_back() {
    let along_y = || bar(8.0, None).iter().map(|t| {
        let y = |p: Point3| Point3::new(p.z, p.x, p.y);
        Triangle::new(y(t.a), y(t.b), y(t.c))
    }).collect::<Vec<_>>();
    let on = |travel: Option<(f64, f64)>| move |w: &World| {
        let mut m = parse_mch(HORIZONTAL).expect("machine");
        m.axes.iter_mut().filter(|a| a.name == "B").for_each(|a| a.travel = travel);
        LoadMachine::new(w, "h.mch".into(), Some(m)).expect("machine")
    };
    let world = rings(along_y(), 8.0, [0.0, 1.0, 0.0], ("BN-0600", 3.0, 40.0), on(None));
    assert_eq!(blocking(&world), vec![], "B counts on");
    let nc = post(&world, "on", FANUC).unwrap_or_else(|e| panic!("posts: {e}"));
    let (step, most) = widest(&nc, 'B');
    assert!(step < 20.0 && most > 185.0, "B turns on past 180 in small steps: {step} to {most}");

    let world = rings(along_y(), 8.0, [0.0, 1.0, 0.0], ("BN-0600", 3.0, 40.0), on(Some((-720.0, 720.0))));
    let found = blocking(&world);
    assert!(!found.is_empty() && found.iter().all(|w| matches!(w, Warning::Gouge { .. })), "the turn back: {found:?}");
    post(&world, "back", FANUC).expect_err("held");
}
