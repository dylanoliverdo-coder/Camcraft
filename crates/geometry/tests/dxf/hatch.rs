//! #10168: import keeps the layer and the boundary of each HATCH that it skips, and the sketch says
//! which closed chains stand in a boundary that no chain draws.
//! Provenance: our own made-up drawings in the public DXF HATCH, BLOCK and INSERT group codes; the
//! expected values are worked by hand.

use camcraft_geometry::drawing::{HatchVertex, SkippedHatch, Unit, Units};
use camcraft_geometry::dxf::parse;
use camcraft_geometry::geo2d::Point2;
use camcraft_geometry::sketch_chains::ChainId;
use camcraft_geometry::sketch_data::SketchData;
use camcraft_geometry::sketch_edit::{move_chains, split_parts};
use camcraft_geometry::sketch_hatch::HatchFault;

pub(super) fn drawing(units: i32, blocks: &str, entities: &str) -> String {
    format!(
        "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n{units}\n0\nENDSEC\n0\nSECTION\n2\nBLOCKS\n{blocks}0\nENDSEC\n\
         0\nSECTION\n2\nENTITIES\n{entities}0\nENDSEC\n0\nEOF\n"
    )
}

/// A HATCH on `layer` with the boundary paths `paths`. The elevation point has groups 10, 20 and
/// 30 too, and the seed point at the end has 10 and 20.
pub(super) fn hatch(layer: &str, more: &str, paths: &[String]) -> String {
    format!(
        "0\nHATCH\n8\n{layer}\n10\n0\n20\n0\n30\n0\n{more}2\nSOLID\n70\n1\n71\n0\n91\n{}\n{}75\n0\n76\n1\n98\n1\n10\n5\n20\n5\n",
        paths.len(),
        paths.concat()
    )
}

/// A polyline path with `flags` and the vertices (x, y, bulge).
pub(super) fn poly(flags: i32, all: &[(f64, f64, f64)]) -> String {
    let body: String = all.iter().map(|(x, y, b)| format!("10\n{x}\n20\n{y}\n42\n{b}\n")).collect();
    format!("92\n{}\n72\n1\n73\n1\n93\n{}\n{body}97\n0\n", flags | 2, all.len())
}

pub(super) fn rectangle([x, y, u, v]: [f64; 4]) -> String {
    poly(1, &[(x, y, 0.0), (u, y, 0.0), (u, v, 0.0), (x, v, 0.0)])
}

/// A path of `edges`, with one source object.
fn edges(all: &[&str]) -> String {
    format!("92\n1\n93\n{}\n{}97\n1\n330\n2A\n", all.len(), all.concat())
}

pub(super) fn circle(layer: &str, x: f64, y: f64, r: f64) -> String {
    format!("0\nCIRCLE\n8\n{layer}\n10\n{x}\n20\n{y}\n40\n{r}\n")
}

pub(super) fn ring(layer: &str, [x, y, u, v]: [f64; 4]) -> String {
    format!("0\nLWPOLYLINE\n8\n{layer}\n90\n4\n70\n1\n10\n{x}\n20\n{y}\n10\n{u}\n20\n{y}\n10\n{u}\n20\n{v}\n10\n{x}\n20\n{v}\n")
}

fn kept(text: &str) -> Vec<SkippedHatch> {
    let doc = parse(text.as_bytes()).unwrap_or_else(|e| panic!("reads: {e}"));
    assert_eq!(doc.summary.skipped.contains_key("HATCH"), text.contains("HATCH"));
    doc.summary.hatches
}

/// The one path of the one hatch of `entities`.
fn path(entities: &str) -> Vec<HatchVertex> {
    let all = kept(&drawing(4, "", entities));
    let [SkippedHatch { paths: Some(paths), .. }] = all.as_slice() else { panic!("one hatch that is read: {all:?}") };
    let [path] = paths.as_slice() else { panic!("one path: {paths:?}") };
    path.clone()
}

fn extents(path: &[HatchVertex]) -> [f64; 4] {
    path.iter().fold([f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY], |[a, b, c, d], v| {
        [a.min(v.at.x), b.min(v.at.y), c.max(v.at.x), d.max(v.at.y)]
    })
}

