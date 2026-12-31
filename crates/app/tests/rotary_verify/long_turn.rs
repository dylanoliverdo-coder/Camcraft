//! #9876: a rapid whose posted A goes from 178 to -178 turns the tool
//! back through the bar. The letters of the pose law show a turn of a few
//! degrees there, so the rotary law was silent and the program posted.
//! The post gate now reads the joint angles that the post writes.
//!
//! Provenance: our own fixtures, the two jobs of issue #9876.

use super::*;
use camcraft_app::commands::{CreateSetup, SelectPost, SetSetupWcsFromPivot};
use camcraft_app::schema::PostRef;
use serde_json::{json, Value};

/// Which rotary carries the other.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Nest {
    /// The built-in tilt head: A carries B.
    HeadAb,
    /// A table A under a head B.
    TableAHeadB,
    /// A table B that carries A.
    TableBa,
}

/// The built-in tilt head's file with A travel -`a`..`a`, its rotaries on
/// `nest`; None keeps the travel of the file.
fn machine(nest: Nest, a: Option<f64>) -> tempfile::NamedTempFile {
    let mut m: Value = serde_json::from_str(include_str!("../../../../assets/machines/tilthead.mch")).expect("mch");
    let parts = &mut m["kinematics"]["default"]["parts"][0]["parts"];
    if let Some(a) = a {
        parts[1]["parts"][0]["travel"] = json!({ "min": -a, "max": a });
    }
    let rotary = |r: &Value, inner: Value| {
        let mut r = r.clone();
        r["parts"] = inner;
        r
    };
    let on_table = |mut r: Value| {
        r["nose_to_axis"] = json!(500.0);
        r["axis_to_table"] = json!(200.0);
        r
    };
    let ra = parts[1]["parts"][0].clone();
    let rb = ra["parts"][0].clone();
    let head = rb["parts"].clone();
    match nest {
        Nest::HeadAb => {}
        Nest::TableAHeadB => {
            parts[1]["parts"] = json!([rb]);
            parts[0]["parts"][0]["parts"] = json!([on_table(rotary(&ra, json!([])))]);
        }
        Nest::TableBa => {
            parts[1]["parts"] = head;
            let inner = on_table(rotary(&ra, json!([])));
            parts[0]["parts"][0]["parts"] = json!([on_table(rotary(&rb, json!([inner])))]);
        }
    }
    m["general"]["model"] = json!("LONG TURN");
    let file = tempfile::Builder::new().suffix(".mch").tempfile().expect("temp file");
    std::fs::write(file.path(), m.to_string()).expect("write mch");
    file
}

/// A regular bar of `n` sides along X, `r` to a corner, the first corner
/// at `turn` degrees from +Y.
fn prism(n: usize, r: f64, turn: f64, x: f64) -> Vec<Triangle> {
    let v = |j: usize, x: f64| {
        let th = std::f64::consts::TAU * j as f64 / n as f64 + turn.to_radians();
        Point3::new(x, r * th.cos(), r * th.sin())
    };
    let mut f = Vec::new();
    for j in 0..n {
        let (a, b, c, d) = (v(j, -x), v(j + 1, -x), v(j, x), v(j + 1, x));
        f.push(Triangle::new(a, b, d));
        f.push(Triangle::new(a, d, c));
        f.push(Triangle::new(Point3::new(-x, 0.0, 0.0), b, a));
        f.push(Triangle::new(Point3::new(x, 0.0, 0.0), c, d));
    }
    f
}

struct Job {
    part: Vec<Triangle>,
    half: f64,
    stock: f64,
    /// Ball, flute, shank diameter and length, holder diameter and length.
    tool: [f64; 6],
    stepover: f64,
    cap: f64,
    top: f64,
    bottom: f64,
    clearance: f64,
    radial: bool,
}

/// The first job of the issue: a square bar and an 8 mm ball.
fn square() -> Job {
    let part = prism(4, 4.0 * std::f64::consts::SQRT_2, 45.0, 10.0);
    Job { part, half: 10.0, stock: 12.0, tool: [8.0, 10.0, 8.0, 60.0, 40.0, 25.0], stepover: 3.6, cap: 90.0, top: 4.0, bottom: 0.5, clearance: 60.0, radial: true }
}

