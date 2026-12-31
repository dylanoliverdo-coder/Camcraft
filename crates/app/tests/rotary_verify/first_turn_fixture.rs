//! #9993: the first turn of a rotary operation is read against the fixtures
//! too. The tool goes to X/Y at A0 B0 at the clearance height, and one rapid
//! takes Z down and turns the rotaries. A clamp under the clearance height,
//! off the end of the bar, was in the way of the holder on that turn, and the
//! program posted.
//!
//! Provenance: our own fixtures, the job that was measured on issue #9993.

use super::first_turn::{b_outside, contour, first_turns, job, mount, Mount};
use super::*;
use camcraft_app::commands::{SetFixtureFixed, SetSetupWcsFromPivot, TagFixture};
use camcraft_app::geometry::feature;
use camcraft_app::multiaxis::{RotaryLead, RotaryLinkStyle};
use camcraft_app::operation::{FeatureSel, GeoSel};
use camcraft_app::verify::{FixturePart, Warning};

const HALF: f64 = 60.0;
const RADIUS: f64 = 7.5;
/// The clamp of the issue: X100 to X130, Y40 to Y80, Z-30 to Z15.
const CLAMP: [[f64; 3]; 2] = [[100.0, 40.0, -30.0], [130.0, 80.0, 15.0]];
/// The issue's block on the other side of the bar, 40 mm clear of the turn.
const OTHER_SIDE: [[f64; 3]; 2] = [[100.0, -80.0, -30.0], [130.0, -30.0, 15.0]];

/// A round bar along X with one flat at Z-1.3, the round side under it.
fn flatted_bar() -> Vec<Triangle> {
    const N: usize = 48;
    let edge = (-1.3f64 / RADIUS).asin();
    let at = |x: f64, k: usize| {
        let th = edge - (std::f64::consts::PI + 2.0 * edge) * (k % (N + 1)) as f64 / N as f64;
        Point3::new(x, RADIUS * th.cos(), RADIUS * th.sin())
    };
    let mut f = Vec::new();
    for k in 0..=N {
        let (a, b, c, d) = (at(-HALF, k), at(-HALF, k + 1), at(HALF, k), at(HALF, k + 1));
        f.extend([Triangle::new(a, d, b), Triangle::new(a, c, d)]);
        f.extend([Triangle::new(Point3::new(-HALF, 0.0, 0.0), a, b), Triangle::new(Point3::new(HALF, 0.0, 0.0), d, c)]);
    }
    f
}

fn block([lo, hi]: [[f64; 3]; 2]) -> Vec<Triangle> {
    let p = |i: usize| Point3::new([lo, hi][i & 1][0], [lo, hi][i >> 1 & 1][1], [lo, hi][i >> 2][2]);
    let quads = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
    quads.iter().flat_map(|&[a, b, c, d]| [Triangle::new(p(a), p(b), p(c)), Triangle::new(p(a), p(c), p(d))]).collect()
}

/// The two end arcs of the bar, the one at X60 first.
fn end_arcs(world: &World) -> Vec<GeoSel> {
    let bar = model::find_by_name(world, "bar").expect("bar");
    let f = model::features_of(world, &bar).expect("features");
    let arc = |x: f64| {
        let on = |p: &[f64; 3]| (p[0] - x).abs() < 1e-6 && (p[1].hypot(p[2]) - RADIUS).abs() < 1e-6;
        let c = feature::chains(&f).into_iter().find(|c| {
            let points = feature::chain_points(&f, c);
            points.len() > 4 && points.iter().all(on)
        });
        GeoSel { entity: "bar".into(), feature: FeatureSel::Chain(c.expect("an end arc").id) }
    };
    vec![arc(HALF), arc(-HALF)]
}

fn flow(clearance: f64) -> OpParams {
    OpParams::RotaryFlow {
        tolerance: 0.1,
        stepover: Some(2.0),
        clearance_z: Height::fixed(clearance),
        retract_z: None,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: false,
        link_style: RotaryLinkStyle::Lift,
        lateral_shift: 0.0,
        lead_deg: 0.0,
        lag_deg: 0.0,
        max_tilt_deg: 180.0,
        pass_lead: RotaryLead::None,
        stated_axis: Some([1.0, 0.0, 0.0]),
        stock_to_leave: 0.0,
        stepdown: None,
        max_passes: None,
    }
}