fn near(a: &[f64], b: &[f64]) {
    assert!(a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-6), "{a:?} is not {b:?}");
}

pub(super) fn sketch(text: &str) -> SketchData {
    SketchData::from_dxf(parse(text.as_bytes()).expect("reads"), None, None).expect("a sketch")
}

fn on(data: &SketchData, layer: &str) -> ChainId {
    data.chains().by_layer(layer)[0].id()
}

pub(super) fn doubt(data: &SketchData, layer: &str) -> Option<HatchFault> {
    data.hatch_doubt(on(data, layer)).map(|d| d.why)
}

pub(super) fn undrawn(lo: (f64, f64), hi: (f64, f64)) -> Option<HatchFault> {
    Some(HatchFault::Undrawn { lo: Point2::new(lo.0, lo.1), hi: Point2::new(hi.0, hi.1) })
}

#[test]
fn a_polyline_boundary_is_kept_with_its_layer_and_its_arcs() {
    let text = hatch("fill", "", &[poly(1, &[(0.0, 0.0, 0.0), (10.0, 0.0, 1.0), (10.0, 6.0, 0.0), (0.0, 6.0, 0.0)])]);
    let all = kept(&drawing(4, "", &text));
    assert_eq!(all[0].layer, "fill");
    let v = |x, y, bulge| HatchVertex { at: Point2::new(x, y), bulge };
    assert_eq!(path(&text), [v(0.0, 0.0, 0.0), v(10.0, 0.0, 1.0), v(10.0, 6.0, 0.0), v(0.0, 6.0, 0.0)]);
}

#[test]
fn an_edge_boundary_is_joined_in_its_order() {
    let bottom = "72\n1\n10\n0\n20\n0\n11\n10\n21\n0\n";
    // Drawn against the walk.
    let right = "72\n1\n10\n10\n20\n6\n11\n10\n21\n0\n";
    let left = "72\n1\n10\n0\n20\n6\n11\n0\n21\n0\n";
    // The top is a half circle over (5, 6), counterclockwise, and then the same arc clockwise: its
    // angles are measured clockwise.
    let round = "72\n2\n10\n5\n20\n6\n40\n5\n50\n0\n51\n180\n73\n1\n";
    let clockwise = "72\n2\n10\n5\n20\n6\n40\n5\n50\n180\n51\n360\n73\n0\n";
    for top in [round, clockwise] {
        let path = path(&hatch("0", "", &[edges(&[bottom, right, top, left])]));
        near(&extents(&path), &[0.0, 0.0, 10.0, 11.0]);
        assert_eq!(path.iter().filter(|v| v.bulge > 0.4).count(), 2, "two quarters of the half circle: {path:?}");
    }
    let whole = path(&hatch("0", "", &[edges(&["72\n2\n10\n5\n20\n6\n40\n5\n50\n0\n51\n360\n73\n1\n"])]));
    near(&extents(&whole), &[0.0, 1.0, 10.0, 11.0]);
    assert_eq!(whole.len(), 4, "the end of a full turn is its start: {whole:?}");
}

#[test]
fn ellipse_and_spline_edges_are_kept_as_short_chords() {
    let half = "72\n3\n10\n0\n20\n0\n11\n20\n21\n0\n40\n0.5\n50\n0\n51\n180\n73\n1\n";
    let shut = "72\n1\n10\n-20\n20\n0\n11\n20\n21\n0\n";
    let round = path(&hatch("0", "", &[edges(&[half, shut])]));
    near(&extents(&round), &[-20.0, 0.0, 20.0, 10.0]);
    assert!(round.iter().filter(|v| v.at.y > 0.0).all(|v| ((v.at.x / 20.0).hypot(v.at.y / 10.0) - 1.0).abs() < 1e-9));
    // A quadratic Bezier over (0, 0), (10, 10), (20, 0): its top is at (10, 5).
    let bow = "72\n4\n94\n2\n73\n0\n74\n0\n95\n6\n96\n3\n40\n0\n40\n0\n40\n0\n40\n1\n40\n1\n40\n1\n10\n0\n20\n0\n10\n10\n20\n10\n10\n20\n20\n0\n97\n0\n";
    let base = "72\n1\n10\n20\n20\n0\n11\n0\n21\n0\n";
    let bowed = path(&hatch("0", "", &[edges(&[bow, base])]));
    near(&extents(&bowed), &[0.0, 0.0, 20.0, 5.0]);
    // The same curve with weights, directly after each point and all after the last one.
    let head = "72\n4\n94\n2\n73\n1\n74\n0\n95\n6\n96\n3\n40\n0\n40\n0\n40\n0\n40\n1\n40\n1\n40\n1\n";
    let each = format!("{head}10\n0\n20\n0\n42\n1\n10\n10\n20\n10\n42\n0.5\n10\n20\n20\n0\n42\n1\n97\n0\n");
    let after = format!("{head}10\n0\n20\n0\n10\n10\n20\n10\n10\n20\n20\n0\n42\n1\n42\n0.5\n42\n1\n97\n0\n");
    let weighted = path(&hatch("0", "", &[edges(&[&each, base])]));
    // At its middle: (1 * 0 + 2 * 0.5 * 10 + 1 * 0) / (1 + 2 * 0.5 + 1).
    near(&extents(&weighted), &[0.0, 0.0, 20.0, 10.0 / 3.0]);
    assert_eq!(path(&hatch("0", "", &[edges(&[&after, base])])), weighted);
}

