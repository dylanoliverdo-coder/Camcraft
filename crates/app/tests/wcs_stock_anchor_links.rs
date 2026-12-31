//! #8281, the pre-read of `b55a3d6068`: the end of a link changes which
//! stock a setup reads just as the link does, and an origin that goes back to its
//! own block finds it where the part took it.
//! The last test holds the class: every command that writes what the choice
//! of the stock is read from (`wcs_stock_anchor_sources` lists them).
//! Provenance: our own fixtures over our own WCS, setup and stock commands.
//!
//! Gate map (#8281): covers app::commands::setup_relative (link, unlink),
//! app::commands::wcs_follow_stock (goes_to), app::setup_rehold
//! (linked), app::commands::move_model (carry_origins),
//! app::commands::model_group_transform, app::commands::update_model,
//! app::commands::setup_order (no change of the stock read).
//! Lane shape (M4.4): all tests here run in seconds.

use std::path::PathBuf;

use camcraft_app::commands::{
    ActivateSetup, AlignPartToSetup, Command, CreateModelGroup, CreateSetup, DeleteSetup, History, ImportModel, MoveModel, MoveModelGroup,
    SetSetupRelative, SetSetupStockSource, SetStock, SetWcsOrigin, UpdateModel,
};
use camcraft_app::commands::operation::ReorderSetup;
use camcraft_app::geometry::{IDENTITY_Q, Point3, cube};
use camcraft_app::mcp::{LiveGate, LiveOptions, answer_live_with};
use camcraft_app::schema::Location;
use camcraft_app::setup_stock::{self, StockSource};
use camcraft_app::stock::StockShape;
use camcraft_app::wcs_origin_watch::OriginWatch;
use camcraft_app::world::new_world;
use camcraft_app::{model, setup, wcs_stock_anchor};
use flecs_ecs::prelude::World;
use serde_json::{Value, json};

/// A document with its history, driven by commands and by MCP calls.
struct Job(World, History);

impl Job {
    /// A 100 x 60 x 10 part under a block 20 mm high; A and its copy B, both
    /// anchored on min/min/max of their own block.
    fn new() -> Self {
        let mut j = Self(new_world(), History::default());
        j.run(ImportModel::from_mesh("part", cube(Point3::ZERO, Point3::new(100.0, 60.0, 10.0))));
        j.block(None, 20.0);
        j.run(CreateSetup::new(&j.0, Some("A"), None).expect("A"));
        j.run(SetWcsOrigin::on_stock_point(&j.0, Some("A"), [0, 0, 2], IDENTITY_Q).expect("corner"));
        j.run(CreateSetup::new(&j.0, Some("B"), Some("A")).expect("B"));
        j
    }

    fn run(&mut self, c: impl Command + 'static) {
        self.1.execute(&self.0, c);
    }

    /// The block of `setup`, `dz` high from Z0.
    fn block(&mut self, name: Option<&str>, dz: f64) {
        if let Some(n) = name.filter(|n| setup::active(&self.0).as_deref() != Some(n)) {
            self.run(ActivateSetup::new(&self.0, Some(n)).expect("activate"));
        }
        let at = Location { pos: Point3::new(50.0, 30.0, 0.0), ..Location::default() };
        self.run(SetStock::new(&self.0, StockShape::Box { dx: 100.0, dy: 60.0, dz }, at).expect("a block"));
    }

    fn link(&mut self, name: &str, parent: &str) {
        self.run(SetSetupRelative::link(&self.0, name, parent, [0.0; 3]).expect("link"));
    }

    fn unlink(&mut self, name: &str) {
        self.run(SetSetupRelative::unlink(&self.0, name).expect("unlink"));
    }

    fn source(&mut self, name: &str, s: StockSource) {
        self.run(SetSetupStockSource::new(&self.0, name, s).expect("source"));
    }

    fn turn(&mut self, name: &str, deg: [f64; 3]) {
        self.run(AlignPartToSetup::angles(&self.0, name, deg).expect("a turn"));
    }

