//! #9966: a block that is drawn in a jaw of a mod vise holds the post. The
//! finding names the block, the jaw and the depth. A block that touches a jaw,
//! or is clear of it, posts. A plate of 12 x 12 in with the pair "1 in grid
//! 3/8-16" closed on a stock of 60 x 60 x 50, as in the issue.
//! Provenance: our own fixtures over plain vise practice.
//! Gate map: covers app::seat_check, app::seat_check_mod_jaw, app::modvise,
//! app::posting.

use flecs_ecs::prelude::World;
use serde_json::{Value, json};

use camcraft_app::accessory::Accessory;
use camcraft_app::commands::{
    AccessoryPlacement, ActivateSetup, AddTool, CreateOperation, CreateSetup, GenerateOperation, History, InsertAccessory, InsertPlate,
    PlaceModVisePair, PlatePlacement, SetSetupStockSource, SetStock,
};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::Point3;
use camcraft_app::mcp::Server;
use camcraft_app::modvise::{self, JawParams};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::seat_check::{self, Finding, Level};
use camcraft_app::setup_stock::{self, StockSource};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use camcraft_app::{plate, posting, project};

#[path = "block_in_mod_vise/clamps_jaws_and_subplates.rs"]
mod clamps_jaws_and_subplates;
#[path = "block_in_mod_vise/pairs_and_steps.rs"]
mod pairs_and_steps;
#[path = "block_in_mod_vise/stocks_and_shapes.rs"]
mod stocks_and_shapes;

const PAIR: &str = "1 in grid 3/8-16";
const TALL: f64 = 50.0;
/// The top of the insert and of the body of this pair.
const INSERT: f64 = 31.75;
const BODY: f64 = 38.1;
/// The back of the insert of the fixed jaw: its face is at Y-30.
const BEHIND: f64 = -30.0 - 12.7;

/// A block of 76.2 x 50.8 x 25.4, as in the issue.
const BLOCK: [f64; 3] = [76.2, 50.8, 25.4];
/// Its middle in X: it touches the stock at X30.
const BESIDE: f64 = 30.0 + 38.1;

struct Job {
    world: World,
    h: History,
    setup: Option<&'static str>,
    quarter: bool,
    fixed: String,
    moving: String,
}

fn pair() -> (JawParams, JawParams) {
    let row = modvise::preset(PAIR).expect("preset");
    (row.fixed(), row.adjustable())
}

fn turned(deg: f64) -> [f64; 4] {
    let half = 0.5 * deg.to_radians();
    [0.0, 0.0, half.sin(), half.cos()]
}

/// The stock in the closed pair. `quarter`: the pair is turned by 90 degrees.
/// `over`: the setup takes over the stock of a setup before it.
fn job(quarter: bool, over: bool, (fixed, moving): (JawParams, JawParams)) -> Job {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: TALL }, Location::default()).expect("stock"));
    for name in ["EM-0600-4FL", "DR-1000"] {
        let tool = catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog");
        h.execute(&world, AddTool::new(&world, name, tool).expect("tool"));
    }
    let setup = over.then_some("Setup2");
    if over {
        h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"));
        h.execute(&world, CreateSetup::new(&world, Some("Setup2"), Some("Setup1")).expect("Setup2"));
        // A copy of the stock is a stock of its own.
        h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("takes it over"));
        assert_eq!(setup_stock::effective(&world, "Setup2"), Some(StockSource::FromPrevious));
        h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("Setup1"));
        run(&world, &mut h, "Top", "EM-0600-4FL", face(TALL - 0.5));
        h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("Setup2"));
    }
    let mut j = Job { world, h, setup, quarter, fixed: String::new(), moving: String::new() };
    let params = plate::preset("12 x 12 in").expect("preset").params();
    // C3 is 2.5 in from two sides of the plate. The face of the fixed jaw is at Y-30.
    let corner = (-3.5 * 25.4, -30.0 - fixed.face_offset - 2.5 * 25.4);
    let cmd = InsertPlate::new(&j.world, &params, setup, PlatePlacement::At(j.spot(corner.0, corner.1, 0.0, 0.0))).expect("plate");
    let under = cmd.name().to_owned();
    j.h.execute(&j.world, cmd);
    let cmd = PlaceModVisePair::new(&j.world, &under, &fixed, &moving, "C3", 0.0).expect("fits");
    assert!((cmd.fit().opening - 60.0).abs() < 1e-6, "{:?}", cmd.fit());
    (j.fixed, j.moving) = (cmd.names().0.to_owned(), cmd.names().1.to_owned());
    j.h.execute(&j.world, cmd);
    j
}