/// The job of the issue: the built-in tilt head with B outside A, the two end
/// arcs of the bar, the first at X60, generated with no finding.
fn measured(post: &str, clearance: f64) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    mount(&world, &mut h, &Mount(b_outside(720.0, None), post, false));
    let tool = catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("catalog ball");
    h.execute(&world, AddTool::new(&world, "BALL", tool).expect("tool"));
    let lying = Location { pos: Point3::new(-HALF, 0.0, 0.0), rot: quat_from_axis_angle(1, std::f64::consts::FRAC_PI_2) };
    let bar = StockShape::Cylinder { diameter: 2.0 * RADIUS + 0.4, height: 2.0 * HALF };
    h.execute(&world, SetStock::new(&world, bar, lying).expect("stock"));
    h.execute(&world, ImportModel::from_mesh("bar", Mesh::from_facets(flatted_bar())));
    let arcs = SrcRef::Selection(end_arcs(&world));
    h.execute(&world, CreateOperation::new(&world, "OP", "BALL", arcs, flow(clearance)).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "OP").expect("generate"));
    assert_eq!(status(&world), OpStatus::Ok);
    assert_eq!(problems(&world), Vec::<String>::new(), "the job posts without a fixture");
    (world, h)
}

fn clamp(world: &World, h: &mut History, name: &str, at: [[f64; 3]; 2]) {
    h.execute(world, ImportModel::from_mesh(name, Mesh::from_facets(block(at))));
    h.execute(world, TagFixture::new(world, name, None).expect("tag"));
}

fn problems(world: &World) -> Vec<String> {
    posting::verification_report(world).problems
}

fn program(world: &World, tag: &str) -> String {
    let path = tmp_nc(tag);
    let text = posting::post_setup(world, &path).expect("posts").program;
    let _ = std::fs::remove_file(&path);
    text
}

/// The findings of this law about the workholding.
fn on_the_clamp(world: &World) -> Vec<String> {
    first_turns(world).into_iter().filter(|p| p.contains("workholding")).collect()
}

/// Only the first turn goes through the clamp: the cut and each other move
/// of the program are clear of it, so there is one finding. A height that is
/// clear of the bar alone is no advice.
#[test]
fn a_clamp_that_only_the_first_turn_meets_holds_the_post() {
    let (world, mut h) = measured("Fanuc", 17.7);
    clamp(&world, &mut h, "clamp", CLAMP);
    let found = problems(&world);
    let [why] = found.as_slice() else { panic!("one finding: {found:?}") };
    for part in ["OP: move 1: ", "X60.000 Y14.477 Z17.700 with the tool at A0 B0", "A-80.018 B180", "through the workholding (clamp) on that turn - move the fixture out of"] {
        assert!(why.contains(part), "{part}: {why}");
    }
    assert_eq!(on_the_clamp(&world), found);
    blocks(&world, "ft-clamp");
    // `get_fixture_findings` reads this: it does not say that all is clear.
    let read = posting::fixture_findings(&world).expect("read");
    assert!(read.unjudged.is_empty(), "{:?}", read.unjudged);
    let [(op, Warning::FixtureHit { at: 0, fixture_part: FixturePart::Rapid })] = read.hits.as_slice() else { panic!("{:?}", read.hits) };
    assert_eq!(op, "OP");
}

#[test]
fn a_clamp_out_of_the_way_changes_no_word_of_the_program() {
    let (world, mut h) = measured("Fanuc", 17.7);
    let bare = program(&world, "ft-bare");
    assert!(bare.contains("A-80.01") && bare.contains("B180."), "{bare:.900}");
    clamp(&world, &mut h, "far", OTHER_SIDE);
    assert_eq!(problems(&world), Vec::<String>::new());
    let read = posting::fixture_findings(&world).expect("read");
    assert!(read.hits.is_empty() && read.unjudged.is_empty(), "{read:?}");
    assert_eq!(program(&world, "ft-far"), bare);
}

