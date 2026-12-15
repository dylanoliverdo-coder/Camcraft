//! The post section of a part-in-spindle setup (#4486): the stock's
//! `G43 H`, one work offset and one spindle word for each table station,
//! X in radius by the station's side, no tool change; a tool with no
//! station is refused by name.
//! Gate map (M4.4): covers app::part_in_spindle, app::posting, post::post::table_station.
use super::*;

const GOLDEN: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/nc/tormach/part_in_spindle_stations.nc");
pub(super) const LEFT: &str = "TURN-LEFT";
const RIGHT: &str = "TURN-RIGHT";

/// The bar on a mill that states its safe Z, in part-in-spindle mode
/// with a rated collet, and two fixed-rpm inserts in the library.
pub(super) fn bench() -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    // A 32 mm long bar of stock; the part ends 2 mm below its free end,
    // so the facing cut removes stock only.
    let at = Location { pos: Point3::new(0.0, 0.0, -16.0), ..Location::default() };
    let stock = SetStock::new(&world, camcraft_app::stock::StockShape::Cylinder { diameter: 12.0, height: 32.0 }, at);
    h.execute(&world, stock.expect("bar stock"));
    let part = revolve(&[(0.0, -16.0), (6.0, -16.0), (6.0, 2.0), (5.0, 2.0), (5.0, 14.0), (0.0, 14.0)], 16, 0.0);
    h.execute(&world, ImportModel::from_mesh("bar", part));
    let mill = Machine {
        model: "TestBench mill".into(),
        vendor: "Camcraft Testbench".into(),
        kind: Some("mill".into()),
        spindle_min: Some(100.0),
        spindle_max: Some(10000.0),
        safe_retract_z: Some(0.0),
        ..Default::default()
    };
    h.execute(&world, LoadMachine::new(&world, "mill.mch".into(), Some(mill)).expect("mill with a safe Z"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    h.execute(&world, SetPartInSpindle::new(&world, "Setup1", Some(holding())).expect("mode on"));
    h.execute(&world, SetSetupWorkholdingRpm::new(&world, "Setup1", Some(4000.0)).expect("collet rating"));
    for name in [LEFT, RIGHT] {
        let mut tool = catalog().into_iter().find(|(n, _)| *n == INSERT).map(|(_, t)| t).expect("insert");
        tool.rpm = 3000.0;
        tool.turning = None;
        h.execute(&world, AddTool::new(&world, name, tool).expect("fixed-rpm insert"));
    }
    (world, h)
}

pub(super) fn face(world: &World, h: &mut History, name: &str, tool: &str) {
    h.execute(world, create(world, name, tool, facing()).expect("turning is admitted"));
    h.execute(world, GenerateOperation::new(world, name).expect("generate"));
}

pub(super) fn post(world: &World, tag: &str) -> Result<String, String> {
    let out = std::env::temp_dir().join(format!("camcraft-4486-{tag}-{}.nc", std::process::id()));
    let posted = posting::post_script(world, &out, TORMACH_MILL);
    let _ = std::fs::remove_file(&out);
    posted.map(|p| p.program)
}

/// The program's lines from the comment that names `op` to its final `M5`.
fn section<'a>(text: &'a str, op: &str) -> Vec<&'a str> {
    let lines: Vec<&str> = text.lines().collect();
    let from = lines.iter().position(|l| l.starts_with('(') && l.contains(op)).unwrap_or_else(|| panic!("no {op} in\n{text}"));
    let offset = lines[from..].iter().position(|l| l.starts_with("G43 ")).expect("section applies its length offset");
    let len = offset + lines[from + offset..].iter().position(|l| *l == "M5").unwrap_or_else(|| panic!("{op} never stops in\n{text}"));
    lines[from..from + len].to_vec()
}

/// The value of each `letter` word on the section's motion lines.
fn words(lines: &[&str], letter: char) -> Vec<f64> {
    lines
        .iter()
        .filter(|l| l.starts_with("G0 ") || l.starts_with("G1 "))
        .flat_map(|l| l.split(' '))
        .filter_map(|w| w.strip_prefix(letter))
        .map(|v| v.parse::<f64>().unwrap_or_else(|_| panic!("{letter}{v} is no number")))
        .collect()
}

