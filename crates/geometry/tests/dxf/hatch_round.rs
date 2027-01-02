//! #10168: fills that go round a hole and do not hold it, an outline through the same corners as the
//! boundary of a fill, and a boundary that costs too much to compare.
//! Provenance: our own made-up drawings in the public DXF HATCH group codes; the expected values are
//! worked by hand.

use super::hatch::{PLATE, circle, doubt, drawing, hatch, poly, rectangle, ring, sketch, undrawn};
use camcraft_geometry::geo2d::Point2;
use camcraft_geometry::sketch_edit::split_parts;
use camcraft_geometry::sketch_hatch::HatchFault;

fn fills(paths: &[String]) -> String {
    paths.iter().map(|p| hatch("fill", "", std::slice::from_ref(p))).collect()
}

fn goes_round([x, y, u, v]: [f64; 4]) -> Option<HatchFault> {
    Some(HatchFault::Round { lo: Point2::new(x, y), hi: Point2::new(u, v) })
}

/// The plate 100 x 60 round a hole of radius `r` at (50, 30): one path with a slit from the left
/// side to the hole, and two halves that meet on y = 30.
fn round_a_hole(r: f64) -> [Vec<String>; 2] {
    let (a, b) = (50.0 - r, 50.0 + r);
    let slit = [
        (0.0, 0.0, 0.0), (100.0, 0.0, 0.0), (100.0, 60.0, 0.0), (0.0, 60.0, 0.0), (0.0, 30.0, 0.0),
        (a, 30.0, -1.0), (b, 30.0, -1.0), (a, 30.0, 0.0), (0.0, 30.0, 0.0),
    ];
    let low = [(0.0, 0.0, 0.0), (100.0, 0.0, 0.0), (100.0, 30.0, 0.0), (b, 30.0, -1.0), (a, 30.0, 0.0), (0.0, 30.0, 0.0)];
    let high = [(0.0, 30.0, 0.0), (a, 30.0, -1.0), (b, 30.0, 0.0), (100.0, 30.0, 0.0), (100.0, 60.0, 0.0), (0.0, 60.0, 0.0)];
    [vec![poly(1, &slit)], vec![poly(1, &low), poly(1, &high)]]
}

/// Four tiles round the square 40..60 x 20..40.
fn tiles() -> Vec<String> {
    [[0.0, 0.0, 100.0, 20.0], [0.0, 40.0, 100.0, 60.0], [0.0, 20.0, 40.0, 40.0], [60.0, 20.0, 100.0, 40.0]].map(rectangle).to_vec()
}

const SQUARE: [f64; 4] = [40.0, 20.0, 60.0, 40.0];

#[test]
fn a_fill_that_goes_round_a_hole_gives_a_doubt() {
    let hole = circle("c", 50.0, 30.0, 8.0);
    let [slit, halves] = round_a_hole(8.0);
    for paths in [&slit, &halves] {
        let data = sketch(&drawing(4, "", &(fills(paths) + &hole)));
        assert_eq!(doubt(&data, "c"), goes_round(PLATE), "{} paths on the hole", paths.len());
    }
    // The paths of one HATCH, and a fill that keeps 0.5 mm away from the hole.
    let one = sketch(&drawing(4, "", &(hatch("fill", "", &halves) + &hole)));
    assert_eq!(doubt(&one, "c"), goes_round(PLATE));
    for paths in round_a_hole(8.5) {
        let data = sketch(&drawing(4, "", &(fills(&paths) + &hole)));
        assert_eq!(doubt(&data, "c"), goes_round(PLATE), "{} paths beside the hole", paths.len());
    }
    let tiled = sketch(&drawing(4, "", &(fills(&tiles()) + &ring("c", SQUARE))));
    assert_eq!(doubt(&tiled, "c"), goes_round(PLATE), "tiles");
}