/// Haas turns the rotaries at the safe Z, before the first traverse.
#[test]
fn a_post_that_turns_first_has_no_finding_on_the_clamp() {
    let (world, mut h) = measured("Haas", 17.7);
    clamp(&world, &mut h, "clamp", CLAMP);
    assert_eq!(problems(&world), Vec::<String>::new());
    assert!(posting::fixture_findings(&world).expect("read").hits.is_empty());
}

/// Under a head that tilts, steel that stands still and steel on the part
/// are one case.
#[test]
fn a_clamp_that_stands_still_under_a_head_is_struck_too() {
    let (world, mut h) = measured("Fanuc", 17.7);
    clamp(&world, &mut h, "clamp", CLAMP);
    h.execute(&world, SetFixtureFixed::new(&world, "clamp", true).expect("fixed"));
    assert!(matches!(on_the_clamp(&world).as_slice(), [w] if w.contains("(clamp)")), "{:?}", problems(&world));
}

/// Under a table the part turns: a block under the bar goes up with it
/// through the tool. A block that stands there is under the tip all the time.
/// The last digit of the mesh can move the first pose by 0.05 degrees in A
/// (#10074), so the pin reads the half turn alone.
#[test]
fn a_table_carries_the_clamp_that_rides_it_through_the_tool() {
    let mms = posting::builtin_machine_text("Horizontal 5-axis A/B (G550-style, MMS2)").expect("shipped").to_owned();
    let world = job(103.9, &Mount(mms, "Fanuc", true), false, &[("OP", contour(103.9, 113.9))]);
    let mut h = History::default();
    clamp(&world, &mut h, "clamp", [[40.0, -60.0, -200.0], [100.0, 60.0, -150.0]]);
    let riding = on_the_clamp(&world);
    assert!(matches!(riding.as_slice(), [w] if w.contains("(clamp)") && w.contains(" B180, ")), "{:?}", first_turns(&world));
    h.execute(&world, SetFixtureFixed::new(&world, "clamp", true).expect("fixed"));
    assert_eq!(on_the_clamp(&world), Vec::<String>::new());
}

/// A setup that does not state its pivot gives the table no place, so steel
/// that stands still is not judged there. No report says that all is clear,
/// and the finding about the part names no height that a fixture was not read
/// for.
#[test]
fn a_fixed_clamp_with_no_stated_pivot_is_not_judged() {
    let mms = posting::builtin_machine_text("Horizontal 5-axis A/B (G550-style, MMS2)").expect("shipped").to_owned();
    let world = job(103.9, &Mount(mms, "Fanuc", true), false, &[("OP", contour(103.9, 113.9))]);
    let mut h = History::default();
    clamp(&world, &mut h, "clamp", [[40.0, -60.0, -200.0], [100.0, 60.0, -150.0]]);
    h.execute(&world, SetFixtureFixed::new(&world, "clamp", true).expect("fixed"));
    let unjudged = |world: &World| {
        let read = posting::fixture_findings(world).expect("read").unjudged;
        read.iter().filter(|u| format!("{u:?}").contains("rotary pivot not stated")).count()
    };
    assert_eq!(unjudged(&world), 0, "the pivot is stated");
    h.execute(&world, SetSetupWcsFromPivot::new(&world, "Setup1", None).expect("no pivot"));
    assert_eq!(unjudged(&world), 1, "{:?}", posting::fixture_findings(&world));
    let found = first_turns(&world);
    let said = "clamp stands still, and the place of the line of B is not known (rotary pivot not stated)";
    assert!(found.iter().any(|w| w.contains(said)), "{found:?}");
    let part: Vec<_> = found.iter().filter(|w| w.contains("through the part")).collect();
    assert!(matches!(part.as_slice(), [w] if w.contains("only when each fixture can be read") && !w.contains("is clear on that turn")), "{found:?}");
}