    fn move_part(&mut self, z: f64) {
        self.run(MoveModel::new(&self.0, "part", Location { pos: Point3::new(7.0, 3.0, z), ..Location::default() }).expect("move"));
    }

    fn origin(&self, name: &str) -> [f64; 3] {
        let p = model::transform_of(&self.0, &setup::wcs_entity(&self.0, Some(name)).expect("WCS")).expect("placed").pos;
        [p.x, p.y, p.z]
    }

    fn corner(&self, name: &str) -> [f64; 3] {
        wcs_stock_anchor::point(&model::stock_world_aabb_for(&self.0, Some(name)).expect("a box"), [0, 0, 2])
    }

    /// The corner of the block that `name` reads: its own, or the one its
    /// carried stock is cut from.
    fn read_corner(&self, name: &str) -> [f64; 3] {
        if setup_stock::effective(&self.0, name) != Some(StockSource::FromPrevious) {
            return self.corner(name);
        }
        let (_, block, _) = setup_stock::carried_origin_stock(&self.0, Some(name)).expect("a carried block");
        wcs_stock_anchor::point(&block, [0, 0, 2])
    }

    fn mcp(&mut self, name: &str, args: Value) -> Value {
        let line = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": args.clone() } }).to_string();
        let options = LiveOptions { gate: LiveGate::allow_once(name, args), ..Default::default() };
        let answer = answer_live_with(&self.0, &mut self.1, None, &line, &options).reply.expect("a reply");
        let reply: Value = serde_json::from_str(&answer).expect("JSON");
        assert_eq!(reply["result"]["isError"], json!(false), "{name}: {reply}");
        reply["result"]["structuredContent"].clone()
    }

    /// The lowest Z that the program writes after `G55`, when A faces to
    /// `a` and B to `b` (setup Z).
    fn lowest_z_of_b(&mut self, a: f64, b: f64) -> f64 {
        self.mcp("add_tool", json!({ "catalog": "EM-0800-4FL" }));
        self.mcp("set_work_offset", json!({ "setup": "B", "word": "G55" }));
        for (name, cut_z) in [("A", a), ("B", b)] {
            if setup::active(&self.0).as_deref() != Some(name) {
                self.mcp("activate_setup", json!({ "name": name }));
            }
            self.mcp("add_operation", json!({ "kind": "Face", "tool": "EM-0800-4FL", "params": { "cut_z": cut_z } }));
        }
        self.mcp("generate", json!({}));
        let post = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/posts/fanuc.cps").display().to_string();
        let program = self.mcp("preview_post", json!({ "path": post }))["program"].as_str().unwrap_or_default().to_owned();
        let (_, of_b) = program.split_once("G55").unwrap_or_else(|| panic!("no G55:\n{program}"));
        of_b.lines()
            .filter(|l| !l.contains("G28") && !l.contains("G53"))
            .flat_map(str::split_whitespace)
            .filter_map(|w| w.strip_prefix('Z')?.parse::<f64>().ok())
            .fold(f64::INFINITY, f64::min)
    }
}

fn near(a: [f64; 3], b: [f64; 3]) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-6)
}

