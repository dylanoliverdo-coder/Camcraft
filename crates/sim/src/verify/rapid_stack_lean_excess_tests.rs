//! #10002: an upright rapid after a leaning cut where the stock is known to a model excess, and
//! a long one. Our own synthetic jobs; no vendor material consulted.

use super::round_tests::bar;
use super::{TOP, block, cut, go, inside, lean, tool};
use crate::cl::{Move, MoveKind, Toolpath};
use crate::geo2d::Region;
use crate::geometry::Mesh;
use crate::verify::probe::Cutter;
use crate::verify::rapid_stack::StandingStock;
use crate::verify::rapid_stack_lean::{leaning_stack_hits, leaning_stack_suspects};
use crate::verify::types::{Mode, VerifyContext, Warning};

const UP: Option<[f64; 3]> = Some([0.0, 0.0, 1.0]);
/// The mesh error of a model, a coarse one, and of a round of 50 and of 100 mm radius in 32 parts.
const EXCESS: [f64; 4] = [0.005, 0.05, 0.241, 0.482];

/// The rapids that law (d7) names with the model excess `excess`, for a flat end mill of 6 mm.
fn named(moves: &[Move], excess: f64, (solid, outline): &(Mesh, Region)) -> Vec<usize> {
    let t = tool(3.0);
    let path = Toolpath::new(moves.to_vec());
    let cx = VerifyContext { stock: Some(outline), region: outline, tool: &t, cutter: Some(Cutter::flat(&t)), mode: Mode::Boundary, stock_top_z: TOP, gouge_tol: 0.01, z_tol: 1e-3, model_excess: excess, ..Default::default() };
    let stock = StandingStock { solid: Some(&solid.facets), outline: Some(outline), facets: Some(&solid.facets), prior: None };
    let mut w = Vec::new();
    leaning_stack_hits(&path, &cx, &[], &leaning_stack_suspects(&path, &cx), &stock, &mut w);
    w.iter().map(|w| if let Warning::RapidInStock { at } | Warning::ShankHit { at, .. } = *w { at } else { panic!("{w:?}") }).collect()
}

/// The tool turns upright far over the stock.
fn over() -> Move {
    go(MoveKind::Rapid, (20.0, 0.0, 200.0), (20.0, 0.0, 200.0), UP)
}

/// Law (d) reads the bare height, and this law the height less the excess. From the floor of a
/// leaning cut up to the excess no law read the rapid, and 16 mm of metal stands over that floor.
#[test]
fn an_upright_rapid_near_the_floor_of_a_leaning_cut_is_named_with_each_excess() {
    let p = [0.0, 0.0, 45.0];
    let (rapid, slot) = (inside(p, [0.0, 0.0, 30.0], [0.0, 0.0, 1.0], false), inside(p, [0.0, 0.0, 30.0], lean(60.0), false));
    assert!(rapid > 2.9 && slot < -9.0, "metal in the rapid that the cut did not take: {rapid:.2} mm, {slot:.2} mm");
    for excess in EXCESS {
        for up in [0.0, 0.5 * excess, 0.8 * excess, excess, excess + 0.01, 1.0] {
            let z = 30.0 + up;
            let side = go(MoveKind::Rapid, (20.0, 0.0, z), (-20.0, 0.0, z), UP);
            let down = go(MoveKind::Rapid, (0.0, 0.0, 200.0), (0.0, 0.0, z), UP);
            for (way, last) in [("side", side), ("down", down)] {
                assert_eq!(named(&[cut(30.0, 60.0), over(), last], excess, &block()), vec![2], "{way}, {up} mm over the floor, excess {excess}");
            }
        }
    }
}

/// The excess holds no rapid where no leaning cut hides metal: law (d) reads the same stock
/// there, and it takes the bare height. Close over the floor of an upright cut, over the crown
/// of a lying bar, and over its side.
#[test]
fn the_excess_names_no_rapid_away_from_the_leaning_cut() {
    let none = Vec::<usize>::new();
    let slot = |z: f64, deg: f64| go(MoveKind::Feed, (-20.0, -30.0, z), (20.0, -30.0, z), Some(lean(deg)));
    for excess in EXCESS {
        for gap in [0.0, 0.004, 0.05, 0.2] {
            let floor = [
                slot(45.0, -60.0),
                over(),
                go(MoveKind::Feed, (-30.0, 10.0, 30.0), (30.0, 10.0, 30.0), UP),
                go(MoveKind::Rapid, (30.0, 10.0, 30.0 + gap), (-30.0, 10.0, 30.0 + gap), UP),
            ];
            assert_eq!(named(&floor, excess, &block()), none, "{gap} mm over an upright floor, excess {excess}");
            for y in [0.0, 1.0, 10.0, 25.0] {
                // The side of the cutter that is nearest to the crown is the first to touch.
                let z = (50.0_f64.powi(2) - (y - 3.0_f64).max(0.0).powi(2)).sqrt();
                let along = [slot(38.0, 20.0), over(), go(MoveKind::Rapid, (30.0, y, z + gap), (-30.0, y, z + gap), UP)];
                assert_eq!(named(&along, excess, &bar()), none, "{gap} mm over a lying bar at Y{y}, excess {excess}");
            }
        }
    }
}

/// Over the metal that a leaning cut left under the crown of the bar, a rapid in the range of the
/// excess can touch the true round, so it is named, and one over that range is clear.
#[test]
fn over_the_leaning_cut_the_excess_counts_as_metal() {
    let excess = 0.241;
    let at = |gap: f64| named(&[cut(30.0, 60.0), over(), go(MoveKind::Rapid, (20.0, 0.0, TOP + gap), (-20.0, 0.0, TOP + gap), UP)], excess, &bar());
    assert_eq!(at(0.1), vec![2]);
    assert_eq!(at(excess + 0.01), Vec::<usize>::new());
}

/// The count cap of the walk is 2048 mm. An upright rapid over that is read in pieces, so it is
/// clear in air, and it is named where one of its pieces meets the metal over a leaning cut.
#[test]
fn a_long_upright_rapid_is_read_in_pieces() {
    for half in [500.0, 720.0, 730.0, 800.0, 3000.0] {
        let line = |kind: MoveKind, z: f64| go(kind, (-half, -half, z), (half, half, z), UP);
        let lift = go(MoveKind::Rapid, (half, half, 30.0), (-20.0, 0.0, 200.0), UP);
        let length = 2.0 * half * std::f64::consts::SQRT_2;
        let air = [line(MoveKind::Feed, 30.0), lift, cut(40.0, 45.0), over(), lift, line(MoveKind::Rapid, 31.0)];
        assert_eq!(named(&air, 0.0, &block()), Vec::<usize>::new(), "{length:.0} mm in air");
        let struck = [cut(30.0, 60.0), over(), go(MoveKind::Rapid, (half, 0.0, 31.0), (-half, 0.0, 31.0), UP)];
        assert_eq!(named(&struck, 0.0, &block()), vec![2], "{:.0} mm through metal", 2.0 * half);
    }
}
