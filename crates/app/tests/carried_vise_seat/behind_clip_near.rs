//! #10010: a strap just outside the block that the rest chain reads, in or at the stock that the simulation brings in.
//! There is no short answer for it: the body of the simulation is asked each time.
//! Provenance: our own fixtures.

use super::steel::*;
use super::*;
use camcraft_app::commands::DeleteEntity;
use camcraft_app::fixture_carried;
use camcraft_app::stock_sim::{SCAN_WORK_BUDGET, ScanWork};

/// The middle of the part in most rows: each block turns round it.
const MIDDLE: f64 = 10.0;

/// A setup: its angle about X, its own block with the height where that starts, and the height of its Face. With no
/// block it takes over. The last setup has a hole from that height.
type Step = (f64, Option<(StockShape, f64)>, f64);

struct Row {
    name: &'static str,
    middle: f64,
    /// The diameter of the one cutter, mm. It sizes the grid of the simulation: a sixteenth of it.
    cutter: f64,
    setups: Vec<Step>,
    strap: ([f64; 3], [f64; 3]),
    /// The words of the line for the strap. `None`: it posts.
    held: Option<&'static str>,
}

/// The strap is tagged before the first cut.
fn strapped(row: &Row) -> Job {
    let n = row.setups.len();
    let (world, mut h) = (new_world(), History::default());
    h.execute(&world, ImportModel::from_mesh("part", slab([4.0, 4.0], row.middle - 5.0, row.middle + 5.0)));
    let first = row.setups[0].1.clone().expect("the first block");
    h.execute(&world, SetStock::new(&world, first.0, at(0.0, 0.0, first.1)).expect("stock"));
    let mut tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    (tool.diameter, tool.shank_d) = (row.cutter, tool.shank_d.min(row.cutter));
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    let mut drill = catalog().into_iter().find(|(n, _)| *n == "DR-0400").map(|(_, t)| t).expect("a drill");
    (drill.diameter, drill.shank_d) = (row.cutter, drill.shank_d.min(row.cutter));
    h.execute(&world, AddTool::new(&world, "DRILL", drill).expect("a drill"));
    for i in 1..=n {
        let before = (i > 1).then(|| format!("Setup{}", i - 1));
        h.execute(&world, CreateSetup::new(&world, Some(&format!("Setup{i}")), before.as_deref()).expect("setup"));
    }
    let mut j = (world, h);
    for (i, (deg, ..)) in row.setups.iter().enumerate().filter(|(_, s)| s.0 != 0.0) {
        j.1.execute(&j.0, AlignPartToSetup::angles(&j.0, &format!("Setup{}", i + 1), [*deg, 0.0, 0.0]).expect("a turn"));
    }
    for (i, (_, block, _)) in row.setups.iter().enumerate().skip(1) {
        let Some((shape, z)) = block else { continue };
        let model = matches!(shape, StockShape::FromModel { .. });
        if model {
            j.1.execute(&j.0, ImportModel::from_mesh("billet", slab([15.0, 15.0], 0.0, 25.0)));
        }
        block_at(&mut j, &format!("Setup{}", i + 1), shape.clone(), *z);
        if model {
            // The stock keeps its own copy. A model that is still there is judged as a part.
            j.1.execute(&j.0, DeleteEntity::new(&j.0, "billet").expect("the model goes"));
        }
    }
    strap(&mut j, &format!("Setup{n}"), row.strap.0, row.strap.1);
    for (i, (_, _, z)) in row.setups.iter().enumerate().take(n - 1) {
        activate(&j.0, &mut j.1, &format!("Setup{}", i + 1));
        let mut p = face(*z);
        if let OpParams::Face { clearance_z, stepover, .. } = &mut p {
            (*clearance_z, *stepover) = (Height::fixed(80.0), row.cutter * 0.6);
        }
        op(&j.0, &mut j.1, &format!("Face{}", i + 1), SrcRef::Stock, p);
    }
    // The last one is a hole that starts over all the metal.
    let from = row.setups[n - 1].2;
    drill_in(&mut j, &format!("Setup{n}"), "Hole", ("DRILL", row.cutter * 0.5), 0.0, (from, from - 1.0));
    j
}