fn plain() -> Job {
    job(false, false, pair())
}

fn run(world: &World, h: &mut History, name: &str, tool: &str, params: OpParams) {
    h.execute(world, CreateOperation::new(world, name, tool, SrcRef::Stock, params).expect(name));
    h.execute(world, GenerateOperation::new(world, name).expect(name));
}

fn face(cut: f64) -> OpParams {
    OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        tilt: None,
        blend_turns: false,
        blend_radius: None,
        stepover: 4.0,
        clearance_z: Height::fixed(TALL + 40.0),
        cut_z: Height::fixed(cut),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}

fn hole(x: f64, y: f64, floor: f64) -> OpParams {
    OpParams::Drill {
        break_through: None,
        break_through_from: Default::default(),
        clearance_z: Height::fixed(TALL + 40.0),
        retract_z: Some(Height::fixed(TALL + 4.0)),
        top_z: Height::fixed(TALL),
        bottom_z: None,
        cycle: CycleChoice::Drill,
        peck: 0.0,
        dwell: 0.0,
        feed: 180.0,
        plunge_feed: 180.0,
        holes: vec![Hole { xy: Point2::new(x, y), radius: 5.0, entry_z: TALL, floor_z: floor, through: false, stepped: false }],
        cross: Vec::new(),
        picks: Default::default(),
        deep_peck: None,
    }
}

impl Job {
    /// `x` along the jaws and `y` across them, from the middle of the stock.
    fn spot(&self, x: f64, y: f64, z: f64, deg: f64) -> Location {
        if self.quarter {
            Location { pos: Point3::new(-y, x, z), rot: turned(deg + 90.0) }
        } else {
            Location { pos: Point3::new(x, y, z), rot: turned(deg) }
        }
    }

    fn block(&mut self, [length, width, height]: [f64; 3], at: Location) -> String {
        self.stand(&Accessory::Block { length, width, height }, at)
    }

    fn stand(&mut self, what: &Accessory, at: Location) -> String {
        let cmd = InsertAccessory::new(&self.world, what, self.setup, AccessoryPlacement::At(at)).expect("steel");
        let name = cmd.name().to_owned();
        self.h.execute(&self.world, cmd);
        name
    }

    /// The block of the issue, with its low side at `y`.
    fn beside(&mut self, y: f64) -> String {
        let at = self.spot(BESIDE, y + 25.4, 0.0, 0.0);
        self.block(BLOCK, at)
    }

    fn holds(&self) -> Vec<Finding> {
        seat_check::findings(&self.world).into_iter().filter(|f| f.level == Level::Hold).collect()
    }

    fn post(&mut self, name: &str, tool: &str, params: OpParams) -> Result<String, String> {
        run(&self.world, &mut self.h, name, tool, params);
        posting::post_setup_unwritten(&self.world).map(|p| p.program)
    }

    /// One hold, which names the block, the jaw and the depth, and no program.
    fn held(&mut self, case: &str, block: &str, jaw: &str, deep: &str) {
        let holds = self.holds();
        assert!(holds.len() == 1, "{case}: {holds:?}");
        let said = holds[0].text();
        let here = holds[0].fixture == block && holds[0].kind == "fixture_in_a_jaw" && !holds[0].seats();
        assert!(here && said.contains(block) && said.contains(jaw) && said.contains(deep), "{case}: {said}");
        let why = self.post("Face1", "EM-0600-4FL", face(TALL - 1.0)).expect_err(case);
        assert!(why.contains(block) && why.contains(deep), "{case}: {why}");
    }

