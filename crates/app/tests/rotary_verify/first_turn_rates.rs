//! #9914: the first turn at the post, for each combination of rapid rates
//! that the machine file states and does not state, and the words of the
//! finding: the zero of its numbers, and the post that it is about.
//!
//! Provenance: our own fixtures, the jobs of the two reviews of PR #9977. The
//! rates are inputs, not those of a machine.

use super::first_turn::{b_outside, contour, first_turns, parallel, round_bar};
use super::*;
use camcraft_app::commands::{CreateSetup, SelectPost, SetSetupWcsFromPivot};
use camcraft_app::machine::tilt_chain::JointTrack;
use camcraft_app::schema::PostRef;
use camcraft_app::stock::stock_mesh;
use camcraft_app::tools::Tool;
use serde_json::{json, Value};

const LETTERS: [&str; 3] = ["Z", "A", "B"];
/// The rates of the second review: Z in mm/min, A and B in deg/min.
const RATES: [f64; 3] = [10000.0, 1800.0, 10800.0];

/// The file of the tilt head with B outside A, with the rapid rates of Z, A
/// and B of `mask` (bits Z, A, B), and with no rate for the others.
fn stating(rates: [f64; 3], mask: u8) -> String {
    let mut m: Value = serde_json::from_str(&b_outside(720.0, None)).expect("mch");
    for (k, letter) in LETTERS.iter().enumerate() {
        let rate = if mask >> k & 1 == 1 { json!(rates[k]) } else { Value::Null };
        m["controller"]["synced_configuration"]["parts"][letter]["max_rapid_speed"] = rate;
    }
    m.to_string()
}

/// Mounts the machine file. The post of the document is Fanuc by default.
fn mount(world: &World, h: &mut History, mch: &str) {
    let file = tempfile::Builder::new().suffix(".mch").tempfile().expect("temp file");
    std::fs::write(file.path(), mch).expect("write mch");
    h.execute(world, LoadMachine::from_file(world, file.path()).expect("mount"));
}

/// The round bar of radius 7.5 and 120 mm long with a flat 6 mm from its
/// axis, turned `deg` about X.
fn flat_bar(deg: f64) -> Vec<Triangle> {
    let (s, c) = deg.to_radians().sin_cos();
    let at = |p: Point3| {
        let z = p.z.min(6.0);
        Point3::new(p.x, p.y * c - z * s, p.y * s + z * c)
    };
    round_bar(7.5, 60.0).iter().map(|t| Triangle::new(at(t.a), at(t.b), at(t.c))).collect()
}

/// `op` on `part`, a bar of radius 7.5 along X from -`half` to `half` at the
/// height `up`, with the work zero there and no machine yet.
fn unmounted(part: &[Triangle], half: f64, up: f64, op: OpParams) -> (World, History) {
    let (world, mut h) = (new_world(), History::default());
    h.execute(&world, SetWcsOrigin::new(&world, Location { pos: Point3::new(0.0, 0.0, up), rot: IDENTITY_Q }).expect("G54"));
    let tool = catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("catalog ball");
    h.execute(&world, AddTool::new(&world, "BALL", tool).expect("tool"));
    let lying = Location { pos: Point3::new(-half, 0.0, up), rot: quat_from_axis_angle(1, std::f64::consts::FRAC_PI_2) };
    h.execute(&world, SetStock::new(&world, StockShape::Cylinder { diameter: 15.4, height: 2.0 * half }, lying).expect("stock"));
    let raised = |p: Point3| Point3::new(p.x, p.y, p.z + up);
    let part = part.iter().map(|t| Triangle::new(raised(t.a), raised(t.b), raised(t.c))).collect();
    h.execute(&world, ImportModel::from_mesh("bar", Mesh::from_facets(part)));
    h.execute(&world, CreateOperation::new(&world, "OP", "BALL", SrcRef::Entity("bar".into()), op).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "OP").expect("generate"));
    assert_eq!(status(&world), OpStatus::Ok);
    (world, h)
}

/// The clearance of the jobs on the bar with a flat.
const CLEAR: f64 = 17.7;

/// States the first pose of `OP`: A `a` B180, 3 mm past the end of the bar at
/// the radius of the clearance. The planner is not asked for it: that ring only
/// touches the end of the bar, so the last digit of the mesh decides where the
/// path starts, and each host starts at a different angle (PR #9977).
fn start_at(world: &World, a: f64) {
    let (s, c) = a.to_radians().sin_cos();
    let to = Point3::new(-63.0, -CLEAR * s, -CLEAR * c);
    let mut cached = cache(world);
    let first = &mut cached.path.moves[0];
    (first.from, first.to, first.axis) = (to, to, Some([0.0, -s, -c]));
    model::find_by_name(world, "OP").expect("op").entity_view(world).set(cached);
}

