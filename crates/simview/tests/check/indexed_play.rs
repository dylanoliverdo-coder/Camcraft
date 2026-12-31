//! #2587: a section cut at an A index in the 3D playback, with no UI: the
//! picture shows the part turned and the tool upright, as on the machine.
//!
//! Gate map: covers camcraft-simview src/playback.rs, src/playback and
//! src/play_seed.rs, and camcraft-sim src/stock_sim/preview.rs.
//!
//! Provenance: our own fixtures; RS-274 / ISO 841 for the A axis.

use camcraft_gcode::IndexedA;
use camcraft_sim::geometry::Point3;
use camcraft_simview::play_seed::seed;
use camcraft_simview::playback::{Camera, Engine, Picture, Playback};

use super::playback::picture;
use super::viewer::args;
use super::{program, tmp, TOOLS};

/// The slot of `program` at A0 (lines 8-11), then a slot at A90 (lines 14-18).
pub const TWO_SLOTS: &str = "G0 Z50.\nG0 A90.\nG0 X-30. Y-5. Z30.\nG0 Z22.\nG1 Z18. F300.\nG1 X30. F600.\nG0 Z50.\nG0 A0.\n";

fn play(name: &str, nc: &str, stock: [f64; 6], indexed: Option<IndexedA>) -> Playback {
    let mut a = args(&tmp(name, nc), TOOLS);
    (a.stock, a.indexed_a, a.cell) = (stock, indexed, Some(0.625));
    Playback::new(seed(&a).expect("the program seeds"))
}

const STOCK: [f64; 6] = [-40.0, -20.0, -10.0, 40.0, 20.0, 0.0];
const PLUS: Option<IndexedA> = Some(IndexedA { reversed: false });

/// A slot along X, 2 mm deep, in the top of a stock with its middle at `y`
/// and its top at `z`. `index` goes before the first move.
fn top_slot(index: &str, y: f64, z: f64) -> String {
    format!(
        "%\nO0100 (TEST)\nG21\nG90 G17 G94 G54 G40 G49 G80\nT1 M6\nG43 H1\nS8000 M3\n{index}G0 X-30. Y{y:.1} Z{:.1}\nG0 Z{:.1}\nG1 Z{:.1} F300.\nG1 X20. F600.\nG0 Z{:.1}\nM30\n%\n",
        z + 30.0, z + 2.0, z - 2.0, z + 30.0
    )
}

/// The pixels that show material in one picture only, and those whose light
/// differs by more than a tenth.
fn differ(a: &Picture, b: &Picture) -> (usize, usize) {
    let both = || a.shade.iter().zip(&b.shade);
    let seen = both().filter(|(a, b)| (**a > 0) != (**b > 0)).count();
    let light = both().filter(|(a, b)| **a > 0 && **b > 0 && a.abs_diff(**b) > 25).count();
    (seen, light)
}

#[test]
fn the_turned_part_is_drawn_as_a_stock_that_stands_turned() {
    // The reference is a 3-axis program on a stock box that stands as the turned one does: the
    // same words cut it. A picture with the wrong sense of A, an eye that does not turn, or a
    // lamp that turns with the part (dark at A180) is not the same.
    let cases = [
        ("90", false, [-40.0, -10.0, -20.0, 40.0, 0.0, 20.0]),
        ("180", false, [-40.0, -20.0, 0.0, 40.0, 20.0, 10.0]),
        ("270", false, [-40.0, 0.0, -20.0, 40.0, 10.0, 20.0]),
        ("90", true, [-40.0, 0.0, -20.0, 40.0, 10.0, 20.0]),
    ];
    for (i, (a, reversed, stands)) in cases.into_iter().enumerate() {
        let (y, z) = (0.5 * (stands[1] + stands[4]), stands[5]);
        let turned = play(&format!("turned-{i}.nc"), &top_slot(&format!("G0 A{a}.\n"), y, z), STOCK, Some(IndexedA { reversed }));
        let still = play(&format!("still-{i}.nc"), &top_slot("", y, z), stands, None);
        assert_eq!(turned.cell(), still.cell());
        let (lo, hi) = turned.view_bounds();
        let camera = Camera::fit(lo, hi, 160.0 / 120.0);
        let (mut one, mut two) = (Engine::spawn(&turned).expect("threads"), Engine::spawn(&still).expect("threads"));
        let mut shown = Vec::new();
        for at in [0, 5] {
            let (got, want) = (picture(&mut one, at, camera), picture(&mut two, at, camera));
            let lit = want.shade.iter().filter(|s| **s > 0).count();
            assert!(lit > 1000, "A{a}: {lit}");
            let (seen, light) = differ(&got, &want);
            assert!(seen <= lit / 100 && light <= lit / 50, "A{a} reversed {reversed}, move {at}: {seen} and {light} of {lit} pixels");
            shown.push(got);
        }
        // The cut shows, so this test does not compare two blank faces.
        let (_, cut) = differ(&shown[0], &shown[1]);
        assert!(cut > 20, "A{a}: the slot does not show: {cut}");
    }
}