/// The common groups of an entity can have a 92 too: the size of its proxy graphic.
#[test]
fn a_proxy_graphic_does_not_hide_the_boundary() {
    let path = path(&hatch("0", "92\n4\n310\n00FF00FF\n", &[rectangle([0.0, 0.0, 10.0, 6.0])]));
    near(&extents(&path), &[0.0, 0.0, 10.0, 6.0]);
}

/// The order of these edges is not end to end. The box round them all is kept: it errs to the question.
#[test]
fn edges_that_do_not_join_are_kept_as_their_box() {
    let line = |a: (f64, f64), b: (f64, f64)| format!("72\n1\n10\n{}\n20\n{}\n11\n{}\n21\n{}\n", a.0, a.1, b.0, b.1);
    let all = [line((0.0, 0.0), (10.0, 0.0)), line((0.0, 6.0), (0.0, 0.0)), line((10.0, 0.0), (10.0, 6.0)), line((10.0, 6.0), (0.0, 6.0))];
    let path = path(&hatch("0", "", &[edges(&all.each_ref().map(String::as_str))]));
    assert_eq!(path.len(), 4);
    near(&extents(&path), &[0.0, 0.0, 10.0, 6.0]);
}

#[test]
fn a_hatch_seen_from_below_is_mirrored() {
    let path = path(&hatch("0", "210\n0\n220\n0\n230\n-1\n", &[rectangle([2.0, 1.0, 10.0, 6.0])]));
    near(&extents(&path), &[-10.0, 1.0, -2.0, 6.0]);
}

/// Each of these files opened before, so it still opens. The boundary is unread, not lost.
#[test]
fn a_boundary_that_cannot_be_read_is_kept_as_unread() {
    let good = hatch("fill", "", &[rectangle([0.0, 0.0, 10.0, 6.0])]);
    let bad = [
        "0\nHATCH\n8\nfill\n".to_owned(),
        good.replace("91\n1\n", "91\n2\n"),
        good.replace("93\n4\n", "93\n5\n"),
        good.replace("93\n4\n", "93\n-1\n"),
        good.replace("93\n4\n", "93\n2000000000\n"),
        hatch("fill", "210\n1\n220\n0\n230\n0\n", &[rectangle([0.0, 0.0, 10.0, 6.0])]),
        hatch("fill", "", &[edges(&["72\n9\n10\n0\n20\n0\n"])]),
        hatch("fill", "", &[poly(1, &[(0.0, 0.0, 0.0), (1e12, 0.0, 0.0), (0.0, 5.0, 0.0)])]),
    ];
    for text in bad {
        assert_eq!(kept(&drawing(4, "", &text)), [SkippedHatch { layer: "fill".into(), paths: None }], "{text}");
        let data = sketch(&drawing(4, "", &(text + &circle("holes", 50.0, 50.0, 3.0))));
        assert_eq!(doubt(&data, "holes"), Some(HatchFault::Unread));
    }
    let paper = hatch("fill", "67\n1\n", &[rectangle([0.0, 0.0, 10.0, 6.0])]);
    assert_eq!(kept(&drawing(4, "", &paper)), [], "a hatch of the paper is no part of the model");
}

