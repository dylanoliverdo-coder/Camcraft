//! #4081: a Laser Profile through the post - the shipped laser cutter
//! template and its post in the registry, the refusal by name of a post
//! that does not serve a laser cutter, the kerf side of each contour, the
//! section PARAMs that carry the power and the pierce time, the program
//! through the app gate as a golden, and the stock sim's named
//! not-judged line.
//!
//! Regenerate after an intentional change, then read the diff:
//! `WRITE_GOLDEN=1 cargo test -p camcraft-app --test machine laser_post::`
//!
//! Provenance: our own tests over our own fixtures; the words they pin
//! are the ones `assets/posts/grbl-laser.cps` cites from the public Grbl
//! wiki, and the sheet rules are cited in `crates/motion/src/laser/mod.rs`.
//!
//! Gate map (#4081): covers app::posting (LASER_POSTS, post_serves,
//! default_post_for, the LaserPower / LaserPierce PARAMs), the
//! grbl-laser.cps script, assets/machines/grbl-laser.mch.

use flecs_ecs::prelude::World;

use camcraft_app::cl::MoveKind;
use camcraft_app::commands::{AddTool, GenerateOperation, History, ImportModel, LoadMachine, SelectPost, SetStock};
use camcraft_app::machine::{self, Kind};
use camcraft_app::operation::{LaserOp, OpParams};
use camcraft_app::post::cnc::Record;
use camcraft_app::posting::{self, LASER_POSTS};
use camcraft_app::schema::{Location, PostRef};
use camcraft_app::stock::StockShape;
use camcraft_tools::laser::laser_tool;

use super::laser_profile::{cut, holed_plate, laser_op, path, HEAD};

const POST: &str = "Grbl 1.1 Laser";
const MACHINE: &str = "Grbl laser cutter (template)";

fn golden(name: &str, text: &str) {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/nc/grbl-laser").join(name);
    if std::env::var_os("WRITE_GOLDEN").is_some() {
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("create the golden dir");
        std::fs::write(&path, text).expect("write the golden");
        return;
    }
    let want = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("cannot read golden {}: {e}; create it with WRITE_GOLDEN=1", path.display()));
    assert_eq!(want.replace("\r\n", "\n"), text, "golden {} is stale; regenerate with WRITE_GOLDEN=1", path.display());
}

/// A laser document on the shipped template: the head, the holed plate,
/// the Laser Profile generated.
fn shipped_doc(op: LaserOp) -> (World, History) {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, LoadMachine::builtin(&world, MACHINE).expect("the shipped laser cutter mounts"));
    h.execute(&world, AddTool::new(&world, HEAD, laser_tool(0.2)).expect("laser head"));
    h.execute(&world, ImportModel::from_mesh("plate", holed_plate()));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 3.0 }, Location::default()).expect("stock"));
    cut(&world, &mut h, OpParams::LaserProfile(op));
    (world, h)
}

#[test]
fn the_registry_offers_the_laser_post_for_a_laser_cutter_only() {
    assert_eq!(LASER_POSTS, &[POST]);
    assert!(posting::shipped_posts().expect("the shipped posts read").iter().any(|(n, _)| *n == POST));
    assert!(posting::post_serves(POST, Kind::Laser));
    for k in [Kind::Mill, Kind::Lathe, Kind::MillTurn, Kind::Plasma, Kind::WireEdm, Kind::SinkerEdm, Kind::Waterjet] {
        assert!(!posting::post_serves(POST, k), "{k:?}");
    }
    // No other shipped post serves a laser cutter: its S word is an rpm.
    for (name, _) in posting::BUILTINS.iter().filter(|(n, _)| *n != POST) {
        assert!(!posting::post_serves(name, Kind::Laser), "{name} claims a laser");
    }
    assert_eq!(posting::default_post_for(Kind::Laser), PostRef::Named(POST.into()));
    // The shipped template is a valid laser cutter that names the post.
    let text = posting::builtin_machine_text(MACHINE).expect("the template reads");
    assert!(machine::validate::validate_text(text).is_empty(), "{:?}", machine::validate::validate_text(text));
    let m = machine::parse_mch(text).expect("the template parses");
    assert_eq!(machine::kind(Some(&m)), Kind::Laser);
    assert!(text.contains("\"post\": \"Grbl 1.1 Laser\""), "{text}");
}

