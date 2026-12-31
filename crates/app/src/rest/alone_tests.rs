//! #9212: what a member of a pattern folder counts on is never more than what the operation in no folder counts on: each column of its
//! stock is at or over the other one, and each hole is one of the other ones. Provenance: our own random programs.

use super::*;
use crate::commands::{
    AddTool, AlignPartToSetup, CreateOperation, CreatePatternFolder, CreateSetup, GenerateOperation, History, ImportModel, SetPatternInstanceEnabled,
    SetSetupStockSource, SetStock,
};
use crate::geo2d::Point2;
use crate::geometry::{Point3, cube};
use crate::operation::{Height, OpParams, OpType, SrcRef, seed_params};
use crate::rest::{DrillAhead, DrillsAhead, prior_plan};
use crate::schema::{Location, PatternKind, PatternOrder};
use crate::setup_align::AlignPreset;
use crate::setup_stock::StockSource;
use crate::stock::StockShape;
use crate::stock_sim::{Columns, Dexel};

/// A small generator (splitmix64).
struct Dice(u64);

impl Dice {
    fn roll(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        usize::try_from((z ^ (z >> 31)) % n as u64).expect("small")
    }

    fn of<T: Copy>(&mut self, from: &[T]) -> T {
        from[self.roll(from.len())]
    }
}

const TOP: f64 = 20.0;
const PITCH: [f64; 4] = [20.0, 30.0, 40.0, 60.0];

fn drill(xs: &[f64], y: f64, tip: f64) -> OpParams {
    let mut p = seed_params(OpType::Drill.ordinal());
    if let OpParams::Drill { clearance_z, top_z, retract_z, cycle, holes, .. } = &mut p {
        (*clearance_z, *top_z, *retract_z) = (Height::fixed(TOP + 15.0), Height::fixed(TOP), None);
        *cycle = crate::drilling::CycleChoice::Drill;
        let hole = |x: &f64| crate::drilling::Hole { xy: Point2::new(*x, y), radius: 2.5, entry_z: TOP, floor_z: tip, through: false, stepped: false };
        *holes = xs.iter().map(hole).collect();
    }
    p
}

fn slot(x: f64, y: f64, width: f64, bottom: f64) -> OpParams {
    let mut p = seed_params(OpType::Slot.ordinal());
    if let OpParams::Slot { a, b, width: w, stock_to_leave, clearance_z, retract_z, top_z, bottom_z, stepdown, stepover, .. } = &mut p {
        (*a, *b, *w, *stock_to_leave) = (Point2::new(x - 12.0, y), Point2::new(x + 12.0, y), width, 0.0);
        (*clearance_z, *retract_z, *top_z, *bottom_z) = (Height::fixed(TOP + 15.0), None, Height::fixed(TOP), Height::fixed(bottom));
        (*stepdown, *stepover) = (4.0, 2.4);
    }
    p
}

struct Program {
    world: World,
    history: History,
    names: Vec<String>,
}

impl Program {
    fn add(&mut self, tool: &str, p: OpParams) -> bool {
        let name = format!("A{}", self.names.len());
        let Ok(made) = CreateOperation::new(&self.world, &name, tool, SrcRef::Stock, p) else { return false };
        self.history.execute(&self.world, made);
        let Ok(path) = GenerateOperation::new(&self.world, &name) else { return false };
        self.history.execute(&self.world, path);
        self.names.push(name);
        true
    }

