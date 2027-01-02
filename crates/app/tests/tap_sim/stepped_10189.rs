//! #10189: an ordinary tap that goes past the step of a stepped hole into a
//! smaller lower hole. Its core (6.647 mm for M8 x 1.25) fits the lower
//! hole, so the core reading alone says nothing while the thread is cut into
//! the lower wall. The post must refuse it, and a tap that stays in its own
//! hole must post as before.

use super::*;
use camcraft_app::commands::{ActivateSetup, AlignPartToSetup, CreatePatternFolder, CreateSetup};
use camcraft_app::posting;
use camcraft_app::schema::PatternKind;

const STEP: f64 = 12.0;

/// A round block (r 18, z -10 to 20) turned from `profile`, the (r, z)
/// points of its section from the outside wall to the end of the bore.
fn turned(profile: &[(f64, f64)]) -> Mesh {
    const N: usize = 96;
    let at = |(r, z): (f64, f64), k: usize| {
        let a = (k % N) as f64 * std::f64::consts::TAU / N as f64;
        Point3::new(r * a.cos(), r * a.sin(), z)
    };
    let mut f = Vec::new();
    for (i, &p) in profile.iter().enumerate() {
        let q = profile[(i + 1) % profile.len()];
        if p == q {
            continue; // no step between two holes of one size
        }
        for k in 0..N {
            if p.0 > 0.0 {
                f.push(Triangle::new(at(p, k), at(p, k + 1), at(q, k + 1)));
            }
            if q.0 > 0.0 {
                f.push(Triangle::new(at(p, k), at(q, k + 1), at(q, k)));
            }
        }
    }
    Mesh::from_facets(f)
}

/// Upper hole `up` over lower hole `low` (diameters), the step at z 12. The
/// lower hole ends at `floor`, or goes through at z -10.
fn stepped(up: f64, low: f64, floor: f64) -> Mesh {
    let (u, l) = (up / 2.0, low / 2.0);
    let mut p = vec![(18.0, BOTTOM), (18.0, TOP), (u, TOP), (u, STEP), (l, STEP), (l, floor)];
    if floor > BOTTOM {
        p.extend([(0.0, floor), (0.0, BOTTOM)]);
    }
    turned(&p)
}

fn drilling(cycle: CycleChoice, hole: Hole, bottom: f64) -> OpParams {
    let mut params = tap_params(hole.radius, Some(bottom));
    if let OpParams::Drill { cycle: c, holes, .. } = &mut params {
        *c = cycle;
        *holes = vec![hole];
    }
    params
}

fn tool(name: &str) -> Tool {
    catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog tool")
}

/// The tap `Op1` (M8 x 1.25) to `bottom` in the hole `r`/`floor` of `part`.
/// `drill`: a box stock and a drill of that diameter to z 1 (through where the
/// part's hole is); `None`: the stock is the part, holes and all.
fn job(part: Mesh, drill: Option<(f64, f64)>, r: f64, floor: f64, bottom: f64) -> World {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, AddTool::new(&world, "TAP-M8", tool("TAP-M8")).expect("tap"));
    h.execute(&world, ImportModel::from_mesh("block", part));
    let src = || SrcRef::Entity("block".into());
    let hole = |radius, floor_z| Hole { floor_z, ..hole(radius) };
    let stock = match drill {
        Some(_) => SetStock::new(
            &world,
            StockShape::Box { dx: 40.0, dy: 40.0, dz: TOP - BOTTOM },
            Location { pos: Point3::new(0.0, 0.0, BOTTOM), ..Location::default() },
        ),
        None => SetStock::new(&world, StockShape::FromModel { source: "block".into() }, Location::default()),
    };
    h.execute(&world, stock.expect("stock"));
    if let Some((d, to)) = drill {
        let bit = Tool { diameter: d, shank_d: d, flute_len: 40.0, ..tool("DR-0680") };
        h.execute(&world, AddTool::new(&world, "DRILL", bit).expect("drill"));
        let ahead = CreateOperation::new(&world, "Drill1", "DRILL", src(), drilling(CycleChoice::Drill, hole(d / 2.0, to), to));
        h.execute(&world, ahead.expect("create drill"));
        h.execute(&world, GenerateOperation::new(&world, "Drill1").expect("generate drill"));
    }
    let tap = CreateOperation::new(&world, "Op1", "TAP-M8", src(), drilling(CycleChoice::Tap, hole(r, floor), bottom));
    h.execute(&world, tap.expect("create tap"));
    if drill.is_some() {
        // #6125: the tap pairs the drill ahead, an input of its stamp.
        h.execute(&world, GenerateOperation::new(&world, "Drill1").expect("regenerate the drill"));
    }
    h.execute(&world, GenerateOperation::new(&world, "Op1").expect("generate tap"));
    world
}