/// What a red row needs to be read on a different host: the first move with
/// all its digits, the joints, the time of each axis at [`RATES`] in minutes,
/// and each problem of the report.
fn reading(world: &World) -> String {
    let first = cache(world).path.moves[0];
    let machine = camcraft_app::machine::of_setup(world, None).1.expect("mounted");
    let joints = JointTrack::new(&machine).step(&first).and_then(Result::ok).map(|s| s.joints);
    let times = joints.map(|j| [(first.to.z - CLEAR).abs() / RATES[0], j[0].abs() / RATES[1], j[1].abs() / RATES[2]]);
    let problems = posting::verification_report(world).problems;
    format!("{first:?}, joints {joints:?}, times of Z, A, B {times:?}, problems {problems:#?}")
}

/// At the stated rates the tool goes 4.4 mm into the bar. A user who takes one
/// number, or each one, out of the file gets no program.
#[test]
fn a_strike_is_held_with_each_rate_taken_out_of_the_machine_file() {
    let (world, mut h) = unmounted(&flat_bar(120.0), 60.0, 0.0, contour(7.5, CLEAR));
    start_at(&world, -45.0);
    let words = ["", " Z", " A", " Z and A", " B", " Z and B", " A and B", " Z and A and B"];
    let mut red = Vec::new();
    for mask in 0..8 {
        mount(&world, &mut h, &stating(RATES, mask));
        let found = first_turns(&world);
        // The way in proportion strikes nothing here, so the rate is the cure.
        let cure = format!("states no rapid rate for{}, ", words[usize::from(!mask & 7)]);
        if matches!(found.as_slice(), [w] if w.contains("to A-45 B180, ") && w.contains("through the part") && w.contains(&cure) == (mask != 7)) {
            blocks(&world, "ftr-far");
        } else {
            red.push(format!("stated {mask:03b}: {}", reading(&world)));
        }
    }
    assert!(red.is_empty(), "{} of 8 rows are red (bits B, A, Z):\n{}", red.len(), red.join("\n"));
}

/// Two poses to each side of the edge, with the rates of A and B stated, and
/// with Z stated or not. Each is read also a hair and one step of the program
/// (0.001 degrees) to its two sides: the last digit does not turn the verdict.
#[test]
fn the_last_digit_of_the_first_pose_does_not_turn_the_verdict() {
    let (world, mut h) = unmounted(&flat_bar(120.0), 60.0, 0.0, contour(7.5, CLEAR));
    let mut red = Vec::new();
    for mask in [6, 7] {
        mount(&world, &mut h, &stating(RATES, mask));
        // The depth in the bar, from points of the tool and not from the law:
        // 6.7, 0.7, -0.3 and -1.8 mm.
        for (a, strikes) in [(-33.75, true), (61.875, true), (67.5, false), (78.75, false)] {
            for hair in [-1e-3, -1e-9, 0.0, 1e-9, 1e-3] {
                start_at(&world, a + hair);
                if first_turns(&world).is_empty() == strikes {
                    red.push(format!("stated {mask:03b}, A{a} and {hair:e}, strikes {strikes}: {}", reading(&world)));
                }
            }
        }
    }
    assert!(red.is_empty(), "{} of 40 rows are red (bits B, A, Z):\n{}", red.len(), red.join("\n"));
}

/// Passes that open on the near side post at each combination, with slow and
/// with fast rotaries.
#[test]
fn a_right_job_posts_with_each_rate_taken_out_of_the_machine_file() {
    let (world, mut h) = unmounted(&round_bar(7.5, 16.0), 16.0, 0.0, parallel());
    for (rates, mask) in [[60000.0, 100.0, 1000.0], [100.0, 60000.0, 6000.0]].into_iter().flat_map(|r| (0..8).map(move |m| (r, m))) {
        mount(&world, &mut h, &stating(rates, mask));
        assert_eq!(posting::verification_report(&world).problems, Vec::<String>::new(), "rates {rates:?}, stated {mask:03b}");
        let path = tmp_nc("ftr-near");
        let program = posting::post_setup(&world, &path).expect("posts").program;
        let _ = std::fs::remove_file(&path);
        assert!(program.contains(" A44.175"), "{program:.900}");
    }
}

/// The numbers are those of the program: with the bar and the work zero 50 mm
/// up, the clearance and the target are 50 mm less than in the document.
#[test]
fn the_words_are_those_of_the_program() {
    for up in [0.0, 50.0] {
        let (world, mut h) = unmounted(&round_bar(7.5, 16.0), 16.0, up, contour(7.5, up + 17.5));
        mount(&world, &mut h, &stating(RATES, 7));
        let (found, first) = (first_turns(&world), cache(&world).path.moves[0].to);
        let target = format!("then one rapid goes to Z{:.3} and turns", first.z - up);
        assert!(matches!(found.as_slice(), [w] if w.contains(" Z17.500 with the tool at A0 B0") && w.contains(&target)), "{up} up, {target}: {found:?}");
    }
}