/// The second job: a hexagon bar, a 2 mm ball under an 8 mm shank.
fn hexagon() -> Job {
    Job { part: prism(6, 6.0, 0.0, 6.0), half: 6.0, stock: 13.0, tool: [2.0, 6.0, 8.0, 40.0, 30.0, 30.0], stepover: 1.0, cap: 180.0, top: 6.0, bottom: 1.0, clearance: 12.0, radial: false }
}

fn mount(world: &World, h: &mut History, mch: &tempfile::NamedTempFile, post: &str) {
    h.execute(world, LoadMachine::from_file(world, mch.path()).expect("mount"));
    h.execute(world, SelectPost::new(world, PostRef::Named(post.into())).expect("post"));
    let g54 = Location { pos: Point3::new(0.0, 0.0, 0.0), rot: IDENTITY_Q };
    h.execute(world, SetWcsOrigin::new(world, g54).expect("G54"));
}

/// The job generated on `mch`; `late` mounts the machine after the path.
fn world_of(job: &Job, mch: &tempfile::NamedTempFile, post: &str, late: bool) -> World {
    let world = new_world();
    let mut h = History::default();
    if !late {
        mount(&world, &mut h, mch, post);
        // A table that turns the work: its line goes through the work zero (#5455).
        h.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
        h.execute(&world, SetSetupWcsFromPivot::new(&world, "Setup1", Some([0.0; 3])).expect("pivot"));
    }
    let mut tool = catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("catalog ball");
    let [ball, flute, shank_d, shank_len, holder_d, holder_len] = job.tool;
    (tool.diameter, tool.corner_r, tool.flute_len) = (ball, ball / 2.0, flute);
    (tool.shank_d, tool.shank_len, tool.holder_d, tool.holder_len) = (shank_d, shank_len, holder_d, holder_len);
    h.execute(&world, AddTool::new(&world, "BALL", tool).expect("tool"));
    let lying = Location { pos: Point3::new(-job.half, 0.0, 0.0), rot: quat_from_axis_angle(1, std::f64::consts::FRAC_PI_2) };
    h.execute(&world, SetStock::new(&world, StockShape::Cylinder { diameter: job.stock, height: 2.0 * job.half }, lying).expect("stock"));
    h.execute(&world, ImportModel::from_mesh("bar", Mesh::from_facets(job.part.clone())));
    let radius = |mm: f64| job.radial.then(|| RadialHeight::of(RadialSource::StockOd, mm));
    let mut op = params(Kind::Parallel, job.clearance);
    let OpParams::RotaryParallel { stepover, max_tilt_deg, top_z, bottom_z, clearance_r, retract_r, stated_axis, .. } = &mut op else { unreachable!("the parallel params") };
    (*stepover, *max_tilt_deg) = (Some(job.stepover), job.cap);
    (*top_z, *bottom_z) = (Height::fixed(job.top), Height::fixed(job.bottom));
    (*clearance_r, *retract_r) = (radius(9.0), radius(7.0));
    *stated_axis = Some([1.0, 0.0, 0.0]);
    h.execute(&world, CreateOperation::new(&world, "OP", "BALL", SrcRef::Entity("bar".into()), op).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "OP").expect("generate"));
    if late {
        mount(&world, &mut h, mch, post);
    }
    world
}

/// The gate's problems of the kind of this law.
fn turns(world: &World) -> Vec<String> {
    let report = posting::verification_report(world);
    let kinds = report.kind_names();
    report.problems.iter().zip(kinds).filter(|(_, k)| *k == Some("rotary_turn")).map(|(p, _)| p.clone()).collect()
}

fn held(world: &World, tag: &str, from: &str, to: &str) {
    let found = turns(world);
    let [why] = found.as_slice() else { panic!("{tag}: one finding names the rapid: {found:?}, {:?}", posting::verification_report(world).problems) };
    assert!(why.starts_with("OP: move ") && why.contains(from) && why.contains(to) && why.contains("through the part"), "{tag}: {why}");
    blocks(world, tag);
}