/// An island in such a hole reads as a hole, so its role is not sure too. A part of a split drawing
/// keeps all the fills that the answer comes from.
#[test]
fn a_chain_in_such_a_hole_has_the_doubt_too_and_a_split_keeps_it() {
    let [_, halves] = round_a_hole(8.0);
    let more = circle("c", 50.0, 30.0, 8.0) + &circle("island", 50.0, 30.0, 4.0) + &circle("free", 300.0, 30.0, 8.0);
    let data = sketch(&drawing(4, "", &(fills(&halves) + &more)));
    assert_eq!((doubt(&data, "c"), doubt(&data, "island"), doubt(&data, "free")), (goes_round(PLATE), goes_round(PLATE), None));
    let parts = split_parts(&data).expect("two parts");
    assert_eq!((doubt(&parts[0], "c"), doubt(&parts[0], "island")), (goes_round(PLATE), goes_round(PLATE)));
    assert_eq!(doubt(&parts[1], "free"), None);
}

/// The control: the same fills in a plate that is drawn.
#[test]
fn a_fill_in_parts_in_a_drawn_plate_gives_no_doubt() {
    let hole = circle("c", 50.0, 30.0, 8.0) + &ring("outer", PLATE);
    for paths in round_a_hole(8.0) {
        let data = sketch(&drawing(4, "", &(fills(&paths) + &hole)));
        assert_eq!((doubt(&data, "c"), doubt(&data, "outer")), (None, None), "{} paths", paths.len());
    }
    // An island in the window of the plate: the fill is on the other side of the window.
    let window = ring("window", SQUARE) + &ring("outer", PLATE) + &circle("island", 50.0, 30.0, 3.0);
    let data = sketch(&drawing(4, "", &(fills(&tiles()) + &window)));
    assert_eq!(["window", "outer", "island"].map(|layer| doubt(&data, layer)), [None; 3]);
}

/// The plate is drawn and its window is only the edge of a fill in pieces. The contour in it reads as
/// a hole of the plate, and it is an island that stays. A fill that keeps 0.5 mm away from a hole
/// looks the same, as it does with a boundary path of its own for the window.
#[test]
fn an_island_in_a_window_that_only_a_fill_shows_gives_a_doubt() {
    let part = ring("outer", PLATE) + &circle("c", 50.0, 30.0, 4.0) + &circle("hole", 50.0, 30.0, 2.0);
    let own = vec![hatch("fill", "", &[rectangle(PLATE), poly(1, &[(42.0, 30.0, 1.0), (58.0, 30.0, 1.0)])])];
    let pieces = round_a_hole(8.0).into_iter().chain(round_a_hole(4.5)).chain([tiles()]).map(|paths| vec![fills(&paths)]);
    for (i, text) in pieces.chain([own]).enumerate() {
        let data = sketch(&drawing(4, "", &(text.concat() + &part)));
        let asks = ["outer", "c", "hole"].map(|layer| doubt(&data, layer).is_some());
        assert_eq!(asks, [false, true, true], "fill {i}");
    }
}

/// A part between two others. A fill on one side of it is not round it. Fills on two sides are,
/// if their outlines are not drawn.
#[test]
fn a_fill_in_another_part_gives_no_doubt() {
    let part = circle("c", 50.0, 30.0, 8.0);
    let halves = |x: f64| [rectangle([x, 0.0, x + 40.0, 30.0]), rectangle([x, 30.0, x + 40.0, 60.0])];
    let (left, right) = (fills(&halves(0.0)), fills(&halves(60.0)));
    let drawn = ring("left", [0.0, 0.0, 40.0, 60.0]) + &ring("right", [60.0, 0.0, 100.0, 60.0]);
    let of = |more: String| doubt(&sketch(&drawing(4, "", &(more + &part))), "c");
    assert_eq!(of(left.clone()), None, "one side");
    assert_eq!(of(left.clone() + &right + &drawn), None, "two sides, both parts are drawn");
    assert_eq!(of(left + &right), goes_round(PLATE), "two sides, no part is drawn");
}