/// The post of the document is read where a different one is given at the
/// post. The finding is then about the selected post, and it says so.
#[test]
fn a_finding_names_the_post_that_writes_the_turn() {
    let (world, mut h) = unmounted(&round_bar(7.5, 16.0), 16.0, 0.0, contour(7.5, 17.5));
    mount(&world, &mut h, &stating(RATES, 7));
    let given = |script: &str| {
        let path = tmp_nc("ftr-given");
        let why = posting::post_script(&world, &path, posting::builtin_post_text(script).expect("script")).expect_err("held");
        assert!(!path.exists());
        why
    };
    let why = given("Haas");
    assert!(why.contains("the selected post, Fanuc (built-in), goes to X7.500") && why.contains("If a different post writes the program, select that post first"), "{why}");
    h.execute(&world, SelectPost::new(&world, PostRef::Named("Haas".into())).expect("post"));
    assert_eq!(first_turns(&world), Vec::<String>::new(), "the cure of the text");
    let why = given("Fanuc");
    assert!(why.contains("the given post goes to X7.500") && !why.contains("select that post"), "{why}");
}

/// A bar of `w` x `h` mm and `len` mm long with a Rotary Contour whose clearance
/// is 10 mm over its corners, and a ball of 6 with a holder of d63 from 100 mm:
/// the jobs of #10108. The first pose is A `a` B180, 3 mm past the end at `end`
/// (-1 or 1).
fn bar_job(size: (f64, f64, f64), a: f64, end: f64) -> (World, History) {
    bar_on(None, size, a, end)
}

/// The same job made on the table machine `mch`, with its lines through the
/// work zero.
fn bar_on(mch: Option<&str>, (w, h, len): (f64, f64, f64), a: f64, end: f64) -> (World, History) {
    let (world, mut hist) = (new_world(), History::default());
    hist.execute(&world, SetWcsOrigin::new(&world, Location { pos: Point3::ZERO, rot: IDENTITY_Q }).expect("G54"));
    if let Some(mch) = mch {
        mount(&world, &mut hist, mch);
        hist.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
        hist.execute(&world, SetSetupWcsFromPivot::new(&world, "Setup1", Some([0.0; 3])).expect("pivot"));
    }
    let ball = catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("catalog ball");
    let tool = Tool { flute_len: 10.0, shank_len: 90.0, holder_d: 63.0, holder_len: 60.0, ..ball };
    hist.execute(&world, AddTool::new(&world, "BALL", tool).expect("tool"));
    let shape = StockShape::Box { dx: len, dy: w, dz: h };
    let low = |p: Point3| Point3::new(p.x, p.y, p.z - h / 2.0);
    let part = stock_mesh(&shape).expect("a box").iter().map(|t| Triangle::new(low(t.a), low(t.b), low(t.c))).collect();
    hist.execute(&world, SetStock::new(&world, shape, Location { pos: low(Point3::ZERO), rot: IDENTITY_Q }).expect("stock"));
    hist.execute(&world, ImportModel::from_mesh("bar", Mesh::from_facets(part)));
    let corner = (w / 2.0).hypot(h / 2.0);
    let op = contour(corner, corner + 10.0);
    hist.execute(&world, CreateOperation::new(&world, "OP", "BALL", SrcRef::Entity("bar".into()), op).expect("create"));
    hist.execute(&world, GenerateOperation::new(&world, "OP").expect("generate"));
    let (s, c) = a.to_radians().sin_cos();
    let to = Point3::new(end * (len / 2.0 + 3.0), -(corner + 10.0) * s, -(corner + 10.0) * c);
    let mut cached = cache(&world);
    let first = &mut cached.path.moves[0];
    (first.from, first.to, first.axis) = (to, to, Some([0.0, -s, -c]));
    model::find_by_name(&world, "OP").expect("op").entity_view(&world).set(cached);
    (world, hist)
}

/// The bars of the issue: 50 mm long, with the first pose at X-28.
fn box_job((w, h): (f64, f64), a: f64) -> (World, History) {
    bar_job((w, h, 50.0), a, -1.0)
}

/// A flat bar fills little of the cylinder that holds it. The turn is far from
/// the metal in each order of the axes, so no rate has to be stated.
#[test]
fn a_right_job_on_a_flat_bar_is_judged_with_each_rate_taken_out() {
    for (size, a) in [((60.0, 8.0), 82.286), ((20.0, 100.0), 80.485), ((50.0, 50.0), 80.0), ((50.0, 50.0), 45.0)] {
        let (world, mut h) = box_job(size, a);
        for mask in 0..8 {
            mount(&world, &mut h, &stating(RATES, mask));
            assert_eq!(first_turns(&world), Vec::<String>::new(), "{size:?} A{a}, stated {mask:03b}");
        }
    }
}