    /// A folder of `members`, with some copies off.
    fn folder(&mut self, dice: &mut Dice, members: &[String], pitch: f64) {
        let kind = PatternKind::Linear { dir: dice.of(&[[1.0, 0.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]), count: dice.of(&[2, 3, 4]), spacing: pitch };
        let Ok(folder) = CreatePatternFolder::new(&self.world, &kind, dice.of(&[PatternOrder::ByTool, PatternOrder::ByPart]), members) else { return };
        let key = folder.name().to_owned();
        self.history.execute(&self.world, folder);
        for n in dice.of(&[&[][..], &[], &[1], &[1], &[2], &[1, 2]]) {
            if let Ok(off) = SetPatternInstanceEnabled::new(&self.world, &key, *n, false) {
                self.history.execute(&self.world, off);
            }
        }
    }
}

/// A plate with one to four operations ahead, in one setup or two, and the reader in a folder.
fn program(seed: u64) -> (Program, String, Option<String>) {
    let dice = &mut Dice(seed);
    let mut p = Program { world: crate::world::new_world(), history: History::default(), names: Vec::new() };
    let w = &p.world;
    for (name, tool, d) in [("D4", "DR-0600", 4.4), ("D5", "DR-0600", 5.0), ("D9", "DR-0600", 9.0), ("M6", "EM-0600-4FL", 6.0)] {
        let base = crate::tools::catalog().into_iter().find(|(n, _)| *n == tool).map(|(_, t)| t).expect("catalog");
        p.history.execute(w, AddTool::new(w, name, crate::tools::Tool { diameter: d, shank_d: d, flute_len: 30.0, ..base }).expect("tool"));
    }
    p.history.execute(w, ImportModel::from_mesh("part", cube(Point3::new(-2.0, -2.0, 0.0), Point3::new(2.0, 2.0, 2.0))));
    let two = dice.roll(3) == 0;
    if two {
        p.history.execute(w, CreateSetup::new(w, None, None).expect("Setup1"));
    }
    let stock = if dice.roll(2) == 0 { StockShape::Box { dx: 100.0, dy: 40.0, dz: TOP } } else { StockShape::Box { dx: 160.0, dy: 60.0, dz: TOP } };
    p.history.execute(w, SetStock::new(w, stock, Location::default()).expect("stock"));
    let (pitch, ahead, turn) = (dice.of(&PITCH), 1 + dice.roll(4), dice.roll(5));
    for i in 0..ahead {
        if two && i == turn {
            next_setup(dice, &mut p);
        }
        let (x, y) = (dice.of(&[0.0, 0.0, pitch, -pitch, 2.0 * pitch, 11.0]), dice.of(&[0.0, 0.0, 0.0, 6.0, pitch]));
        let made = if dice.roll(3) > 0 {
            let tool = dice.of(&["D4", "D5", "D9"]);
            let xs = [x, x + pitch];
            p.add(tool, drill(&xs[..1 + dice.roll(2)], y, dice.of(&[4.0, 5.0, 9.0, -3.0])))
        } else {
            p.add("M6", slot(x, y, dice.of(&[8.0, 12.0, 20.0]), dice.of(&[6.0, 12.0])))
        };
        if made && dice.roll(2) == 0 {
            let member = p.names[p.names.len() - 1..].to_vec();
            let pitch = if dice.roll(4) == 0 { dice.of(&PITCH) } else { pitch };
            p.folder(dice, &member, pitch);
        }
    }
    if two && turn >= ahead {
        next_setup(dice, &mut p);
    }
    // The reader is not generated: only what it counts on is read.
    let reader = "Reader".to_owned();
    p.history.execute(&p.world, CreateOperation::new(&p.world, &reader, "D5", SrcRef::Stock, drill(&[0.0], 0.0, 9.0)).expect("reader"));
    let mut members = vec![reader.clone()];
    if dice.roll(4) == 0 && !p.names.is_empty() {
        members.insert(0, p.names[p.names.len() - 1].clone());
    }
    p.folder(dice, &members, pitch);
    let setup = crate::model::operation_of(&p.world, &crate::model::find_by_name(&p.world, &reader).expect("reader")).expect("operation").setup;
    (p, reader, setup)
}

fn next_setup(dice: &mut Dice, p: &mut Program) {
    let w = &p.world;
    p.history.execute(w, CreateSetup::new(w, None, Some("Setup1")).expect("Setup2"));
    if dice.roll(2) == 0 {
        p.history.execute(w, AlignPartToSetup::preset(w, "Setup2", AlignPreset::FlipX).expect("flip"));
    }
    if let Ok(carry) = SetSetupStockSource::new(w, "Setup2", StockSource::FromPrevious) {
        p.history.execute(w, carry);
    }
}

/// What a reader gets for the stock over each column, with the exact record of the grid.
fn read(dex: &Dexel) -> Vec<f64> {
    let cols = Columns::of_grid(dex);
    let r = dex.cell * std::f64::consts::FRAC_1_SQRT_2;
    (0..dex.nx * dex.ny).map(|k| crate::verify::prior_material_top(&cols, dex.center(k % dex.nx, k / dex.nx), r, 1e-6).unwrap_or(f64::INFINITY)).collect()
}

/// The first column where `open` is under `shut`.
fn lower(open: &Dexel, shut: &Dexel, exact: bool) -> Option<String> {
    if (open.nx, open.ny) != (shut.nx, shut.ny) {
        return Some(format!("{} x {} columns, and {} x {}", open.nx, open.ny, shut.nx, shut.ny));
    }
    let tops = |d: &Dexel| if exact { read(d) } else { (0..d.nx * d.ny).map(|k| d.top_at(k)).collect() };
    tops(open).iter().zip(tops(shut)).enumerate().find(|(_, (o, s))| **o < *s - 1e-6).map(|(k, (o, s))| {
        let q = open.center(k % open.nx, k / open.nx);
        format!("at ({:.2}, {:.2}): {o:.3}, and {s:.3} in no folder", q.x, q.y)
    })
}

fn hole_in(d: &DrillAhead, all: &[DrillAhead]) -> bool {
    let ways = |d: &DrillAhead| d.moves.iter().filter(|m| m.to.z < m.from.z).map(|m| m.to).collect::<Vec<_>>();
    ways(d).iter().all(|q| {
        all.iter().any(|o| {
            o.radius >= d.radius - 1e-5 && o.cone.unwrap_or(0.0) <= d.cone.unwrap_or(0.0) + 1e-9 && ways(o).iter().any(|p| (p.x - q.x).hypot(p.y - q.y) < 2e-3 && p.z <= q.z + 1e-5)
        })
    })
}

#[test]
fn a_folder_credits_no_more_than_no_folder() {
    let (mut members, mut grids, mut differ, mut holes) = (0, 0, 0, 0);
    let mut faults = Vec::new();
    for seed in 0..120 {
        let (p, name, setup) = program(seed);
        let (w, setup) = (&p.world, setup.as_deref());
        if Placing::of(w, &name).is_none() {
            continue;
        }
        members += 1;
        differ += usize::from(!same_as_alone(w, &name, setup));
        let open = prior_plan(w, &name, setup, 2.5);
        let shut = as_alone(|| prior_plan(w, &name, setup, 2.5));
        match (&open, &shut) {
            (Ok(Some(open)), Ok(Some(shut))) => {
                let turned = !shut.carried.is_empty();
                for (what, open, shut) in [("left", open.simulate(), shut.simulate()), ("sure", open.simulate_sure(), shut.simulate_sure()), ("setup", open.simulate_setup_sure(), shut.simulate_setup_sure())] {
                    match (open, shut) {
                        (Ok(open), Ok(shut)) => {
                            grids += 1;
                            faults.extend(lower(&open, &shut, turned && what == "left").map(|f| format!("{seed} {what} {f}")));
                        }
                        (Ok(_), Err(why)) => faults.push(format!("{seed} {what}: read, and in no folder {why}")),
                        (Err(_), _) => {}
                    }
                }
            }
            (Ok(Some(_)), Ok(None)) => faults.push(format!("{seed}: a program ahead, and none in no folder")),
            (Ok(_), Err(why)) => faults.push(format!("{seed}: read, and in no folder {why}")),
            _ => {}
        }
        let (open, shut) = (DrillsAhead::of(w, &name, setup), as_alone(|| DrillsAhead::of(w, &name, setup)));
        holes += open.common.len();
        faults.extend(open.common.iter().filter(|d| !hole_in(d, &shut.common)).map(|d| format!("{seed}: a hole of {} that is none in no folder", d.radius)));
        let first = open.each().next().expect("the first place");
        if first.len() != shut.common.len() || !shut.common.iter().zip(first).all(|(a, b)| a.moves == b.moves && a.radius == b.radius && a.cone == b.cone) {
            faults.push(format!("{seed}: the first place has not the holes of no folder"));
        }
    }
    println!("members {members}, two readings {differ}, grids {grids}, holes {holes}, faults {}", faults.len());
    assert!(faults.is_empty(), "{} faults: {:#?}", faults.len(), &faults[..faults.len().min(12)]);
    assert!(members > 80 && differ > 60 && grids > 100 && holes > 20, "{members} {differ} {grids} {holes}");
}