    fn posts(&mut self, case: &str) {
        let found = seat_check::findings(&self.world);
        assert!(found.is_empty(), "{case}: {found:?}");
        let program = self.post("Face1", "EM-0600-4FL", face(TALL - 1.0));
        assert!(program.as_ref().is_ok_and(|p| p.contains("M30")), "{case}: {program:?}");
    }
}

/// Rows a and b of the issue.
#[test]
fn a_block_in_a_mod_vise_jaw_holds_the_post() {
    let mut j = plain();
    let (block, jaw) = (j.beside(-40.0), j.fixed.clone());
    j.held("a", &block, &jaw, "10.000 mm");
    let mut j = plain();
    let (block, jaw) = (j.beside(-10.8), j.moving.clone());
    j.held("b", &block, &jaw, "10.000 mm");
}

/// Row c, a touch of each jaw, and what the contact tolerance takes.
#[test]
fn a_block_clear_of_the_jaws_or_at_a_jaw_posts() {
    for (case, y) in [("c", -25.4), ("at the fixed jaw", -30.0), ("at the moving jaw", 30.0 - 50.8), ("0.01 mm in", -30.01)] {
        let mut j = plain();
        j.beside(y);
        j.posts(case);
    }
}

#[test]
fn half_a_millimetre_in_a_jaw_is_held() {
    let mut j = plain();
    let (block, jaw) = (j.beside(-30.5), j.fixed.clone());
    j.held("0.5 mm", &block, &jaw, "0.500 mm");
}

/// The body is higher than the insert on its face: the depth comes from both.
#[test]
fn the_body_behind_the_insert_is_read_at_its_own_height() {
    // Over the insert top, 5 mm in the body.
    let mut j = plain();
    let at = j.spot(0.0, BEHIND, INSERT + 1.0, 0.0);
    let (block, jaw) = (j.block([20.0, 10.0, 20.0], at), j.fixed.clone());
    j.held("in the body", &block, &jaw, "5.000 mm");
    // In the room over the insert, in front of the body.
    let mut j = plain();
    let at = j.spot(0.0, BEHIND + 5.0, INSERT, 0.0);
    j.block([20.0, 10.0, 5.0], at);
    j.posts("on the insert");
    let mut j = plain();
    let at = j.spot(0.0, BEHIND - 20.0, BODY, 0.0);
    j.block([20.0, 10.0, 5.0], at);
    j.posts("on the body");
}

/// A turned block is read as it stands, not by the box round it.
#[test]
fn a_turned_block_is_read_by_its_own_corners() {
    // At 30 degrees its lowest corner is this far under its middle.
    let down = 0.5 * (76.2 * 30.0_f64.to_radians().sin() + 50.8 * 30.0_f64.to_radians().cos());
    let mut j = plain();
    let at = j.spot(80.0, -30.0 + down - 2.0, 0.0, 30.0);
    let (block, jaw) = (j.block(BLOCK, at), j.fixed.clone());
    let holds = j.holds();
    assert!(holds.len() == 1 && holds[0].fixture == block && holds[0].what.contains(&jaw), "{holds:?}");
    assert!(j.post("Face1", "EM-0600-4FL", face(TALL - 1.0)).is_err());
    // A square at 45 degrees between the ends of the two jaws (X63.5): the box
    // round it meets both, and the block does not.
    let mut j = plain();
    let at = j.spot(78.0, 0.0, 0.0, 45.0);
    j.block([60.0, 60.0, 25.4], at);
    j.posts("clear by its corner");
}

/// Tilted steel is read too: no plan from above is needed.
#[test]
fn a_block_on_its_side_in_a_jaw_is_held() {
    let mut j = plain();
    let q = std::f64::consts::FRAC_PI_4;
    // Turned about X: 25.4 along Y, from Y-55.4 to Y-30, all in the jaw.
    let at = Location { pos: Point3::new(BESIDE, -30.0, 25.4), rot: [q.sin(), 0.0, 0.0, q.cos()] };
    let block = j.block(BLOCK, at);
    let holds = j.holds();
    assert!(holds.iter().any(|f| f.fixture == block && f.kind == "fixture_in_a_jaw"), "{holds:?}");
}