/// The drawn loop and the boundary go through the same four corners in another order. The hole is
/// in the boundary, and not in the loop.
#[test]
fn an_outline_through_the_same_corners_does_not_draw_the_boundary() {
    let fill = hatch("fill", "", &[poly(1, &[(0.0, 0.0, 0.0), (50.0, 30.0, 0.0), (100.0, 0.0, 0.0), (0.0, 100.0, 0.0)])]);
    let drawn = "0\nLWPOLYLINE\n8\nouter\n90\n4\n70\n1\n10\n0\n20\n0\n10\n100\n20\n0\n10\n50\n20\n30\n10\n0\n20\n100\n";
    let data = sketch(&drawing(4, "", &(fill + drawn + &circle("c", 40.0, 50.0, 3.0))));
    assert_eq!(doubt(&data, "c"), undrawn((0.0, 0.0), (100.0, 100.0)));
}

/// The top of this fill crosses the bottom of the ring at each of its vertices, and is never deeper
/// than the join tolerance in it. Where the crossings are close, no part between them can be deep.
/// Where they are not, the comparison goes past its limit and says so.
#[test]
fn a_boundary_with_very_many_crossings_ends_with_an_answer() {
    for (length, answer) in [(100.0, None), (20_000.0, Some(HatchFault::TooComplex))] {
        let n = 50_000;
        let top = (0..=n).map(|i| (length * f64::from(i) / f64::from(n), if i % 2 == 0 { 0.004 } else { -0.004 }, 0.0));
        let all: Vec<_> = top.chain([(length, -50.0, 0.0), (0.0, -50.0, 0.0)]).collect();
        let data = sketch(&drawing(4, "", &(hatch("fill", "", &[poly(1, &all)]) + &ring("c", [0.0, 0.0, length, 50.0]))));
        assert_eq!(doubt(&data, "c"), answer, "{length} mm");
    }
}

/// Many hatches. Each fill of a drawn plate costs little, so 400 plates with their fills ask nothing.
/// Very many tiles that no outline draws, with many holes, go past the limit: then each hole asks.
#[test]
fn many_hatches_end_with_an_answer() {
    let plate = |i: i32| {
        let (x, y) = (f64::from(i % 20) * 30.0, f64::from(i / 20) * 30.0);
        let around = [x, y, x + 20.0, y + 20.0];
        let hole = poly(1, &[(x + 6.0, y + 10.0, 1.0), (x + 14.0, y + 10.0, 1.0)]);
        hatch("fill", "", &[rectangle(around), hole]) + &ring("outer", around) + &circle("c", x + 10.0, y + 10.0, 4.0)
    };
    let data = sketch(&drawing(4, "", &(0..400).map(plate).collect::<String>()));
    assert_eq!(data.chains().closed.len(), 800);
    assert!(data.chains().closed.iter().all(|c| data.hatch_doubt(c.id).is_none()));

    let tile = |i: i32| {
        let (x, y) = (f64::from(i % 200), f64::from(i / 200));
        rectangle([x, y, x + 1.0, y + 1.0])
    };
    // Each hole is smaller than a tile, and stands across the corner of four of them.
    let holes: String = (0..60).map(|i| circle("c", 10.0 + 3.0 * f64::from(i), 100.0, 0.3)).collect();
    let data = sketch(&drawing(4, "", &(hatch("fill", "", &(0..40_000).map(tile).collect::<Vec<_>>()) + &holes)));
    assert_eq!(data.chains().closed.len(), 60);
    assert!(data.chains().closed.iter().all(|c| data.hatch_doubt(c.id).is_some()));
    // Between the tiles nothing holds a hole, and only the look round them can tell.
    let grid = |i: i32| {
        let (x, y) = (3.0 * f64::from(i % 200), 3.0 * f64::from(i / 200));
        rectangle([x, y, x + 2.0, y + 2.0])
    };
    let holes: String = (0..60).map(|i| circle("c", 2.5 + 3.0 * f64::from(i), 302.5, 0.3)).collect();
    let data = sketch(&drawing(4, "", &(hatch("fill", "", &(0..40_000).map(grid).collect::<Vec<_>>()) + &holes)));
    let complex = |id| matches!(data.hatch_doubt(id).map(|d| d.why), Some(HatchFault::TooComplex));
    assert!(data.chains().closed.iter().all(|c| complex(c.id)));
}
