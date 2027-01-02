//! #9658: the check for the peak of a round end names no usual right job. Each rapid here that is clear goes where
//! a cut went before, over the stock that stands, or over a part with no stock. Each has a twin in metal that is held.
//!
//! Provenance: our own fixtures; the heights are plane geometry of a ball and of a corner arc.
//!
//! Gate map (#9658): covers camcraft_sim::verify (peak, rapids, engine).

use super::sideways_rapids::{at, rect};
use camcraft_sim::cl::{Move, MoveKind, Toolpath};
use camcraft_sim::geo2d::Region;
use camcraft_sim::stock_sim::{Columns, Dexel};
use camcraft_sim::verify::{Cutter, Mode, ToolGeom, VerifyContext, Warning, verify, verify_bodies_with_prior};

type P3 = (f64, f64, f64);

fn tool(radius: f64) -> ToolGeom {
    ToolGeom { radius, nose_radius: 0.0, flute_len: 20.0, shank_radius: radius, shank_len: 20.0, holder_radius: radius, holder_len: 1.0 }
}

fn feed(a: P3, b: P3) -> Move {
    at(MoveKind::Feed, a, b)
}

fn rapid(a: P3, b: P3) -> Move {
    at(MoveKind::Rapid, a, b)
}

/// The context of a round end of corner `corner_r` in a stock with its top at `top`.
fn context<'a>(stock: &'a Region, tool: &'a ToolGeom, corner_r: f64, top: f64) -> VerifyContext<'a> {
    let cutter = Some(Cutter { corner_r, ..Cutter::flat(tool) });
    VerifyContext { region: stock, stock: Some(stock), tool, cutter, mode: Mode::Area, stock_top_z: top, clearance_z: 40.0, gouge_tol: 0.01, z_tol: 1e-6, ..Default::default() }
}

/// The finding of the rapid law on the last move.
fn last(w: &[Warning], moves: usize) -> Option<&Warning> {
    w.iter().find(|w| matches!(w, Warning::RapidInStock { at } | Warning::RapidNotJudged { at } if at + 1 == moves))
}

fn finding(moves: &[Move], cx: &VerifyContext) -> Option<Warning> {
    last(&verify(&Toolpath { moves: moves.to_vec(), ..Toolpath::default() }, cx), moves.len()).cloned()
}

/// A rapid back along a cut, and one straight down into it, up to one gouge tolerance (0.01 mm) beside its middle: a
/// posted point has three decimals. The side of a ball is steep, so 0.001 mm there is up to 0.02 mm in height.
#[test]
fn a_rapid_one_tolerance_beside_its_own_cut_is_clear() {
    let stock = rect(30.0);
    let cut = feed((-20.0, 0.0, 5.0), (20.0, 0.0, 5.0));
    let mut held = Vec::new();
    for (radius, corner) in [(3.0, 3.0), (5.0, 5.0), (10.0, 10.0), (3.0, 1.0), (5.0, 2.0)] {
        let tool = tool(radius);
        let cx = context(&stock, &tool, corner, 15.0);
        for side in [0.001, 0.002, 0.005, 0.009] {
            for up in [0.0, 0.05, 0.1, 0.15] {
                for (way, m) in [("back", rapid((15.0, side, 5.0 + up), (-15.0, side, 5.0 + up))), ("down", rapid((0.0, side, 30.0), (0.0, side, 5.0 + up)))] {
                    if finding(&[cut, m], &cx).is_some() {
                        held.push(format!("R{radius} corner {corner}: {way}, {side} beside, {up} over"));
                    }
                }
            }
        }
        // 0.06 mm beside the middle the rim is 0.05 mm in the wall.
        assert!(finding(&[cut, rapid((15.0, 0.06, 5.0), (-15.0, 0.06, 5.0))], &cx).is_some(), "R{radius} corner {corner}: in the wall");
    }
    assert!(held.is_empty(), "clear rapids that are held: {held:#?}");
}

/// The cut from (-half, 0) to (half, 0), turned by `deg`, in `pieces` feeds with coordinates of three decimals.
fn short_pieces(half: f64, deg: f64, pieces: i32, z: impl Fn(i32) -> f64) -> Vec<Move> {
    let (sin, cos) = deg.to_radians().sin_cos();
    let dec = |v: f64| (v * 1000.0).round() / 1000.0;
    let p = |k: i32| {
        let s = -half + 2.0 * half * f64::from(k) / f64::from(pieces);
        (dec(s * cos), dec(s * sin), z(k))
    };
    (0..pieces).map(|k| feed(p(k), p(k + 1))).collect()
}

/// The rapid back along [`short_pieces`], 10 mm short of each end.
fn back(half: f64, deg: f64, z: f64) -> Move {
    let (sin, cos) = deg.to_radians().sin_cos();
    let s = half - 10.0;
    rapid((s * cos, s * sin, z), (-s * cos, -s * sin, z))
}