#[test]
fn a_block_past_the_end_of_a_jaw_posts() {
    let mut j = plain();
    let at = j.spot(63.5 + 38.1, -40.0 + 25.4, 0.0, 0.0);
    j.block(BLOCK, at);
    j.posts("past the end");
}

/// The drawn solid makes a narrow insert as wide as the body. The steel is not
/// there, and a block can stand there.
#[test]
fn a_block_beside_a_narrow_insert_posts() {
    let (mut fixed, moving) = pair();
    fixed.jaw_width = 60.0;
    for (case, y, held) in [("beside the insert", BEHIND, false), ("in the body", BEHIND - 3.0, true)] {
        let mut j = job(false, false, (fixed.clone(), moving.clone()));
        let at = j.spot(32.0 + 10.0, y + 5.0, 0.0, 0.0);
        let (block, jaw) = (j.block([20.0, 10.0, 25.4], at), j.fixed.clone());
        if held { j.held(case, &block, &jaw, "3.000 mm") } else { j.posts(case) }
    }
}

#[test]
fn a_pair_turned_by_90_degrees_is_read_the_same_way() {
    let mut j = job(true, false, pair());
    let (block, jaw) = (j.beside(-40.0), j.fixed.clone());
    j.held("a, turned", &block, &jaw, "10.000 mm");
    let mut j = job(true, false, pair());
    j.beside(-25.4);
    j.posts("c, turned");
}

#[test]
fn a_setup_that_takes_over_the_stock_reads_the_block() {
    let mut j = job(false, true, pair());
    let (block, jaw) = (j.beside(-40.0), j.fixed.clone());
    let holds = j.holds();
    assert!(holds.len() == 1 && holds[0].fixture == block && holds[0].setup == "Setup2", "{holds:?}");
    assert!(holds[0].what.contains(&jaw) && holds[0].what.contains("10.000 mm"), "{holds:?}");
    let why = j.post("Face2", "EM-0600-4FL", face(TALL - 1.0)).expect_err("held");
    assert!(why.contains("10.000 mm"), "{why}");
    let mut j = job(false, true, pair());
    j.beside(-25.4);
    assert!(j.holds().is_empty(), "{:?}", j.holds());
}

/// The drill of the issue goes into the real block. Where the block is drawn in
/// the jaw the seat holds the job; where it can stand, the strike does.
#[test]
fn the_drill_into_the_real_block_is_refused_from_both_places() {
    for (y, words) in [(-40.0, "10.000 mm"), (-30.0, "strikes a fixture")] {
        let mut j = plain();
        let block = j.beside(y);
        let why = j.post("Drill1", "DR-1000", hole(27.0, 17.0, 21.0)).expect_err("a program");
        assert!(why.contains(&block) && why.contains(words), "{y}: {why}");
    }
}

/// Row a from a saved file, through MCP: no file is written.
#[test]
fn a_saved_job_is_refused_over_mcp() {
    let dir = std::env::temp_dir().join(format!("camcraft-block-in-mod-vise-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let (file, nc) = (dir.join("a.camproj"), dir.join("a.nc"));
    let mut j = plain();
    let block = j.beside(-40.0);
    run(&j.world, &mut j.h, "Face1", "EM-0600-4FL", face(TALL - 1.0));
    project::save(&j.world, &file).expect("save");

    let mut server = Server::new();
    let mut call = |id: i64, method: &str, params: Value| {
        server.handle(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params })).expect("an answer")
    };
    call(1, "initialize", json!({ "protocolVersion": "2025-06-18" }));
    let opened = call(2, "tools/call", json!({ "name": "open_project", "arguments": { "path": file.display().to_string() } }));
    assert_ne!(opened["result"]["isError"], json!(true), "{opened}");
    let args = json!({ "post": "Fanuc", "output": nc.display().to_string() });
    let posted = call(3, "tools/call", json!({ "name": "post", "arguments": args }));
    let why = posted["result"]["content"][0]["text"].as_str().unwrap_or_default().to_owned();
    let wrote = nc.exists();
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(posted["result"]["isError"], json!(true), "{posted}");
    assert!(why.contains(&block) && why.contains("10.000 mm"), "{why}");
    assert!(!wrote, "a file was written");
}
