//! #10010: random jobs against the rule of `stock`: the gate holds at least what the body of the simulation says. No
//! short answer can take its place. The straps stand just outside the blocks, from 0.01 mm to two cells.
//!
//! The reference is `stock_sim::incoming_body` of the whole program and the judge of this gate, asked here for each
//! strap. Nothing of `held_stock` is in it.
//! Provenance: our own tests.

use std::sync::atomic::{AtomicU64, Ordering};

use flecs_ecs::prelude::World;

use super::super::*;
use crate::commands::{
    ActivateSetup, AddTool, AlignPartToSetup, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, SetSetupStockSource, SetStock, SetStockSourceOnly, TagFixture,
};
use crate::geometry::{Aabb, Mesh, cube, transform_point};
use crate::operation::{Height, KindInfo, OpParams, SrcRef, seed_params};
use crate::schema::Location;
use crate::setup_stock::StockSource;
use crate::stock::StockShape;

struct Dice(u64);

impl Dice {
    fn roll(&mut self, of: u32) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        u32::try_from((self.0 >> 20) % u64::from(of)).unwrap_or(0)
    }

    fn of<T: Copy>(&mut self, all: &[T]) -> T {
        all[self.roll(u32::try_from(all.len()).expect("a few")) as usize]
    }

    fn between(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * f64::from(self.roll(1001)) / 1000.0
    }
}

/// Each part and each first block has its middle here, so that a turn keeps it.
const MIDDLE: f64 = 15.0;

fn slab(half: [f64; 3]) -> Mesh {
    cube(Point3::new(-half[0], -half[1], MIDDLE - half[2]), Point3::new(half[0], half[1], MIDDLE + half[2]))
}

/// The box round `half`, turned by `deg` about its middle.
fn turned(half: [f64; 3], deg: [f64; 3]) -> [f64; 3] {
    let rot = crate::setup_align::rotation_from_angles(deg).expect("angles");
    let mut out = [0.0_f64; 3];
    for i in 0..8 {
        let pick = |bit: usize| if i >> bit & 1 == 0 { -half[bit] } else { half[bit] };
        let p = transform_point(Point3::new(pick(0), pick(1), pick(2)), Point3::ZERO, rot);
        for (o, v) in out.iter_mut().zip([p.x, p.y, p.z]) {
            *o = o.max(v.abs());
        }
    }
    out
}

struct Made {
    w: World,
    says: String,
}