/// Each joint of two pieces cost the search some hundred squares, so a slot of 1000 pieces had none left.
#[test]
fn a_rapid_back_along_a_line_of_many_short_pieces_is_clear() {
    let stock = rect(200.0);
    for (radius, half, pieces) in [(5.0, 150.0, 1000), (10.0, 100.0, 500)] {
        let tool = tool(radius);
        let cx = context(&stock, &tool, radius, 30.0);
        for deg in [0.0, 30.0] {
            let mut moves = short_pieces(half, deg, pieces, |_| 15.0);
            moves.push(back(half, deg, 15.0));
            assert_eq!(finding(&moves, &cx), None, "R{radius}, {pieces} pieces, {deg} degrees");
            if let Some(m) = moves.last_mut() {
                let (sin, cos) = deg.to_radians().sin_cos();
                (m.from.x, m.from.y, m.to.x, m.to.y) = (m.from.x - 0.06 * sin, m.from.y + 0.06 * cos, m.to.x - 0.06 * sin, m.to.y + 0.06 * cos);
            }
            assert!(finding(&moves, &cx).is_some(), "R{radius}, {pieces} pieces, {deg} degrees: 0.06 mm beside the line");
        }
    }
}

/// On a sloped line of many short pieces the search can still come to its limit. Then the rapid is held, and the text
/// says that it was not judged.
#[test]
fn a_search_that_comes_to_no_end_holds_with_its_own_text() {
    let (stock, tool) = (rect(30.0), tool(5.0));
    let cx = context(&stock, &tool, 5.0, 20.0);
    let mut moves = short_pieces(25.0, 45.0, 332, |k| ((10.051 - 0.596 * f64::from(k) / 332.0) * 1000.0).round() / 1000.0);
    moves.push(rapid((8.332, 8.332, 9.613), (11.496, 11.496, 9.559)));
    let w = finding(&moves, &cx).expect("a finding");
    assert_eq!(w, Warning::RapidNotJudged { at: moves.len() - 1 });
    assert!(w.blocks_post() && w.to_string().contains("was not judged"), "{w}");
}

/// Passes of a ball of 10 mm at `z`, 6 mm apart: each leaves a peak of 1 mm to the next one. The last move goes over
/// them at `over`.
fn passes(z: f64, over: f64) -> Vec<Move> {
    let mut moves: Vec<Move> = (-3..=3).map(|k| 6.0 * f64::from(k)).map(|y| feed((-20.0, y, z), (20.0, y, z))).collect();
    moves.push(rapid((0.0, -15.0, over), (0.0, 15.0, over)));
    moves
}

/// A part with a terrace at Z5 beside a boss at Z20 and no stock: nothing says that metal stands over the terrace.
#[test]
fn a_rapid_over_a_low_place_of_a_part_with_no_stock_is_clear() {
    let (part, tool) = (rect(30.0), tool(5.0));
    let moves = passes(5.0, 5.5);
    let with_stock = context(&part, &tool, 5.0, 20.0);
    assert_eq!(finding(&moves, &VerifyContext { stock: None, ..with_stock.clone() }), None, "no stock");
    assert!(finding(&moves, &with_stock).is_some(), "0.5 mm in the peaks of a stock");
}

/// An operation ahead faced the stock of 10 mm down to Z7. The passes at Z6.5 leave a peak to Z7.5 in the raw stock
/// and to Z7 in the faced one, and the rapid is at Z7.2.
#[test]
fn a_rapid_over_the_stock_that_an_operation_ahead_faced_is_clear() {
    let (stock, tool) = (rect(30.0), tool(5.0));
    let raw = Dexel::block(-30.0, -30.0, 30.0, 30.0, 10.0, 0.5).expect("a block");
    let faced = Dexel::block(-30.0, -30.0, 30.0, 30.0, 7.0, 0.5).expect("a block");
    let moves = passes(6.5, 7.2);
    let path = Toolpath { moves: moves.clone(), ..Toolpath::default() };
    let read = |cut_ahead: bool, left: Option<&Dexel>, over: f64| {
        let cx = VerifyContext { cut_ahead, ..context(&stock, &tool, 5.0, 10.0) };
        let mut path = path.clone();
        if let Some(m) = path.moves.last_mut() {
            (m.from.z, m.to.z) = (over, over);
        }
        last(&verify_bodies_with_prior(&path, &cx, &[], || left.map(Columns::of_grid), 1e-6), moves.len()).cloned()
    };
    let hit = Some(Warning::RapidInStock { at: moves.len() - 1 });
    assert_eq!(read(true, Some(&faced), 7.2), None, "0.2 mm over the faced stock");
    assert_eq!(read(true, None, 7.2), None, "what is left cannot be read: the answer of the other reads");
    assert_eq!(read(false, None, 7.2), hit, "nothing ahead: 0.3 mm in the peaks");
    assert_eq!(read(true, Some(&raw), 7.2), hit, "the operation ahead cut at a different place");
    assert_eq!(read(true, Some(&faced), 6.9), hit, "0.1 mm in the faced stock");
}