/// Loading is mandatory before the stock offset, spindle start or motion.
fn assert_load_stop(text: &str, op: &str, setup: &str, register: u32) {
    let sec = section(text, op);
    let message = format!("(MSG, LOAD STOCK FOR {setup} - G43 H{register})");
    let load = sec.iter().position(|l| *l == message).unwrap_or_else(|| panic!("no load instruction: {sec:?}"));
    assert!(load > 0 && sec[load - 1] == "M5", "stop the spindle before loading: {sec:?}");
    assert_eq!(sec.get(load + 1), Some(&"M0"), "an optional stop cannot require loading: {sec:?}");
    let offset = format!("G43 H{register}");
    assert_eq!(sec.get(load + 2).copied(), Some(offset.as_str()), "load before applying the stock offset: {sec:?}");
    assert!(
        !sec[..load].iter().any(|l| l.starts_with("G0 ") || l.starts_with("G1 ") || l.starts_with('S') || l.starts_with("G43 ")),
        "no station motion, spindle start or stock offset before loading: {sec:?}"
    );
}

#[test]
fn program_start_requires_loading_stock_before_the_offset_and_station_motion() {
    let (world, mut h) = bench();
    h.execute(&world, SetTableStation::put(&world, "Setup1", station(LEFT, 2)).expect("-X station"));
    face(&world, &mut h, "F1", LEFT);
    let text = post(&world, "initial-load").expect("part-in-spindle posts");
    assert_load_stop(&text, "F1", "Setup1", 255);
}

#[test]
fn milling_then_part_in_spindle_with_continue_requires_loading_stock() {
    use camcraft_app::commands::SetPostOptions;
    use camcraft_app::schema::{BetweenSetups, PostOptions};

    let (world, mut h) = bench();
    h.execute(&world, SetPartInSpindle::new(&world, "Setup1", None).expect("ordinary milling setup"));
    let mill = "EM-0400-2FL";
    let mut tool = catalog().into_iter().find(|(n, _)| *n == mill).map(|(_, t)| t).expect("end mill");
    tool.rpm = 8000.0;
    h.execute(&world, AddTool::new(&world, mill, tool).expect("add end mill"));
    let params = OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        tilt: None,
        blend_turns: false,
        blend_radius: None,
        stepover: 3.0,
        clearance_z: Height::fixed(25.0),
        cut_z: Height::fixed(15.5),
        top_z: None,
        stepdown: None,
        feed: 150.0,
        plunge_feed: 80.0,
        climb: true,
        picks: Default::default(),
    };
    h.execute(&world, create(&world, "P1", mill, params).expect("mill face in Setup1"));
    h.execute(&world, GenerateOperation::new(&world, "P1").expect("generate mill face"));
    h.execute(&world, CreateSetup::new(&world, Some("Setup2"), None).expect("Setup2"));
    let at = Location { pos: Point3::new(0.0, 0.0, -16.0), ..Location::default() };
    let stock = SetStock::new(&world, camcraft_app::stock::StockShape::Cylinder { diameter: 12.0, height: 32.0 }, at);
    h.execute(&world, stock.expect("Setup2 bar stock"));
    h.execute(&world, SetPartInSpindle::new(&world, "Setup2", Some(holding())).expect("mode on"));
    h.execute(&world, SetSetupWorkholdingRpm::new(&world, "Setup2", Some(4000.0)).expect("collet rating"));
    h.execute(&world, SetTableStation::put(&world, "Setup2", station(LEFT, 2)).expect("-X station"));
    face(&world, &mut h, "F1", LEFT);
    let options = PostOptions { between_setups: BetweenSetups::Continue, ..PostOptions::default() };
    h.execute(&world, SetPostOptions::new(&world, options).expect("Continue between setups"));
    let text = post(&world, "mill-to-stock").expect("mixed program posts");
    let tool_change = text.find(" M6").expect("milling loads a cutter");
    let load = text.find("(MSG, LOAD STOCK FOR Setup2 - G43 H255)").expect("load stock instruction");
    assert!(tool_change < load, "the program mills before it loads stock: {text}");
    assert_load_stop(&text, "F1", "Setup2", 255);
}