/// What the post's live check says of a tap that was generated in the bare
/// box stock (source: the stock) when `part` is added after it.
fn part_added_later(part: Mesh) -> Option<String> {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, AddTool::new(&world, "TAP-M8", tool("TAP-M8")).expect("tap"));
    let bit = Tool { diameter: 6.8, shank_d: 6.8, flute_len: 40.0, ..tool("DR-0680") };
    h.execute(&world, AddTool::new(&world, "DRILL", bit).expect("drill"));
    let at = Location { pos: Point3::new(0.0, 0.0, BOTTOM), ..Location::default() };
    let stock = SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: TOP - BOTTOM }, at);
    h.execute(&world, stock.expect("stock"));
    let ahead = drilling(CycleChoice::Drill, Hole { floor_z: 1.0, ..hole(3.4) }, 1.0);
    h.execute(&world, CreateOperation::new(&world, "Drill1", "DRILL", SrcRef::Stock, ahead).expect("create drill"));
    let tap = drilling(CycleChoice::Tap, Hole { floor_z: STEP, ..hole(4.0) }, 4.0);
    h.execute(&world, CreateOperation::new(&world, "Op1", "TAP-M8", SrcRef::Stock, tap).expect("create tap"));
    for op in ["Drill1", "Op1"] {
        h.execute(&world, GenerateOperation::new(&world, op).unwrap_or_else(|e| panic!("generate {op}: {e}")));
    }
    assert_eq!(blocking_warnings(&world), Vec::<String>::new(), "no part, no conviction");
    let e = model::find_by_name(&world, "Op1").expect("op");
    let op = model::operation_of(&world, &e).expect("operation");
    let path = model::toolpath_of(&world, &e).expect("cached path").path;
    h.execute(&world, ImportModel::from_mesh("block", part));
    camcraft_app::operation::kept_rejudge::moved_part_problem(&world, "Op1", &op, &path)
}

fn refused(what: &str, world: &World) {
    let warns = blocking_warnings(world);
    assert!(warns.iter().any(|w| w.contains("cuts past the finish surface")), "{what}: the tap is convicted: {warns:?}");
    let why = posting::post_setup_unwritten(world).err().unwrap_or_else(|| panic!("{what}: the program posts"));
    assert!(why.contains("Op1") && why.contains("cuts past the finish surface"), "{what}: {why}");
}

fn posts(what: &str, world: &World) {
    assert_eq!(blocking_warnings(world), Vec::<String>::new(), "{what}");
    assert_eq!(simulate_document(world).expect("simulates").dev.gouge_cells, 0, "{what}");
    if let Err(e) = posting::post_setup_unwritten(world) {
        panic!("{what}: {e}");
    }
}

#[test]
fn a_tap_into_a_smaller_blind_lower_hole_is_refused() {
    // 0.50 mm per side into the 7.0 mm wall, z 12 to 4.
    refused("8.0 over 7.0, blind", &job(stepped(8.0, 7.0, -2.0), Some((6.8, 1.0)), 4.0, STEP, 4.0));
}

#[test]
fn a_tap_into_a_smaller_through_lower_hole_is_refused() {
    refused("8.0 over 7.0, through", &job(stepped(8.0, 7.0, BOTTOM), Some((6.8, BOTTOM)), 4.0, STEP, 4.0));
}

#[test]
fn a_tap_through_its_tap_drill_hole_into_a_smaller_one_is_refused() {
    // The two walls are 0.05 mm apart, and only the upper one is threaded.
    refused("6.8 over 6.7", &job(stepped(6.8, 6.7, -2.0), Some((6.65, 1.0)), 3.4, STEP, 4.0));
}