#[test]
fn a_mill_offered_over_the_laser_post_says_the_post_serves_a_laser() {
    // #5380 review: the offer named "mill" as what the laser post serves.
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, LoadMachine::builtin(&world, "VMC 3-axis").expect("a mill mounts"));
    h.execute(&world, SelectPost::new(&world, PostRef::Named(POST.into())).expect("select the laser post"));
    let offer = posting::post_offer(&world).expect("a laser post on a mill is offered the mill default");
    assert_eq!(offer.why, posting::OfferWhy::Kind("laser"));
    assert_eq!(offer.post, posting::default_post_for(Kind::Mill));
}

#[test]
fn the_kerf_stands_on_the_waste_side_of_each_contour() {
    // The plate is 40x40 with a 10x10 hole, the kerf 0.2 mm: the hole is
    // cut 0.1 mm inside its edge (in the slug), the outline 0.1 mm outside.
    let (world, _h) = shipped_doc(laser_op());
    let p = path(&world);
    let mut cuts: Vec<Vec<(f64, f64)>> = Vec::new();
    let mut open = false;
    for m in &p.moves {
        if m.kind == MoveKind::Rapid {
            open = false;
            continue;
        }
        if !open {
            cuts.push(vec![(m.from.x, m.from.y)]);
            open = true;
        }
        if let Some(c) = cuts.last_mut() {
            c.push((m.to.x, m.to.y));
        }
    }
    assert_eq!(cuts.len(), 2, "the hole, then the outline");
    let reach = |q: &(f64, f64)| q.0.abs().max(q.1.abs());
    let (hole, outline) = (&cuts[0], &cuts[1]);
    let hole_max = hole.iter().map(reach).fold(0.0_f64, f64::max);
    assert!((hole_max - 4.9).abs() < 1e-6, "the hole's cut path stands kerf / 2 inside the hole: {hole_max}");
    let outline_min = outline.iter().map(reach).fold(f64::INFINITY, f64::min);
    assert!((outline_min - 20.1).abs() < 1e-6, "the outline's cut path stands kerf / 2 outside the part: {outline_min}");
}

#[test]
fn the_section_states_the_power_and_the_pierce_time() {
    let (world, _h) = shipped_doc(laser_op());
    let records = posting::stream_records(&world).expect("the stream");
    let param = |want: &str| {
        records.iter().find_map(|r| match r {
            Record::Param { name, value } if name == want => value.as_f64(),
            _ => None,
        })
    };
    assert_eq!((param("LaserPower"), param("LaserPierce")), (Some(80.0), Some(0.4)));
    let section = records.iter().position(|r| matches!(r, Record::Section { begin: true })).expect("a section");
    let power = records.iter().position(|r| matches!(r, Record::Param { name, .. } if name == "LaserPower")).expect("the power");
    assert!(power < section, "the power is said before the section opens");
}

#[test]
fn a_post_that_does_not_serve_a_laser_cutter_is_refused_by_name() {
    let (world, mut h) = shipped_doc(laser_op());
    // #6542: the mount selected the laser post; the user picks Fanuc, a
    // milling post, by hand: its S word is an rpm and its M3 a spindle -
    // refused before a line is written.
    h.execute(&world, SelectPost::new(&world, PostRef::Builtin).expect("the user picks Fanuc"));
    let file = std::env::temp_dir().join(format!("camcraft_laser_unserved_{}.nc", std::process::id()));
    let why = posting::post_setup(&world, &file).expect_err("a milling post on a laser cutter");
    assert!(why.contains("Laser1") && why.contains("post Fanuc does not serve") && why.contains("laser cutting"), "{why}");
    assert!(!file.exists(), "nothing written");
}