#[test]
fn a_different_holding_with_continue_requires_loading_its_stock_and_register() {
    use camcraft_app::commands::SetPostOptions;
    use camcraft_app::schema::{BetweenSetups, PostOptions};

    let (world, mut h) = bench();
    h.execute(&world, SetTableStation::put(&world, "Setup1", station(LEFT, 2)).expect("-X station"));
    face(&world, &mut h, "F1", LEFT);
    h.execute(&world, CreateSetup::new(&world, Some("Setup2"), None).expect("Setup2"));
    let at = Location { pos: Point3::new(0.0, 0.0, -16.0), ..Location::default() };
    let stock = SetStock::new(&world, camcraft_app::stock::StockShape::Cylinder { diameter: 12.0, height: 32.0 }, at);
    h.execute(&world, stock.expect("Setup2 bar stock"));
    let other = Holding { h_register: 254, ..holding() };
    h.execute(&world, SetPartInSpindle::new(&world, "Setup2", Some(other)).expect("another holding"));
    h.execute(&world, SetSetupWorkholdingRpm::new(&world, "Setup2", Some(4000.0)).expect("collet rating"));
    h.execute(&world, SetTableStation::put(&world, "Setup2", station(LEFT, 2)).expect("the same table station"));
    face(&world, &mut h, "F2", LEFT);
    let options = PostOptions { between_setups: BetweenSetups::Continue, ..PostOptions::default() };
    h.execute(&world, SetPostOptions::new(&world, options).expect("Continue between setups"));
    let text = post(&world, "holding-change").expect("both holdings post");
    assert_load_stop(&text, "F1", "Setup1", 255);
    assert_load_stop(&text, "F2", "Setup2", 254);
}

#[test]
fn a_part_in_spindle_program_posts_through_the_mill_post_with_its_station_words() {
    let (world, mut h) = bench();
    let right = TableStation { side: ApproachSide::PlusX, spindle: SpindleDir::M4, ..station(RIGHT, 3) };
    h.execute(&world, SetTableStation::put(&world, "Setup1", station(LEFT, 2)).expect("-X station"));
    h.execute(&world, SetTableStation::put(&world, "Setup1", right).expect("+X station"));
    face(&world, &mut h, "F1", LEFT);
    face(&world, &mut h, "F2", RIGHT);
    let lines = gate(&world);
    assert!(lines.is_empty(), "the program gate passes a setup the post section can write: {lines:?}");
    let text = post(&world, "stations").expect("the part-in-spindle program posts");

    // The stock is the spindle's one length offset, and no tool is changed.
    let first = text.lines().position(|l| l == "G43 H255").unwrap_or_else(|| panic!("no G43 H255 in\n{text}"));
    let after = |w: &str| text.lines().skip(first).any(|l| l.split(' ').any(|x| x == w));
    assert!(!text.lines().any(|l| l.split(' ').any(|w| w == "M6")), "no tool change:\n{text}");
    assert!(!after("G49"), "nothing cancels the stock's length offset between stations:\n{text}");
    let (f1, f2) = (section(&text, "F1"), section(&text, "F2"));
    for (sec, offset, spindle) in [(&f1, "G55", "S3000 M3"), (&f2, "G56", "S3000 M4")] {
        assert!(sec.contains(&"G43 H255"), "the stock's length offset: {sec:?}");
        assert!(sec.iter().any(|l| l.split(' ').any(|w| w == offset)), "the station's own work offset {offset}: {sec:?}");
        assert!(sec.contains(&spindle), "the station's spindle word {spindle}: {sec:?}");
        assert!(!sec.iter().any(|l| l.split(' ').any(|w| w == "G54")), "never the setup's own offset: {sec:?}");
    }
    // X is the radius, signed by the station's side: the same facing cut
    // reads +r from the -X station and -r from the +X station, Z alike.
    let (x1, x2) = (words(&f1, 'X'), words(&f2, 'X'));
    // The cut starts 0.5 mm outside the 6 mm bar radius and passes the
    // centre by the insert's 0.8 mm nose: a radius word, never a diameter.
    let (lo, hi) = x1.iter().fold((f64::MAX, f64::MIN), |(lo, hi), x| (lo.min(*x), hi.max(*x)));
    assert_eq!((lo, hi), (-0.8, 6.5), "-X station: X = +r, in radius: {x1:?}");
    assert_eq!(x2, x1.iter().map(|x| if *x == 0.0 { 0.0 } else { -x }).collect::<Vec<_>>(), "+X station: X = -r");
    assert_eq!(words(&f1, 'Z'), words(&f2, 'Z'), "Z is the same on each side");
    assert!(words(&f1, 'Y').iter().all(|y| *y == 0.0), "the tools stand on the X axis: {f1:?}");

    if std::env::var_os("WRITE_GOLDEN").is_some() {
        std::fs::write(GOLDEN, &text).expect("write golden");
    }
    assert_eq!(text, std::fs::read_to_string(GOLDEN).expect("golden present"), "{GOLDEN} drifted");
}