#[test]
fn a_tap_into_a_smaller_lower_hole_of_a_drilled_stock_is_refused() {
    refused("8.0 over 7.0, stock from the model", &job(stepped(8.0, 7.0, 2.0), None, 4.0, STEP, 4.0));
}

#[test]
fn a_record_at_the_nominal_radius_does_not_take_the_smaller_hole_as_its_wall() {
    // No wall stands on the declared 4.0 mm, and the record's floor is under
    // the step: the wider of the two walls is the tapped one.
    for (up, floor) in [(6.8, 4.0), (6.8, -2.0), (7.6, 4.0)] {
        let what = format!("{up} over 6.7, record 4.0 to z {floor}");
        refused(&what, &job(stepped(up, 6.7, -2.0), Some((6.65, 1.0)), 4.0, floor, 4.0));
    }
}

#[test]
fn the_check_of_moved_parts_names_a_smaller_lower_hole_added_after_the_tap() {
    let why = part_added_later(stepped(8.0, 7.0, -2.0)).expect("the live check refuses");
    assert!(why.contains("Op1 now cuts part 'block'") && why.contains("cuts past the finish surface"), "{why}");
    assert_eq!(part_added_later(stepped(8.0, 8.0, -2.0)), None, "one 8.0 mm hole is the tap's own wall");
}

/// What the post says of a folder with two copies, 40 mm apart along X, of a
/// 6.65 mm drill and the tap. Each copy has a round block with a 6.8 mm hole
/// that is `low` wide under the step at the second one.
fn copied(low: f64) -> Option<String> {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, AddTool::new(&world, "TAP-M8", tool("TAP-M8")).expect("tap"));
    let bit = Tool { diameter: 6.65, shank_d: 6.65, flute_len: 40.0, ..tool("DR-0680") };
    h.execute(&world, AddTool::new(&world, "DRILL", bit).expect("drill"));
    let moved = |p: Point3| Point3::new(p.x + 40.0, p.y, p.z);
    let mut facets: Vec<Triangle> = stepped(6.8, 6.8, -2.0).facets.iter().cloned().collect();
    facets.extend(stepped(6.8, low, -2.0).facets.iter().map(|t| Triangle::new(moved(t.a), moved(t.b), moved(t.c))));
    h.execute(&world, ImportModel::from_mesh("block", Mesh::from_facets(facets)));
    let at = Location { pos: Point3::new(20.0, 0.0, BOTTOM), ..Location::default() };
    let stock = SetStock::new(&world, StockShape::Box { dx: 80.0, dy: 40.0, dz: TOP - BOTTOM }, at);
    h.execute(&world, stock.expect("stock"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
    let src = || SrcRef::Entity("block".into());
    let ahead = drilling(CycleChoice::Drill, Hole { floor_z: 1.0, ..hole(3.325) }, 1.0);
    h.execute(&world, CreateOperation::new(&world, "Drill1", "DRILL", src(), ahead).expect("create drill"));
    let tap = drilling(CycleChoice::Tap, Hole { floor_z: STEP, ..hole(3.4) }, 4.0);
    h.execute(&world, CreateOperation::new(&world, "Op1", "TAP-M8", src(), tap).expect("create tap"));
    let row = PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 2, spacing: 40.0 };
    let members = ["Drill1".to_owned(), "Op1".to_owned()];
    h.execute(&world, CreatePatternFolder::new(&world, &row, Default::default(), &members).expect("folder"));
    for op in ["Drill1", "Op1"] {
        h.execute(&world, GenerateOperation::new(&world, op).unwrap_or_else(|e| panic!("generate {op}: {e}")));
    }
    assert_eq!(blocking_warnings(&world), Vec::<String>::new(), "copy 1 is in one 6.8 mm hole");
    posting::post_setup_unwritten(&world).err()
}

#[test]
fn a_copy_of_the_tap_over_a_smaller_lower_hole_is_refused_at_the_post() {
    // The tap is generated at copy 1, where nothing is wrong: the check of
    // the copies has to say it.
    let why = copied(6.7).expect("the smaller lower hole of copy 2 is refused");
    assert!(why.contains("Op1") && why.contains("copy 2") && why.contains("not there at copy 1"), "{why}");
    assert_eq!(copied(6.8), None, "the same hole at the two copies posts");
}