/// The same bars with the tool under them: held, whatever the file states.
#[test]
fn a_strike_on_a_flat_bar_is_held_with_each_rate_taken_out() {
    for size in [(60.0, 8.0), (20.0, 100.0)] {
        let (world, mut h) = box_job(size, 0.5);
        for mask in 0..8 {
            mount(&world, &mut h, &stating(RATES, mask));
            let found = first_turns(&world);
            assert!(matches!(found.as_slice(), [w] if w.contains(" B180, ") && w.contains("and the tool goes through the ")), "{size:?}, stated {mask:03b}: {found:?}");
        }
        blocks(&world, "ftr-under");
    }
}

/// The holder passes this flat bar by about 1 mm in one order of the axes, so the
/// turn is not judged without the rates. The text says which to state, and with
/// them the turn is judged.
#[test]
fn a_turn_that_is_not_judged_names_the_rates_to_state() {
    let (world, mut h) = box_job((60.0, 30.0), 51.5);
    for (mask, names) in [(0, "Z and A and B"), (1, "A and B"), (2, "Z and B"), (4, "Z and A")] {
        mount(&world, &mut h, &stating(RATES, mask));
        let found = first_turns(&world);
        let want = format!("cannot be judged: the machine states no rapid rate for {names}, so each order of the axes is read, and the turn has too many places to read: state it in the machine file");
        assert!(matches!(found.as_slice(), [w] if w.contains(&want) && !w.contains("other way round")), "stated {mask:03b}: {found:?}");
    }
    blocks(&world, "ftr-unread");
    mount(&world, &mut h, &stating(RATES, 7));
    assert_eq!(first_turns(&world), Vec::<String>::new(), "the cure of the text");
}

/// The holder passes this long bar and the spindle housing over it goes 10 mm
/// into it with B near 99 degrees and Z still up. The turn is not said to be
/// clear. Without a stated housing, or on a short bar, it is.
#[test]
fn a_turn_with_the_spindle_housing_in_the_bar_is_not_proven_clear() {
    let (world, mut h) = bar_job((20.0, 100.0, 400.0), 45.0, -1.0);
    mount(&world, &mut h, &stating(RATES, 0));
    let found = first_turns(&world);
    assert!(matches!(found.as_slice(), [w] if w.contains("cannot be judged: the machine states no rapid rate for Z and A and B")), "{found:?}");
    blocks(&world, "ftr-housing");
    let mut bare: Value = serde_json::from_str(&stating(RATES, 0)).expect("mch");
    for key in ["body_diameter", "body_length"] {
        let spindle = bare.pointer_mut("/kinematics/default/parts/0/parts/1/parts/0/parts/0/parts/0/spindle").expect("a spindle");
        assert!(spindle.as_object_mut().expect("keys").remove(key).is_some(), "{key}");
    }
    mount(&world, &mut h, &bare.to_string());
    assert_eq!(first_turns(&world), Vec::<String>::new(), "the tool alone is clear");
}

/// The shipped horizontal machine with no rapid rates. Its B table turns the
/// part; `rollover` says if it can go round the other way.
fn horizontal(rollover: Option<bool>) -> String {
    let text = posting::builtin_machine_text("Horizontal 5-axis A/B (G550-style, MMS2)").expect("shipped");
    let mut m: Value = serde_json::from_str(text).expect("mch");
    let b = m.pointer_mut("/kinematics/default/parts/0/parts/0/parts/0").expect("B on A on the table");
    assert_eq!(b["name"], "B");
    b["rollover"] = json!(rollover);
    m.to_string()
}

/// A table that can wrap goes to B-180 for B180, and that way the holder goes
/// 20 mm into the bar. The posted way alone is not enough to say that it is
/// clear. Where the file states that B does not wrap, it is.
#[test]
fn a_table_that_can_go_the_other_way_round_is_proven_on_both() {
    for (rollover, clear) in [(Some(false), true), (None, false), (Some(true), false)] {
        let (world, _) = bar_on(Some(&horizontal(rollover)), (60.0, 40.0, 120.0), 60.0, 1.0);
        let found = first_turns(&world);
        // The step that the text names does not make the other way read.
        let more = "state it in the machine file. With each rate stated the work is still not read on the other way round of table B, not the posted one (if the control always turns B the posted way, state rollover false and the travel for B in the machine file)";
        let refused = matches!(found.as_slice(), [w] if w.contains("cannot be judged: the machine states no rapid rate for Z and A and B") && w.contains(more));
        assert!(if clear { found.is_empty() } else { refused }, "rollover {rollover:?}: {found:?}");
        if !clear {
            blocks(&world, "ftr-round");
        }
    }
}