/// Each row is one job of a review, with a second place for the strap that is clear.
fn rows() -> Vec<Row> {
    let model = || StockShape::FromModel { source: "billet".into() };
    let mut all = Vec::new();
    // The clip into a stock from a model is refused, and Setup3 hides that way.
    for (name, second, held) in [("a stock from a model on the way", model(), Some("from-model stock")), ("a box on the way", boxed(30.0, 30.0, 25.0), None)] {
        all.push(Row {
            name,
            middle: 7.0,
            cutter: 10.0,
            setups: vec![(0.0, Some((boxed(30.0, 30.0, 30.0), 0.0)), 28.0), (0.0, Some((second, 0.0)), 24.0), (0.0, Some((boxed(30.0, 30.0, 20.0), 0.0)), 19.0), (180.0, None, 17.0)],
            strap: ([5.0, -5.0, -10.0], [25.0, 5.0, -9.0]),
            held,
        });
    }
    // Tilted by 20 degrees, clipped to a box that is 0.01 mm larger on each side, and turned over.
    let tilted = |name, cutter, wide: f64, strap, held| Row {
        name,
        middle: MIDDLE,
        cutter,
        setups: vec![
            (0.0, Some((boxed(30.0, 30.0, 20.0), 0.0)), 19.5),
            (20.0, None, 24.2),
            (20.0, Some((boxed(30.02 - wide, 35.052, 29.074), MIDDLE - 14.537)), 23.8),
            (200.0, None, 26.0),
        ],
        strap,
        held,
    };
    let not_judged = Some("could not be judged against the stock carried from");
    all.push(tilted("0.10 mm beside the box, cell 0.25", 4.0, 0.0, ([15.11, -5.0, 9.0], [25.0, 5.0, 10.0]), not_judged));
    all.push(tilted("0.05 mm under the box, cell 0.625", 10.0, 0.0, ([-5.0, -14.0, MIDDLE - 15.587], [5.0, -7.0, MIDDLE - 14.587]), not_judged));
    all.push(tilted("0.05 mm behind the box, cell 1.5", 24.0, 0.0, ([-5.0, -25.0, 9.0], [5.0, -17.576, 10.0]), not_judged));
    all.push(tilted("3 mm beside the box, cell 0.25", 4.0, 0.0, ([18.0, -5.0, 9.0], [25.0, 5.0, 10.0]), None));
    // A narrow block, and then a tilt by 30 degrees: a cell is larger than a twentieth of the block.
    let narrow = |name, cutter, block, strap, held| Row {
        name,
        middle: MIDDLE,
        cutter,
        setups: vec![(0.0, Some((boxed(20.0, 20.0, 20.0), 0.0)), 19.5), (0.0, block, 19.0), (30.0, None, MIDDLE + 15.0)],
        strap,
        held,
    };
    let beside = ([11.8, -5.0, 9.0], [20.0, 5.0, 10.0]);
    let behind = ([-5.0, 15.16, 9.0], [5.0, 25.0, 10.0]);
    all.push(narrow("1.8 mm beside the first block, cell 3.125", 50.0, Some((boxed(18.0, 20.0, 20.0), 0.0)), beside, not_judged));
    all.push(narrow("1.5 mm behind the first block, cell 5", 80.0, Some((boxed(20.0, 12.0, 20.0), 0.0)), behind, not_judged));
    all.push(narrow("1.8 mm beside it, with no block between", 50.0, None, beside, not_judged));
    all.push(narrow("8 mm beside the first block", 50.0, Some((boxed(18.0, 20.0, 20.0), 0.0)), ([18.0, -5.0, 9.0], [25.0, 5.0, 10.0]), None));
    all
}

#[test]
fn a_strap_just_outside_the_block_is_judged_by_the_body_of_the_simulation() {
    let mut wrong = Vec::new();
    for row in rows() {
        let j = strapped(&row);
        // No note asks for a look (#10163), so the line is of the stock.
        assert!(camcraft_app::setup::operation_order(&j.0).iter().all(|(_, e)| model::operation_meta_of(&j.0, e).needs_review.is_empty()), "{}", row.name);
        let last = format!("Setup{}", row.setups.len());
        let body = setup_stock::incoming(&j.0, &last).map(|b| (b.min, b.max));
        let said = posting::post_setup_unwritten(&j.0).err().map(|e| e.to_string());
        println!("NEAR {} | posts {} | {} | {body:?}", row.name, said.is_none(), said.clone().unwrap_or_default().chars().take(230).collect::<String>());
        let right = match (&said, row.held) {
            (None, None) => true,
            (Some(line), Some(words)) => line.contains("fixture 'strap'") && line.contains(words),
            _ => false,
        };
        if !right {
            wrong.push(row.name);
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

/// The two readings of one strap, by the chain and by the simulation, pay from one budget. Where it is spent the strap is
/// held by name, also a clear one.
#[test]
fn a_spent_budget_holds_a_clear_strap() {
    let row = rows().into_iter().find(|r| r.name == "a box on the way").expect("the row");
    let j = strapped(&row);
    let lines = |budget| fixture_carried::carried_fixture_problems_with(&j.0, ScanWork::new(budget));
    assert!(lines(SCAN_WORK_BUDGET).is_empty(), "{:?}", lines(SCAN_WORK_BUDGET));
    let spent = lines(1);
    println!("NEAR budget | {spent:?}");
    assert!(spent.len() == 1 && spent[0].contains("fixture 'strap'") && spent[0].contains("spent its work budget"), "{spent:?}");
}