#[test]
fn a_tool_with_no_table_station_is_refused_by_name() {
    let (world, mut h) = bench();
    h.execute(&world, SetTableStation::put(&world, "Setup1", station(LEFT, 2)).expect("-X station"));
    face(&world, &mut h, "F1", LEFT);
    face(&world, &mut h, "F2", RIGHT);
    let named = |l: &str| l.contains("F2") && l.contains(RIGHT) && l.contains("Setup1") && l.contains("no table station");
    let lines = gate(&world);
    assert!(lines.iter().any(|l| named(l)), "the gate names the operation, the tool and the setup: {lines:?}");
    assert!(!lines.iter().any(|l| l.contains("F1")), "the tool with a station is not refused: {lines:?}");
    let why = post(&world, "no-station").err().unwrap_or_default();
    assert!(named(&why), "nothing is posted: {why}");
    // The stream door refuses it too: a caller that skips the gate gets no section.
    let stream = posting::stream_records(&world).err().unwrap_or_default();
    assert!(named(&stream), "{stream}");
}

#[test]
fn a_station_work_offset_that_another_setup_posts_at_is_refused_by_name() {
    use camcraft_app::commands::SetSetupWorkOffset;
    let (world, mut h) = bench();
    h.execute(&world, SetTableStation::put(&world, "Setup1", station(LEFT, 2)).expect("-X station"));
    face(&world, &mut h, "F1", LEFT);
    // An ordinary milling setup of the same program, with one operation.
    h.execute(&world, CreateSetup::new(&world, Some("Setup2"), None).expect("mill setup"));
    let mill = "EM-0400-2FL";
    let tool = catalog().into_iter().find(|(n, _)| *n == mill).map(|(_, t)| t).expect("end mill");
    h.execute(&world, AddTool::new(&world, mill, tool).expect("add end mill"));
    let params = OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        tilt: None,
        blend_turns: false,
        blend_radius: None,
        stepover: 3.0,
        clearance_z: Height::fixed(25.0),
        cut_z: Height::fixed(15.5),
        top_z: None,
        stepdown: None,
        feed: 150.0,
        plunge_feed: 80.0,
        climb: true,
        picks: Default::default(),
    };
    h.execute(&world, create(&world, "P1", mill, params).expect("mill face in Setup2"));
    let shared = |lines: &[String]| {
        lines.iter().any(|l| l.contains("Setup1") && l.contains(LEFT) && l.contains("work offset 2") && l.contains("Setup2"))
    };
    assert!(!shared(&gate(&world)), "Setup2 posts at work offset 1: no clash");
    // Setup2 at the station's work offset 2 (slot 1): one G55 for two zeros.
    h.execute(&world, SetSetupWorkOffset::new(&world, "Setup2", Some(1)).expect("Setup2 at work offset 2"));
    let lines = gate(&world);
    assert!(shared(&lines), "the gate names the station's tool, the offset and the two setups: {lines:?}");
}