/// The job of `seed`. `None`: a command refuses it, or a cut has no path.
fn job(seed: u64) -> Option<Made> {
    let mut d = Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let (w, mut h) = (crate::world::new_world(), History::default());
    let half = [d.between(5.0, 25.0), d.between(5.0, 25.0), d.between(5.0, 14.0)];
    h.execute(&w, ImportModel::from_mesh("part", slab([2.0, 2.0, 2.0])));
    // The model of a stock is no part, and it is there only where a setup has it.
    let state = |h: &mut History, shape: StockShape, at: Location| {
        let model = matches!(shape, StockShape::FromModel { .. });
        if model && model::find_by_name(&w, "billet").is_none() {
            h.execute(&w, ImportModel::from_mesh("billet", slab(half)));
        }
        h.execute(&w, SetStock::new(&w, shape, at).ok()?);
        if model && let Ok(raw) = SetStockSourceOnly::new(&w, true) {
            h.execute(&w, raw);
        }
        Some(())
    };
    let cutter = d.of(&[4.0, 10.0, 24.0, 50.0, 80.0]);
    let mut tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").map(|(_, t)| t)?;
    (tool.diameter, tool.shank_d) = (cutter, tool.shank_d.min(cutter));
    h.execute(&w, AddTool::new(&w, "T", tool).ok()?);
    let mut says = format!("cutter {cutter}, {:.1} x {:.1} x {:.1}", half[0] * 2.0, half[1] * 2.0, half[2] * 2.0);
    // A stock round the middle, by its half sizes.
    let block = |d: &mut Dice, half: [f64; 3], says: &mut String| {
        let (size, mut at) = (half.map(|v| v * 2.0), Location { pos: Point3::new(0.0, 0.0, MIDDLE - half[2]), ..Location::default() });
        let shape = match d.roll(20) {
            0 | 1 => StockShape::FromModel { source: "billet".into() },
            2 | 3 => StockShape::Cylinder { diameter: size[0], height: size[2] },
            _ => StockShape::Box { dx: size[0], dy: size[1], dz: size[2] },
        };
        *says += match shape {
            StockShape::FromModel { .. } => " model",
            StockShape::Cylinder { .. } => " bar",
            StockShape::Box { .. } => " box",
        };
        if matches!(shape, StockShape::FromModel { .. }) {
            at = Location::default();
        } else if d.roll(12) == 0 {
            *says += " turned";
            at.rot = crate::setup_align::rotation_from_angles([0.0, 0.0, d.of(&[90.0, 30.0])]).unwrap_or(at.rot);
        }
        (shape, at)
    };
    let n = 2 + d.roll(4) as usize;
    let (mut deg, mut angles, mut stated) = ([0.0; 3], Vec::new(), (half, [0.0; 3]));
    let first = block(&mut d, half, &mut says);
    state(&mut h, first.0, first.1)?;
    let name = |i: usize| format!("Setup{i}");
    for i in 1..=n {
        let before = (i > 1).then(|| name(i - 1));
        h.execute(&w, CreateSetup::new(&w, Some(&name(i)), before.as_deref()).ok()?);
    }
    for i in 2..=n {
        let was = deg;
        match d.roll(9) {
            0 | 1 => deg[0] += 180.0,
            2 => deg[0] += 90.0,
            3 => deg[0] += d.of(&[5.0, 20.0, 30.0]),
            4 => deg[1] += d.of(&[5.0, 20.0, 30.0]),
            _ => {}
        }
        angles.push(deg);
        if deg != [0.0; 3] {
            h.execute(&w, AlignPartToSetup::angles(&w, &name(i), deg).ok()?);
        }
        says.push_str(&format!(" > {deg:?}"));
        if deg == was && i < n {
            let real = turned(half, deg);
            let own = match d.roll(8) {
                0 => None,
                1 | 2 => Some(real.map(|v| v + 0.01)),
                3 => Some([real[0] - d.between(0.1, 2.0), real[1], real[2]]),
                4 => Some([real[0], real[1] - d.between(0.1, 2.0), real[2]]),
                5 => Some([real[0], real[1], real[2] - d.between(0.1, 2.0)]),
                6 => Some(real.map(|v| v + 2.0)),
                _ => Some(real),
            };
            if let Some(own) = own {
                let (shape, at) = block(&mut d, own, &mut says);
                h.execute(&w, ActivateSetup::new(&w, Some(&name(i))).ok()?);
                state(&mut h, shape, at)?;
                stated = (own, deg);
            }
        } else if i == n && deg == was {
            h.execute(&w, SetSetupStockSource::new(&w, &name(i), StockSource::FromPrevious).ok()?);
        }
    }
    // The strap: beside the first block, or beside the one that was stated last, as they lie in the last setup.
    let near = if d.roll(2) == 0 { turned(half, deg) } else { turned(stated.0, [deg[0] - stated.1[0], deg[1] - stated.1[1], 0.0]) };
    let cell = cutter / 16.0;
    let gap = match d.roll(8) {
        0 => -d.between(0.1, 3.0),
        1 => 0.01,
        2 => 0.05,
        3 => 0.3,
        _ => cell * d.between(0.1, 2.0),
    };
    let side = d.roll(6) as usize;
    let (axis, up) = (side / 2, side % 2 == 1);
    let (mut low, mut high) = ([0.0; 3], [0.0; 3]);
    for k in 0..3 {
        let middle = d.between(-0.8, 0.8) * near[k];
        (low[k], high[k]) = if k != axis { (middle - 3.0, middle + 3.0) } else if up { (near[k] + gap, near[k] + gap + 4.0) } else { (-near[k] - gap - 4.0, -near[k] - gap) };
    }
    let strap = Aabb { min: Point3::new(low[0], low[1], low[2] + MIDDLE), max: Point3::new(high[0], high[1], high[2] + MIDDLE) };
    says.push_str(&format!(" | cell {cell:.3}, {gap:.3} mm off on side {side}"));
    h.execute(&w, ActivateSetup::new(&w, Some(&name(n))).ok()?);
    h.execute(&w, ImportModel::from_mesh("strap", cube(strap.min, strap.max)));
    h.execute(&w, TagFixture::new(&w, "strap", Some(&name(n))).ok()?);
    let kind = KindInfo::ALL.iter().position(|k| k.label == "Face")?;
    let mut off = [0.0_f64; 2];
    for i in 1..=n {
        if i < n && d.roll(4) == 0 {
            continue;
        }
        let deg = if i == 1 { [0.0; 3] } else { angles[i - 2] };
        off[usize::from(deg[0] >= 180.0)] += d.between(0.2, 0.8);
        let mut p = seed_params(kind);
        let OpParams::Face { cut_z, clearance_z, stepover, .. } = &mut p else { return None };
        (*cut_z, *clearance_z, *stepover) = (Height::fixed(MIDDLE + turned(half, deg)[2] - off[usize::from(deg[0] >= 180.0)]), Height::fixed(90.0), cutter * 0.6);
        let op = format!("Face{i}");
        h.execute(&w, ActivateSetup::new(&w, Some(&name(i))).ok()?);
        h.execute(&w, CreateOperation::new(&w, &op, "T", SrcRef::Stock, p).ok()?);
        if let Ok(path) = GenerateOperation::new(&w, &op) {
            h.execute(&w, path);
        }
        says.push_str(&format!(" cut{i}"));
    }
    Some(Made { w, says })
}