#[test]
fn a_laser_document_posts_through_the_app_gate_to_its_golden() {
    let (world, _h) = shipped_doc(laser_op());
    // #6542: the mount selects the laser post (the template's file names it).
    assert_eq!(posting::post_of(&world), PostRef::Named(POST.into()));
    assert_eq!(camcraft_app::post_source::document(&world), camcraft_app::post_source::PostSource::Machine);
    assert!(posting::post_offer(&world).is_none(), "the machine's post is the document's: no offer");
    // The gate: no problem, and the stock sim says by name that it did
    // not judge the laser cut (the generator's kerf and cover laws did).
    let report = posting::verification_report(&world);
    assert!(report.problems.is_empty(), "{:?}", report.problems);
    let line = report.not_judged.expect("the not-judged line");
    assert!(line.contains("Laser1: laser stock removal is not judged"), "{line}");
    let Err(sim) = camcraft_app::stock_sim::simulate_document(&world) else {
        panic!("the sim refuses laser removal");
    };
    assert!(sim.contains("Laser1: laser stock removal is not judged"), "{sim}");

    let file = std::env::temp_dir().join(format!("camcraft_laser_post_{}.nc", std::process::id()));
    let posted = posting::post_setup(&world, &file).expect("the gate passes a laser program");
    let _ = std::fs::remove_file(&file);
    let nc = posted.program;
    // The laws of a laser program: no Z, no tool change, no coolant; two
    // cuts, each pierced at constant power, cut at dynamic power and put
    // out before the next rapid.
    let words: Vec<&str> = nc.lines().filter(|l| !l.starts_with('(')).collect();
    for l in &words {
        for w in l.split_whitespace() {
            assert!(!w.starts_with('Z') && !w.starts_with('T'), "no Z or T word: {l}");
            assert!(!["M6", "M7", "M8", "M9"].contains(&w), "not a laser word: {l}");
        }
    }
    for w in ["M3 S800", "G4 P0.4", "M4 S800"] {
        assert_eq!(words.iter().filter(|l| **l == w).count(), 2, "{w} once per cut:\n{nc}");
    }
    let mut lit = false;
    for l in &words {
        // A trailing space keeps M30 and G21 out of the beam and arc words.
        if l.starts_with("M3 ") || l.starts_with("M4 ") {
            lit = true;
        } else if *l == "M5" {
            lit = false;
        } else if l.starts_with("G0 ") {
            assert!(!lit, "a rapid with the beam on: {l}\n{nc}");
        } else if l.starts_with("G1 X") || l.starts_with("G2 ") || l.starts_with("G3 ") {
            assert!(lit, "a cutting move with the beam off: {l}\n{nc}");
        }
    }
    assert!(nc.contains("(GRBL LASER MODE - SET $32=1 BEFORE THE RUN)") && nc.ends_with("M5\nM30\n"), "{nc}");
    golden("laser_holed_plate.nc", &nc);
}

#[test]
fn control_compensation_is_refused_by_the_laser_post_by_name() {
    // Grbl has no G41 / G42: a Laser Profile that asks the control to
    // offset the kerf is refused at the post, never written as moves on
    // the part edge.
    let (world, mut h) = shipped_doc(LaserOp { control_comp: true, lead: camcraft_app::operation::JetLead::Straight, ..laser_op() });
    h.execute(&world, SelectPost::new(&world, PostRef::Named(POST.into())).expect("select"));
    h.execute(&world, GenerateOperation::new(&world, "Laser1").expect("generates"));
    let file = std::env::temp_dir().join(format!("camcraft_laser_comp_{}.nc", std::process::id()));
    let why = posting::post_setup(&world, &file).expect_err("G41/G42 on a Grbl laser");
    let _ = std::fs::remove_file(&file);
    assert!(why.contains("Grbl has no cutter compensation"), "{why}");
}