#[test]
fn a_tap_that_stops_over_the_step_posts() {
    posts("6.8 over 6.7, to z 13", &job(stepped(6.8, 6.7, -2.0), Some((6.65, 1.0)), 3.4, STEP, 13.0));
}

#[test]
fn a_tap_in_the_narrow_bore_of_a_counterbored_hole_posts() {
    // The record of a stepped hole names its narrow bore: 6.8 under a 9.0
    // counterbore is the hole that is tapped, over its whole length.
    let whole = job(stepped(9.0, 6.8, -2.0), None, 3.4, -2.0, 4.0);
    posts("9.0 over 6.8, the 6.8 tapped", &whole);
    // The same with a record at the nominal radius: the counterbore is wider
    // than the thread, so it is not the tapped wall.
    let nominal = job(stepped(9.0, 6.8, -2.0), None, 4.0, -2.0, 4.0);
    posts("9.0 over 6.8, the 6.8 declared as 8.0", &nominal);
}

#[test]
fn a_tap_in_a_hole_declared_at_its_nominal_size_posts() {
    // One 6.8 mm hole, with a record at the thread's 8.0 mm that is shorter
    // than its wall: the model's wall is the tap's own, below z 12 too.
    let short = job(stepped(6.8, 6.8, -2.0), None, 4.0, STEP, 4.0);
    posts("6.8 declared as 8.0", &short);
}

#[test]
fn a_counterbore_inside_the_thread_needs_a_record_at_the_tap_drill_radius() {
    // The limit: 7.6 over 6.8 with a record at 4.0 has the shape of 7.6 over
    // 6.7, which is wrong if the 7.6 is the tapped hole. The user has to say
    // which hole it is, and the refusal says how.
    for up in [7.6, 8.0] {
        let world = job(stepped(up, 6.8, -2.0), None, 4.0, -2.0, 4.0);
        refused(&format!("{up} over 6.8, the 6.8 declared as 8.0"), &world);
        let why = posting::post_setup_unwritten(&world).expect_err("held");
        assert!(why.contains("stop it above a smaller hole") && why.contains("set the diameter of the hole to its drill size"), "{why}");
        posts(&format!("{up} over 6.8, the way round"), &job(stepped(up, 6.8, -2.0), None, 3.4, -2.0, 4.0));
    }
}

/// The tap in a setup that turns the part by `a` degrees about X (3+2). The
/// model leans by the same angle the other way, so its hole stands along the
/// tool axis of the setup.
fn leaned(part: Mesh, a: f64) -> World {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, AddTool::new(&world, "TAP-M8", tool("TAP-M8")).expect("tap"));
    let (s, c) = (-a).to_radians().sin_cos();
    let mid = (TOP + BOTTOM) / 2.0;
    let lean = |p: Point3| Point3::new(p.x, c * p.y - s * (p.z - mid), mid + s * p.y + c * (p.z - mid));
    let facets = part.facets.iter().map(|t| Triangle::new(lean(t.a), lean(t.b), lean(t.c))).collect();
    h.execute(&world, ImportModel::from_mesh("block", Mesh::from_facets(facets)));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
    h.execute(&world, AlignPartToSetup::angles(&world, "Setup1", [a, 0.0, 0.0]).expect("turn"));
    h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("activate"));
    let stock = SetStock::new(&world, StockShape::FromModel { source: "block".into() }, Location::default());
    h.execute(&world, stock.expect("stock"));
    let tap = drilling(CycleChoice::Tap, Hole { floor_z: STEP, ..hole(3.4) }, 4.0);
    h.execute(&world, CreateOperation::new(&world, "Op1", "TAP-M8", SrcRef::Entity("block".into()), tap).expect("create tap"));
    h.execute(&world, GenerateOperation::new(&world, "Op1").expect("generate tap"));
    world
}

#[test]
fn a_tap_in_a_tilted_setup_over_a_smaller_lower_hole_is_refused() {
    for a in [30.0, 90.0] {
        refused(&format!("6.8 over 6.7, turned by {a}"), &leaned(stepped(6.8, 6.7, -2.0), a));
        posts(&format!("one 6.8, turned by {a}"), &leaned(stepped(6.8, 6.8, -2.0), a));
    }
}