/// B, linked to A in A's hold, went with A's block to Z30. Without the link
/// B reads its own 20 mm block again, and its origin is back on it: left at
/// Z30, a face at Z18.5 posts Z-11.5, 10 mm too deep. A link to a setup that
/// does not stand before B ends the carry the same way.
#[test]
fn the_end_of_a_link_puts_the_origin_back_and_the_post_keeps_its_depth() {
    for relink in [false, true] {
        let mut j = Job::new();
        j.run(CreateSetup::new(&j.0, Some("C"), Some("A")).expect("C"));
        j.block(Some("B"), 20.0); // stated for B: no copy of A's that must grow with it
        j.link("B", "A");
        j.block(Some("A"), 30.0);
        assert!(near(j.origin("B"), [0.0, 0.0, 30.0]), "with A's block: {:?}", j.origin("B"));
        let watch = OriginWatch::take(&j.0);
        if relink { j.link("B", "C") } else { j.unlink("B") }
        assert_eq!(watch.moved_words(&j.0).len(), 1, "{relink}: named: {:?}", watch.notes(&j.0));
        assert_eq!(setup_stock::effective(&j.0, "B"), Some(StockSource::Own));
        assert!(near(j.origin("B"), [0.0, 0.0, 20.0]), "{relink}: {:?}", j.origin("B"));
        assert!(j.1.undo(&j.0) && near(j.origin("B"), [0.0, 0.0, 30.0]), "{relink}: one undo step");
        assert_eq!(setup_stock::effective(&j.0, "B"), Some(StockSource::FromPrevious), "{relink}: and the link");
        assert!(j.1.redo(&j.0) && near(j.origin("B"), [0.0, 0.0, 20.0]), "{relink}: redo");
        let z = j.lowest_z_of_b(29.5, 18.5);
        assert!((z + 1.5).abs() < 1e-6, "{relink}: B cuts at Z18.5 under Z20, posted Z{z}");
    }
}

/// With its own stock picked, or turned into another hold, the end of the
/// link changes no stock and moves no origin.
#[test]
fn the_end_of_a_link_that_changes_no_stock_moves_nothing() {
    for picked in [None, Some(StockSource::Own), Some(StockSource::FromPrevious)] {
        let mut j = Job::new();
        let deg = if picked.is_none() { [90.0, 0.0, 0.0] } else { [0.0; 3] };
        j.run(SetSetupRelative::link(&j.0, "B", "A", deg).expect("link"));
        if picked == Some(StockSource::FromPrevious) {
            j.source("B", StockSource::Own);
        }
        if let Some(s) = picked {
            j.source("B", s);
        }
        j.block(Some("A"), 30.0);
        let (before, source) = (j.origin("B"), setup_stock::effective(&j.0, "B"));
        j.unlink("B");
        assert_eq!(setup_stock::effective(&j.0, "B"), source, "{picked:?}");
        assert!(near(j.origin("B"), before) && near(before, j.read_corner("B")), "{picked:?}: {:?} {before:?}", j.origin("B"));
    }
}

/// While B takes the carried stock, a part move takes both blocks along.
/// Back on its own stock B's origin is on its own block as it stands then,
/// also in a saved and reopened file: the face 1.5 mm under it posts Z-1.5.
#[test]
fn a_part_move_takes_the_place_to_go_back_to_along() {
    for (grown, file) in [(false, false), (true, false), (true, true)] {
        let mut j = Job::new();
        j.source("B", StockSource::FromPrevious);
        if grown {
            j.block(Some("B"), 20.0);
            j.block(Some("A"), 30.0);
        }
        j.move_part(-5.0);
        assert!(near(j.origin("B"), j.read_corner("B")), "{grown}: carried: {:?}", j.origin("B"));
        if file {
            let dir = tempfile::tempdir().expect("a folder");
            let path = dir.path().join("moved.camcraft");
            camcraft_app::project::save(&j.0, &path).expect("save");
            j = Job(new_world(), History::default());
            camcraft_app::project::load(&j.0, &path).expect("load");
        }
        j.source("B", StockSource::Own);
        assert!(near(j.origin("B"), [7.0, 3.0, 15.0]) && near(j.corner("B"), [7.0, 3.0, 15.0]), "{grown} {file}: {:?}", j.origin("B"));
        let z = j.lowest_z_of_b(if grown { 24.5 } else { 14.5 }, 13.5);
        assert!((z + 1.5).abs() < 1e-6, "{grown} {file}: posted Z{z}");
    }
}

