//! #10010: a clip ends on the grid of the simulation, and the smallest cutter of the program sizes that grid. A strip
//! beside the clip is there on a fine grid and gone on a coarse one.
//! Provenance: our own fixtures.

use super::steel::*;
use super::*;
use camcraft_app::tools::{Tool, ToolKind};

/// A drill of 14, and a counterbore of 20 with a pilot of 4. The Face has a mill of 10.
fn add_tools(j: &mut Job) {
    let of = |name: &str| catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("tool");
    let sized = |t: Tool, d: f64| Tool { diameter: d, shank_d: t.shank_d.min(d), ..t };
    let bore = Tool { kind: ToolKind::Counterbore, tip_diameter: 4.0, tip_angle: 0.0, corner_r: 0.0, width: 6.0, ..sized(of(TOOL), 20.0) };
    for (name, tool) in [("DRILL", sized(of("DR-0400"), 14.0)), ("BORE", bore)] {
        j.1.execute(&j.0, AddTool::new(&j.0, name, tool).expect(name));
    }
}

/// Setup1 faces 29 mm to 27, Setup2 states a block 25 high that leaves a strip on both sides, and Setup3 turns the part
/// over: the metal is down to Z -7 at a strip, and to Z -5 without one.
fn strip(wide: f64, clip: Option<StockShape>) -> Job {
    let mut j = chain(3, slab([10.0, 10.0], 0.0, 20.0), boxed(60.0, 50.0 + wide, 29.0));
    add_tools(&mut j);
    turned(&mut j, "Setup3");
    face_in(&mut j, "Setup1", "Top", 27.0);
    if let Some(shape) = clip {
        block_at(&mut j, "Setup2", shape, 0.0);
    }
    takes(&mut j, "Setup3");
    j
}

/// The widths of both strips together, in tenths of a millimetre.
const WIDE: std::ops::RangeInclusive<i32> = 1..=16;

/// `None`: a strip on one side only, so the part tips and no vise fits.
fn floor_of_a_fit(w: &World) -> Option<f64> {
    InsertVise::new(w, &low_vise(12.0), Some("Setup3"), VisePlacement::FitStockTurned(0.0)).map(|v| v.location().pos.z).ok()
}

/// The simulation cuts the pilot as a tool of its own (#4990). So the fit is the one that a drill as small as the pilot
/// gives, and not the one of the drill of 14.
#[test]
fn the_pilot_of_a_counterbore_sizes_the_grid_too() {
    let mut moved = 0;
    for wide in WIDE.map(|k| f64::from(k) * 0.1) {
        let fit = |finest: &str| {
            let mut j = strip(wide, Some(boxed(60.0, 50.0, 25.0)));
            drill_in(&mut j, "Setup3", "Hole", ("DRILL", 7.0), 0.0, (30.0, 21.5));
            match finest {
                "pilot" => {
                    // Its face stops at Z 28, and its pilot 6 mm lower.
                    let mut p = hole(10.0, 0.0, (30.0, 21.5));
                    if let OpParams::Drill { bottom_z, .. } = &mut p {
                        *bottom_z = Some(Height::fixed(28.0));
                    }
                    j.1.execute(&j.0, CreateOperation::new(&j.0, "Bore", "BORE", SrcRef::Stock, p).expect("a counterbore"));
                    j.1.execute(&j.0, GenerateOperation::new(&j.0, "Bore").expect("its path"));
                }
                "drill" => drill_in(&mut j, "Setup3", "Small", ("DR-0400", 2.0), 0.0, (30.0, 22.0)),
                _ => {}
            }
            floor_of_a_fit(&j.0)
        };
        let (coarse, pilot, drill) = (fit("none"), fit("pilot"), fit("drill"));
        println!("GRID strip {wide:.1} | {coarse:?}, with a pilot {pilot:?}, with a drill {drill:?}");
        assert_eq!(pilot, drill, "{wide}");
        moved += usize::from(pilot != coarse);
    }
    assert!(moved > 0, "the finer grid shows no strip");
}

/// The word of the user for a seat ends when a finer grid can show a strip. With no clip on the way no grid is in the
/// number, so the one that a project has stays.
#[test]
fn the_sum_of_the_stock_has_the_grid_behind_a_clip() {
    let mut moved = 0;
    for (wide, clip) in WIDE.flat_map(|k| [(f64::from(k) * 0.1, true), (f64::from(k) * 0.1, false)]) {
        let mut j = strip(wide, clip.then(|| boxed(60.0, 50.0, 25.0)));
        if !clip {
            takes(&mut j, "Setup2");
        }
        let (before, z) = (held_stock::signature(&j.0, "Setup3").expect("a sum"), floor_of_a_fit(&j.0));
        drill_in(&mut j, "Setup3", "Hole", ("DR-0400", 2.0), 0.0, (30.0, 24.0));
        let then = floor_of_a_fit(&j.0);
        println!("GRID sum {wide:.1} {clip} | {z:?} then {then:?}");
        assert_eq!(held_stock::signature(&j.0, "Setup3") != Some(before), clip, "{wide}");
        assert!(clip || then == z, "{wide}: {z:?}, then {then:?}");
        moved += usize::from(then != z);
    }
    assert!(moved > 0, "the finer grid shows no strip");
}

/// The simulation refuses a clip into a stock from a model, and into a block that stands turned off the axes: no word can
/// stand for a stock that is not known.
#[test]
fn a_refused_clip_has_no_sum() {
    let mut j = strip(0.7, None);
    assert!(held_stock::signature(&j.0, "Setup3").is_some());
    let mut askew = at(0.0, 0.0, 0.0);
    askew.rot = camcraft_app::setup_align::rotation_from_angles([0.0, 0.0, 30.0]).expect("30 degrees");
    j.1.execute(&j.0, ImportModel::from_mesh("billet", slab([30.0, 25.0], 0.0, 25.0)));
    let model = StockShape::FromModel { source: "billet".into() };
    for (shape, at, words) in [(model, Location::default(), "from-model stock"), (boxed(60.0, 50.0, 25.0), askew, "turned off the machine axes")] {
        activate(&j.0, &mut j.1, "Setup2");
        j.1.execute(&j.0, SetStock::new(&j.0, shape, at).expect("a stock"));
        let why = setup_stock::incoming(&j.0, "Setup3").expect_err("refused");
        assert!(why.contains(words), "{why}");
        assert_eq!(held_stock::signature(&j.0, "Setup3"), None, "{words}");
    }
}

/// A clip on another machine is refused too. Setup2 is empty, on another machine, with a block of its own.
#[test]
fn a_clip_on_another_machine_has_no_sum() {
    for j in [super::leads::a_stated_block_on_another_machine(), super::leads::a_copy_on_another_machine()] {
        let why = setup_stock::incoming(&j.0, "Setup4").expect_err("refused");
        assert!(why.contains("the setups are on different machines"), "{why}");
        assert_eq!(held_stock::signature(&j.0, "Setup4"), None);
    }
}