#[test]
fn the_tool_stays_upright_at_the_words_of_the_program() {
    let p = play("turned-tool.nc", &program(TWO_SLOTS), STOCK, PLUS);
    // Move 8 is line 17: the slot at A90 from X-30 to X30, at the program's Y-5 Z18.
    assert_eq!((p.lines()[8], p.index_a(8), p.index_a(4), p.index_a(10)), (17, 90.0, 0.0, 0.0));
    let tip = p.tool_at(8, 0.5).expect("a tool").tip;
    assert!(tip.x.abs() < 1e-9 && (tip.y + 5.0).abs() < 1e-9 && (tip.z - 18.0).abs() < 1e-9, "{tip:?}");
    // The stock keeps its box in the part frame; the eye holds it at A0 and at A90.
    let near = |got: Point3, want: [f64; 3]| (got.x - want[0]).abs() < 1e-9 && (got.y - want[1]).abs() < 1e-9 && (got.z - want[2]).abs() < 1e-9;
    let (lo, hi) = p.bounds();
    assert!(near(lo, [-40.0, -20.0, -10.0]) && near(hi, [40.0, 20.0, 0.0]), "{lo:?} {hi:?}");
    let (lo, hi) = p.view_bounds();
    assert!(near(lo, [-40.0, -20.0, -20.0]) && near(hi, [40.0, 20.0, 20.0]), "{lo:?} {hi:?}");
    // With no turn, the eye is fitted to the stock as before.
    let flat = play("turned-none.nc", &program(""), STOCK, None);
    assert_eq!(flat.view_bounds(), flat.bounds());
}

#[test]
fn each_move_has_the_length_of_its_tool_and_a_reference_move_at_an_index_plays() {
    // #9060: T1 is 70 mm long and T2 is 110 mm. The slots are cut with T1; T2 goes over the part at A90.
    let body = format!("{TWO_SLOTS}T2 M6\nG43 H2\nS8000 M3\nG0 X0. Y0. Z50.\nG0 A90.\nG53 G0 Z60.\nG0 X5.\n");
    let mut a = args(&tmp("turned-lengths.nc", &program(&body)), &format!("{TOOLS},T2=10:flute=60:holder=40x50:center-cut"));
    (a.stock, a.indexed_a, a.cell) = (STOCK, PLUS, Some(0.625));
    let p = Playback::new(seed(&a).expect("the program seeds"));
    let over = |at: usize| p.tool_at(at, 1.0).and_then(|t| Some(t.nose()?.z - t.tip.z)).expect("a tool with a length");
    let line = |l: usize| p.lines().iter().position(|have| *have == l).expect("a played line");
    for (l, index, length) in [(17, 90.0, 70.0), (23, 0.0, 110.0), (25, 90.0, 110.0), (26, 90.0, 110.0)] {
        let at = line(l);
        assert_eq!(p.index_a(at), index, "line {l}");
        assert!((over(at) - length).abs() < 1e-9, "line {l}: {}", over(at));
    }
}

#[test]
fn the_machine_is_not_drawn_at_an_index_and_says_why() {
    let p = play("turned-machine.nc", &program(TWO_SLOTS), STOCK, PLUS);
    assert!(p.machine().is_ok(), "{:?}", p.machine());
    for at in [0, 4, 10, 11] {
        assert!(p.machine_at(at, 0.0).is_ok_and(|e| !e.is_empty()), "move {at} is at A0");
    }
    for at in 5..10 {
        assert_eq!(p.machine_at(at, 0.0), Err("the part is at A90, and the model's rotary axes stand at 0".to_owned()), "move {at}");
    }
}