#[test]
fn more_boundary_than_the_limit_is_one_unread_hatch() {
    let points: Vec<_> = (0..90_000).map(|i| { let a = f64::from(i) * 6e-5; (100.0 * a.cos(), 100.0 * a.sin(), 0.0) }).collect();
    let one = hatch("fill", "", &[poly(1, &points)]);
    let all = kept(&drawing(4, "", &one.repeat(3)));
    let read: Vec<bool> = all.iter().map(|h| h.paths.is_some()).collect();
    assert_eq!(read, [true, true, false]);
    // A block is read one time, and only its copies use the room of the drawing.
    let blocks = format!("0\nBLOCK\n8\n0\n2\nPART\n70\n0\n10\n0\n20\n0\n30\n0\n3\nPART\n{one}0\nENDBLK\n8\n0\n");
    let insert = "0\nINSERT\n8\n0\n2\nPART\n10\n0\n20\n0\n30\n0\n";
    let all = kept(&(drawing(4, &blocks, &insert.repeat(3))));
    assert_eq!(all.iter().map(|h| h.paths.is_some()).collect::<Vec<_>>(), [true, true, false]);
}

/// The block is read one time. Each INSERT places the boundary, and layer 0 takes its layer.
#[test]
fn a_hatch_in_a_block_is_placed_by_each_insert() {
    let half = poly(1, &[(1.0, 1.0, 0.0), (5.0, 1.0, 1.0)]);
    let body = hatch("0", "", &[half]);
    let blocks = format!("0\nBLOCK\n8\n0\n2\nPART\n70\n0\n10\n1\n20\n1\n30\n0\n3\nPART\n{body}{}0\nENDBLK\n8\n0\n", circle("holes", 3.0, 2.0, 0.5));
    let insert = |layer: &str, x: f64, more: &str| format!("0\nINSERT\n8\n{layer}\n2\nPART\n10\n{x}\n20\n0\n30\n0\n{more}");
    let text = drawing(4, &blocks, &(insert("a", 0.0, "") + &insert("b", 100.0, "41\n2\n42\n2\n50\n90\n") + &insert("c", 200.0, "41\n2\n") + &insert("d", 300.0, "42\n-1\n")));
    let all = kept(&text);
    assert_eq!(all.iter().map(|h| h.layer.as_str()).collect::<Vec<_>>(), ["a", "b", "c", "d"]);
    let of = |i: usize| all[i].paths.as_ref().expect("read")[0].clone();
    // The chord runs from (0, 0) along +X, and the half circle turns back over it.
    assert_eq!(of(0).len(), 2);
    near(&extents(&of(0)), &[0.0, 0.0, 4.0, 0.0]);
    near(&extents(&of(1)), &[100.0, 0.0, 100.0, 8.0]);
    assert_eq!((of(1)[1].bulge, of(3)[1].bulge), (1.0, -1.0), "a mirror turns the arc round");
    // An unequal scale gives half an ellipse: 8 wide and 2 high.
    near(&extents(&of(2)), &[200.0, 0.0, 208.0, 2.0]);
    let data = sketch(&text);
    let asks = data.chains().closed.iter().filter(|c| data.hatch_doubt(c.id).is_some()).count();
    assert_eq!((data.chains().closed.len(), asks), (4, 4), "the hole of each copy stands in its hatch");
}

pub(super) const PLATE: [f64; 4] = [0.0, 0.0, 100.0, 60.0];

#[test]
fn a_chain_in_an_undrawn_boundary_has_a_doubt_and_no_other_chain() {
    let fill = hatch("fill", "", &[rectangle(PLATE)]);
    let data = |more: String| sketch(&drawing(4, "", &(fill.clone() + &more)));
    let edge = undrawn((0.0, 0.0), (100.0, 60.0));
    assert_eq!(doubt(&data(circle("c", 50.0, 30.0, 8.0)), "c"), edge, "in it");
    assert_eq!(doubt(&data(circle("c", 0.0, 30.0, 8.0)), "c"), edge, "across it");
    assert_eq!(doubt(&data(circle("c", 8.0, 30.0, 8.0)), "c"), edge, "in it, and touching it");
    assert_eq!(doubt(&data(circle("c", 150.0, 30.0, 8.0)), "c"), None, "beside it");
    assert_eq!(doubt(&data(circle("c", 108.0, 30.0, 8.0)), "c"), None, "beside it, and touching it");
    assert_eq!(doubt(&data(circle("c", 50.0, 30.0, 90.0)), "c"), None, "round it");
    assert_eq!(doubt(&data(ring("c", [-10.0, 20.0, 110.0, 40.0])), "c"), edge, "two sides go through it");
}