#[test]
fn two_part_in_spindle_setups_with_different_stations_at_one_work_offset_are_refused_by_name() {
    let (world, mut h) = bench();
    h.execute(&world, SetTableStation::put(&world, "Setup1", station(LEFT, 3)).expect("-X station"));
    face(&world, &mut h, "F1", LEFT);
    // A second part-in-spindle setup of the same program.
    h.execute(&world, CreateSetup::new(&world, Some("Setup2"), None).expect("Setup2"));
    h.execute(&world, SetPartInSpindle::new(&world, "Setup2", Some(holding())).expect("mode on"));
    h.execute(&world, SetSetupWorkholdingRpm::new(&world, "Setup2", Some(4000.0)).expect("collet rating"));
    h.execute(&world, SetTableStation::put(&world, "Setup2", station(LEFT, 3)).expect("the same station"));
    // The clause reads the operations and their tools, not their toolpaths.
    h.execute(&world, create(&world, "F2", LEFT, facing()).expect("turning is admitted in Setup2"));
    let shared = |lines: &[String]| lines.iter().any(|l| l.contains("work offset 3") && l.contains("Setup1") && l.contains("Setup2"));
    let lines = gate(&world);
    assert!(!shared(&lines), "the same station in two setups is one zero: {lines:?}");
    // Setup2 now posts a different station (the other side, M4) at work offset 3.
    let other = TableStation { side: ApproachSide::PlusX, spindle: SpindleDir::M4, ..station(LEFT, 3) };
    h.execute(&world, SetTableStation::put(&world, "Setup2", other).expect("+X station"));
    let lines = gate(&world);
    assert!(shared(&lines), "the gate names the offset and the two setups: {lines:?}");
}

#[test]
fn two_part_in_spindle_setups_at_one_word_with_different_zeros_are_refused_by_name() {
    use camcraft_app::commands::{SetSetupWorkOffset, SetWcsOrigin};
    let (world, mut h) = bench();
    h.execute(&world, SetTableStation::put(&world, "Setup1", station(LEFT, 2)).expect("-X station"));
    face(&world, &mut h, "F1", LEFT);
    // A second part-in-spindle setup on the same bar, the same station and
    // the same work offset word.
    h.execute(&world, CreateSetup::new(&world, Some("Setup2"), None).expect("Setup2"));
    let at = Location { pos: Point3::new(0.0, 0.0, -16.0), ..Location::default() };
    let stock = SetStock::new(&world, camcraft_app::stock::StockShape::Cylinder { diameter: 12.0, height: 32.0 }, at);
    h.execute(&world, stock.expect("Setup2 bar stock"));
    h.execute(&world, SetPartInSpindle::new(&world, "Setup2", Some(holding())).expect("mode on"));
    h.execute(&world, SetSetupWorkholdingRpm::new(&world, "Setup2", Some(4000.0)).expect("collet rating"));
    h.execute(&world, SetTableStation::put(&world, "Setup2", station(LEFT, 2)).expect("the same station"));
    h.execute(&world, SetSetupWorkOffset::new(&world, "Setup2", Some(1)).expect("Setup2 at work offset 2"));
    // The same station and word, but Setup2's zero is 5 mm away: one G55
    // cannot hold both zeros.
    let zero = Location { pos: Point3::new(0.0, 0.0, -5.0), ..Location::default() };
    h.execute(&world, SetWcsOrigin::for_setup(&world, Some("Setup2"), zero).expect("Setup2 zero at Z-5"));
    face(&world, &mut h, "F2", LEFT);
    let shared = |lines: &[String]| {
        lines.iter().any(|l| l.contains("work offset 2") && l.contains("Setup1") && l.contains("Setup2"))
    };
    let lines = gate(&world);
    assert!(shared(&lines), "the gate names the word and the two setups: {lines:?}");
    let why = post(&world, "two-zeros").err().unwrap_or_default();
    assert!(shared(std::slice::from_ref(&why)), "the post refuses: {why}");
}

#[test]
fn a_mill_post_that_does_not_voice_the_mode_is_refused_by_name() {
    let (world, mut h) = bench();
    h.execute(&world, SetTableStation::put(&world, "Setup1", station(LEFT, 2)).expect("-X station"));
    face(&world, &mut h, "F1", LEFT);
    let out = std::env::temp_dir().join(format!("camcraft-4486-plain-{}.nc", std::process::id()));
    let plain = TORMACH_MILL.replace("partInSpindle = true;", "");
    let why = posting::post_script(&world, &out, &plain).err().unwrap_or_default();
    let wrote = out.exists();
    let _ = std::fs::remove_file(&out);
    assert!(!wrote, "nothing is written");
    assert!(why.contains("F1") && why.contains("partInSpindle") && why.contains("mill spindle"), "{why}");
}