/// Jobs, held by the simulation, held by the gate, and the faults: the simulation holds and the gate does not.
fn run(seeds: std::ops::Range<u64>) -> ([usize; 3], Vec<String>) {
    let next = AtomicU64::new(seeds.start);
    let part = || {
        let (mut count, mut bad) = ([0; 3], Vec::new());
        while let Some(seed) = Some(next.fetch_add(1, Ordering::Relaxed)).filter(|s| *s < seeds.end) {
            let Some(Made { w, says }) = job(seed) else { continue };
            let last = crate::setup::names(&w).pop().expect("a setup");
            let strap = model::find_by_name(&w, "strap").expect("the strap");
            let mut reason = String::new();
            let real = match crate::stock_sim::incoming_body(&w, &last) {
                Ok(body) => match fixture_judge(&w, "strap", &strap, &body, &mut ScanWork::new(SCAN_WORK_BUDGET)).read {
                    HoldRead::Clear => "clear",
                    HoldRead::Depth(_) => "in it",
                    HoldRead::OpenStock => "not judged",
                },
                Err(why) => {
                    reason = why;
                    "no body"
                }
            };
            let lines = carried_fixture_problems(&w);
            let held = lines.iter().any(|l| l.contains("fixture 'strap'"));
            let post = crate::posting::post_setup_unwritten(&w).err().map(|e| e.to_string());
            let posts = post.is_none();
            count[0] += 1;
            count[1] += usize::from(real != "clear");
            count[2] += usize::from(held);
            // Where the rest chain refuses the stock too, the operations of the setup have to refuse it, and some do not:
            // a Face beside a block that stands turned off the axes. That is so without a clip too, and this gate does
            // not speak there (`stock::Stock::of`).
            let first = |(n, e): &(String, Entity)| model::operation_of(&w, e).filter(|op| op.setup.as_deref() == Some(last.as_str())).map(|_| n.clone());
            let refused = crate::setup::operation_order(&w).iter().find_map(first).is_some_and(|op| crate::rest::entered_body(&w, &op, Some(&last), 1.0).is_err());
            let real = if refused && real == "no body" { "no chain" } else { real };
            // Nothing is cut before that setup: another check has the surface of the uncut block (`fixture_in_work`). A block
            // that stands askew is only a box round it in the simulation, so there that check is the exact one.
            let uncut = crate::setup::operation_order(&w).iter().all(|(_, e)| model::operation_of(&w, e).is_some_and(|op| op.setup.as_deref() == Some(last.as_str())));
            let line = format!("NEARJOB {seed} | {real} | held {held} | posts {posts} | {says} | {} | {}", reason.chars().take(120).collect::<String>(), post.unwrap_or_default().chars().take(200).collect::<String>());
            println!("{line}");
            // With no body the setup can refuse its own cut too: then no path is there, and the post is held by that.
            let missed = if uncut { posts && !says.contains("turned") } else { posts || real != "no body" };
            if !["clear", "no chain"].contains(&real) && !held && missed {
                bad.push(line);
            }
        }
        (count, bad)
    };
    std::thread::scope(|s| {
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get().min(32));
        let all: Vec<_> = (0..threads).map(|_| s.spawn(part)).collect();
        all.into_iter().fold(([0; 3], Vec::new()), |(mut sum, mut bad), t| {
            let (count, more) = t.join().unwrap_or_else(|e| std::panic::resume_unwind(e));
            sum.iter_mut().zip(count).for_each(|(s, c)| *s += c);
            bad.extend(more);
            (sum, bad)
        })
    })
}

fn judge(seeds: std::ops::Range<u64>) {
    let all = usize::try_from(seeds.end - seeds.start).expect("a few");
    let (count, bad) = run(seeds);
    println!("NEARSUM jobs, held by the simulation, held by the gate: {count:?}, faults {}", bad.len());
    assert!(bad.is_empty(), "{} of {} are not held:\n{}", bad.len(), count[0], bad.iter().take(12).cloned().collect::<Vec<_>>().join("\n"));
    assert!(count[0] * 2 > all && count[1] * 5 > count[0] && (count[0] - count[1]) * 5 > count[0], "{count:?} of {all}");
}

#[test]
fn a_strap_near_a_block_is_held_where_the_simulation_says_so() {
    judge(0..150);
}

#[test]
#[ignore = "minutes of processor time: run it by hand after a change of the gate or of the walk"]
fn many_straps_near_a_block() {
    judge(1_000..7_000);
}