/// The control: a section fill in a plate that is drawn, with its hole, gives no doubt. Its lines
/// can stand on another layer, in more pieces, and within the join tolerance.
#[test]
fn a_boundary_that_is_drawn_gives_no_doubt() {
    let round = "72\n2\n10\n50\n20\n30\n40\n8\n50\n0\n51\n360\n73\n1\n";
    let fill = hatch("fill", "", &[rectangle([0.0, 0.004, 100.0, 60.0]), edges(&[round])]);
    let pieces = "0\nLWPOLYLINE\n8\nouter\n90\n5\n70\n1\n10\n0\n20\n0\n10\n40\n20\n0\n10\n100\n20\n0\n10\n100\n20\n60\n10\n0\n20\n60\n";
    let data = sketch(&drawing(4, "", &(fill.clone() + pieces + &circle("holes", 50.0, 30.0, 8.0))));
    assert_eq!((doubt(&data, "outer"), doubt(&data, "holes")), (None, None));
    // A notch in the drawn plate is not in the boundary, so the boundary is not drawn.
    let notched = "0\nLWPOLYLINE\n8\nouter\n90\n8\n70\n1\n10\n0\n20\n0\n10\n40\n20\n0\n10\n40\n20\n5\n10\n45\n20\n5\n10\n45\n20\n0\n10\n100\n20\n0\n10\n100\n20\n60\n10\n0\n20\n60\n";
    let data = sketch(&drawing(4, "", &(fill + notched + &circle("holes", 50.0, 30.0, 8.0))));
    assert!(doubt(&data, "holes").is_some());
    // The box round a text in the fill is no outline.
    let text = hatch("fill", "", &[rectangle(PLATE), poly(8, &[(40.0, 20.0, 0.0), (60.0, 20.0, 0.0), (60.0, 40.0, 0.0), (40.0, 40.0, 0.0)])]);
    let data = sketch(&drawing(4, "", &(text + &ring("outer", PLATE) + &circle("holes", 50.0, 30.0, 8.0))));
    assert_eq!((doubt(&data, "outer"), doubt(&data, "holes")), (None, None));
}

#[test]
fn a_drawing_in_inches_has_its_boundary_in_millimetres() {
    let text = drawing(1, "", &(hatch("fill", "", &[rectangle([0.0, 0.0, 4.0, 2.0])]) + &circle("holes", 2.0, 1.0, 0.25)));
    let data = sketch(&text);
    assert_eq!(data.units().stated, Units::Known(Unit::Inches));
    let Some(HatchFault::Undrawn { lo, hi }) = doubt(&data, "holes") else { panic!("the hole stands in the hatch") };
    near(&[lo.x, lo.y, hi.x, hi.y], &[0.0, 0.0, 101.6, 50.8]);
}

#[test]
fn a_layer_move_and_a_split_keep_the_doubt() {
    let holes = circle("holes", 30.0, 30.0, 8.0) + &circle("holes", 70.0, 30.0, 8.0) + &circle("free", 150.0, 30.0, 8.0);
    let data = sketch(&drawing(4, "", &(hatch("fill", "", &[rectangle(PLATE)]) + &holes)));
    let moved = move_chains(&data, &[on(&data, "holes")], "cut").expect("moves").data;
    assert_eq!(doubt(&moved, "cut"), undrawn((0.0, 0.0), (100.0, 60.0)));
    let parts = split_parts(&data).expect("three parts");
    let asks: Vec<bool> = parts.iter().map(|p| p.hatch_doubt(p.chains().closed[0].id).is_some()).collect();
    assert_eq!(asks, [true, true, false], "the outline of the holes is not drawn");
    assert_eq!(parts[2].summary().hatches, [], "a part keeps the hatches that it needs");
}