/// The return finds the own block after a turn of the linked parent too, over
/// one undo, and in a turn that leaves the hold of the setup before it.
#[test]
fn a_turn_and_the_return_end_on_the_own_block() {
    for parent in [true, false] {
        let mut j = Job::new();
        if parent {
            j.link("B", "A");
        }
        j.block(Some("A"), 30.0);
        j.turn(if parent { "A" } else { "B" }, [90.0, 0.0, 0.0]);
        assert_eq!(setup_stock::effective(&j.0, "B"), Some(StockSource::FromPrevious));
        assert!(near(j.origin("B"), j.read_corner("B")), "{parent}: {:?}", j.origin("B"));
        let carried = j.origin("B");
        if parent {
            j.unlink("B");
        } else {
            j.turn("A", [90.0, 0.0, 0.0]);
        }
        assert_eq!(setup_stock::effective(&j.0, "B"), Some(StockSource::Own));
        assert!(near(j.origin("B"), j.corner("B")) && !near(j.corner("B"), carried), "{parent}: {:?} {:?}", j.origin("B"), j.corner("B"));
        assert!(j.1.undo(&j.0) && near(j.origin("B"), carried), "{parent}: undo: {:?}", j.origin("B"));
    }
}

/// A block that B does not read, and that the user states another size for
/// before the part moves: the return goes onto that block.
#[test]
fn a_block_stated_before_the_part_moves_gets_the_origin() {
    let mut j = Job::new();
    j.source("B", StockSource::FromPrevious);
    j.block(Some("A"), 40.0);
    j.block(Some("B"), 30.0);
    j.move_part(-5.0);
    j.source("B", StockSource::Own);
    assert!(near(j.origin("B"), j.corner("B")), "{:?} {:?}", j.origin("B"), j.corner("B"));
}

/// Two parts, each with a stock made from it, in one group: one step moves
/// A's block under B's origin, and B's own block. B's return finds its block
/// there. A re-import makes B's block 27 high: its corner is 17 mm above A's,
/// further than the Z20 where the user placed the origin, so it goes there.
#[test]
fn a_group_move_and_a_new_import_end_on_the_own_block() {
    let mut j = Job::new();
    let two = cube(Point3::ZERO, Point3::new(100.0, 60.0, 25.0));
    j.run(ImportModel::from_mesh("two", two));
    for (name, source) in [("A", "part"), ("B", "two")] {
        j.run(ActivateSetup::new(&j.0, Some(name)).expect("activate"));
        j.run(SetStock::new(&j.0, StockShape::FromModel { source: source.into() }, Location::default()).expect("from the part"));
    }
    assert!(near(j.origin("B"), [0.0, 0.0, 25.0]), "{:?}", j.origin("B"));
    j.source("B", StockSource::FromPrevious);
    assert!(near(j.origin("B"), [0.0, 0.0, 10.0]), "{:?}", j.origin("B"));
    let group = CreateModelGroup::new(&j.0, Some("both"), &["part".into(), "two".into()]).expect("a group");
    let key = group.name().to_owned();
    j.run(group);
    j.run(MoveModelGroup::new(&j.0, &key, None, 2, -5.0).expect("move"));
    assert!(near(j.origin("B"), [0.0, 0.0, 5.0]), "with A's block: {:?}", j.origin("B"));
    let sizes = [(None, 20.0, 20.0), (Some(27.0), 22.0, 20.0)];
    for (import, top, to) in sizes {
        if let Some(dz) = import {
            let mesh = ImportModel::from_mesh("two", cube(Point3::ZERO, Point3::new(100.0, 60.0, dz))).mesh().clone();
            j.run(UpdateModel::new(&j.0, "two", mesh).expect("a new import"));
            assert!(near(j.origin("B"), [0.0, 0.0, 5.0]), "B does not read it: {:?}", j.origin("B"));
        }
        j.source("B", StockSource::Own);
        assert!(near(j.origin("B"), [0.0, 0.0, to]) && near(j.corner("B"), [0.0, 0.0, top]), "{import:?}: {:?}", j.origin("B"));
        assert!(j.1.undo(&j.0));
    }
    assert!(j.1.undo(&j.0) && j.1.undo(&j.0) && near(j.origin("B"), [0.0, 0.0, 10.0]), "undo: {:?}", j.origin("B"));
}