fn program(world: &World, tag: &str) -> String {
    let path = tmp_nc(tag);
    let posted = posting::post_setup(world, &path).unwrap_or_else(|e| panic!("{tag} posts: {e}"));
    let _ = std::fs::remove_file(&path);
    posted.program
}

#[test]
fn a_rapid_over_a180_on_the_tilt_head_holds_the_post() {
    for a in [200.0, 360.0] {
        let world = world_of(&square(), &machine(Nest::HeadAb, Some(a)), "Fanuc", false);
        held(&world, "lt-square", "from A178.235 B0", "to A-178.235 B0");
    }
}

#[test]
fn a_wide_shank_over_a180_holds_the_post_that_verify_let_out_in_silence() {
    let world = world_of(&hexagon(), &machine(Nest::HeadAb, Some(200.0)), "Fanuc", false);
    assert!(blocking(&cache(&world)).is_empty(), "the law of the letters stays silent");
    held(&world, "lt-hex", "from A178.073 B0", "to A-178.85");
}

#[test]
fn a_path_made_before_its_machine_is_judged_at_the_post() {
    let world = world_of(&square(), &machine(Nest::HeadAb, Some(200.0)), "Fanuc", true);
    assert_eq!(status(&world), OpStatus::Ok, "the mount leaves the path fresh");
    held(&world, "lt-late", "from A178.235 B0", "to A-178.235 B0");
}

#[test]
fn the_other_machines_with_a_as_the_outer_factor_hold_the_same_rapid() {
    for nest in [Nest::TableAHeadB, Nest::TableBa] {
        let world = world_of(&square(), &machine(nest, Some(200.0)), "Fanuc", false);
        held(&world, "lt-table", "from A178.235 B0", "to A-178.235 B0");
    }
}

/// The Haas post writes A alone and counts on through 180: no long turn.
/// The same document through the text of the Fanuc post is held.
#[test]
fn a_post_that_counts_on_through_180_still_posts() {
    let world = world_of(&square(), &machine(Nest::TableAHeadB, Some(720.0)), "Haas", false);
    assert_eq!(turns(&world), Vec::<String>::new());
    let text = program(&world, "lt-haas");
    let a: Vec<f64> = text.split_whitespace().filter_map(|w| w.strip_prefix('A')?.parse().ok()).collect();
    assert!(a.iter().any(|v| v.abs() > 180.0), "A counts on past 180: {a:?}");
    // The last word is the A0 of the program end, after the operation.
    let (end, a) = a.split_last().expect("A words");
    assert_eq!(*end, 0.0);
    assert!(a.windows(2).all(|w| (w[1] - w[0]).abs() < 180.0), "no turn back: {a:?}");
    let fanuc = posting::builtin_post_text("Fanuc").expect("script");
    let path = tmp_nc("lt-explicit");
    let why = posting::post_script(&world, &path, fanuc).expect_err("the given script writes the long turn");
    assert!(why.contains("from A178.235 B0") && !path.exists(), "{why}");
}

/// The built-in file stops A at 120: refused for the travel, as before.
#[test]
fn the_shipped_tilt_head_is_refused_for_its_travel() {
    let world = world_of(&square(), &machine(Nest::HeadAb, None), "Fanuc", false);
    let text = format!("{:?}", posting::verification_report(&world).problems);
    assert!(text.contains("the travel is -120.000..120.000"), "{text}");
    blocks(&world, "lt-builtin");
}

/// A pass over the upper half never comes near A180 and posts.
#[test]
fn a_pass_over_the_top_posts() {
    let world = world_for(Kind::Parallel, 12.4, 25.0);
    let mut h = History::default();
    let mch = machine(Nest::HeadAb, Some(200.0));
    h.execute(&world, LoadMachine::from_file(&world, mch.path()).expect("mount"));
    assert_eq!(posting::verification_report(&world).problems, Vec::<String>::new());
    let _ = program(&world, "lt-top");
}