/// Every command that writes the setup order, a new setup, or the active
/// setup: no setup that stood before reads another stock, no origin moves.
#[test]
fn the_order_a_new_setup_and_the_active_one_change_no_stock_that_is_read() {
    let mut j = Job::new();
    j.run(CreateSetup::new(&j.0, Some("C"), Some("A")).expect("C"));
    j.run(CreateSetup::new(&j.0, Some("D"), None).expect("D"));
    j.block(Some("D"), 26.0);
    j.link("C", "B");
    j.block(Some("B"), 30.0);
    let state = |w: &World, n: &str| {
        let p = model::transform_of(w, &setup::wcs_entity(w, Some(n))?)?.pos;
        Some((setup_stock::effective(w, n) == Some(StockSource::FromPrevious), [p.x, p.y, p.z]))
    };
    let mut moved = 0;
    for name in ["A", "B", "C", "D"] {
        for place in 0..4 {
            let before = ["A", "B", "C", "D"].map(|n| state(&j.0, n));
            let Ok(c) = ReorderSetup::new(&j.0, name, place) else { continue };
            j.run(c);
            moved += 1;
            assert_eq!(["A", "B", "C", "D"].map(|n| state(&j.0, n)), before, "{name} to {place}");
            assert!(j.1.undo(&j.0));
        }
    }
    assert!(moved > 0, "at least one move is allowed");
    let before = ["A", "B", "C", "D"].map(|n| state(&j.0, n));
    j.run(CreateSetup::new(&j.0, Some("E"), Some("C")).expect("E"));
    j.run(ActivateSetup::new(&j.0, Some("A")).expect("A"));
    assert_eq!(["A", "B", "C", "D"].map(|n| state(&j.0, n)), before);
}

/// B follows the block it reads through a chain of every command that can
/// change it, and back through every undo.
#[test]
fn each_command_that_changes_the_stock_read_leaves_the_origin_on_it() {
    let mut j = Job::new();
    j.run(CreateSetup::new(&j.0, Some("Z"), Some("B")).expect("a setup after B"));
    j.block(Some("A"), 34.0);
    j.block(Some("B"), 28.0);
    type Step = (&'static str, fn(&mut Job));
    let steps: [Step; 13] = [
        ("link", |j| j.link("B", "A")),
        ("part move", |j| j.move_part(-5.0)),
        ("unlink", |j| j.unlink("B")),
        ("link again", |j| j.link("B", "A")),
        ("relink", |j| j.link("B", "Z")),
        ("pick the carried stock", |j| j.source("B", StockSource::FromPrevious)),
        // It holds the corner of B's block, so the origin can go back there.
        ("change A's block", |j| {
            j.run(ActivateSetup::new(&j.0, Some("A")).expect("A"));
            let at = Location { pos: Point3::new(50.0, 33.0, 0.0), ..Location::default() };
            j.run(SetStock::new(&j.0, StockShape::Box { dx: 100.0, dy: 66.0, dz: 41.0 }, at).expect("a block"));
        }),
        ("pick its own", |j| j.source("B", StockSource::Own)),
        ("carried again", |j| j.source("B", StockSource::FromPrevious)),
        ("turn B", |j| j.turn("B", [90.0, 0.0, 0.0])),
        ("turn A", |j| j.turn("A", [90.0, 0.0, 0.0])),
        ("its own", |j| j.source("B", StockSource::Own)),
        ("delete A", |j| {
            j.unlink("B");
            j.source("B", StockSource::FromPrevious);
            j.run(DeleteSetup::new(&j.0, "A").expect("delete A"));
        }),
    ];
    let mut stood = Vec::new();
    for (what, step) in steps {
        stood.push((what, j.1.done_len(), j.origin("B")));
        step(&mut j);
        assert!(near(j.origin("B"), j.read_corner("B")), "{what}: {:?} {:?}", j.origin("B"), j.read_corner("B"));
    }
    for (what, depth, at) in stood.into_iter().rev() {
        while j.1.done_len() > depth {
            assert!(j.1.undo(&j.0));
        }
        assert!(near(j.origin("B"), at), "undo {what}: {:?} {at:?}", j.origin("B"));
    }
}
