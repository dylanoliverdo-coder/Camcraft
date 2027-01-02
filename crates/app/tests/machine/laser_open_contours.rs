//! #9675, #9642: a Laser Profile reads the side of a picked ring from the drawing, so it asks while
//! a contour of the drawing is open. It has no side for one ring: the way out is the drawing. An
//! open contour that is picked by itself and that the ring holds is stated, and that ring is cut.
//! Gate map: covers app::operation (dxf_outline, laser_sketch).
//! Provenance: our own tests over our own made-up drawings.

#[path = "../common/open_contours.rs"]
mod open_contours;
#[path = "../common/dxf_layouts.rs"]
mod layouts;

use super::*;
use layouts::{faults, layouts, PART};
use open_contours::{beside_a_large_sheet, broken, good_with_lines, hatch_only, met_corners, mixed, stands, FRAME};

const ASKS: [&str; 5] = [
    "cannot determine inside vs outside automatically", "a contour that is not closed", "Close the gap in the drawing",
    "A laser profile has no side for one chain", FRAME,
];

fn refuses(tag: &str, made: Result<camcraft_app::cl::Toolpath, String>) {
    let why = made.err().unwrap_or_else(|| panic!("{tag}: the ring is cut"));
    for text in ASKS {
        assert!(why.contains(text), "{tag}: '{text}' is not in: {why}");
    }
}

#[test]
fn a_picked_ring_beside_an_open_contour_asks_and_the_closed_drawing_is_cut() {
    let jobs = broken().into_iter().chain(met_corners()).chain(good_with_lines()).chain([beside_a_large_sheet("sheet-900", 4.0, 30, 1000)]);
    for job in jobs {
        let (world, mut h) = doc_of(&job.open);
        refuses(job.tag, cut_picks(&world, &mut h, vec![layer("ring")]));
        let (world, mut h) = doc_of(&job.closed);
        // A hole is cut with its outline: the laser reads the side from the rings that it cuts.
        let picks = if job.hole { vec![layer("ring"), layer("window")] } else { vec![layer("ring")] };
        let p = cut_picks(&world, &mut h, picks).unwrap_or_else(|e| panic!("{}: {e}", job.tag));
        let [x, y, r] = job.ring;
        let (cx, cy) = (x + AT.0, y + AT.1);
        // The hole is the first cut. Half of the kerf of 0.2 mm stands on the waste side.
        let run = &cuts(&p)[0];
        let (near, far) = run.iter().map(|q| (q.0 - cx).hypot(q.1 - cy)).fold((f64::INFINITY, 0.0_f64), |(lo, hi), d| (lo.min(d), hi.max(d)));
        let right = if job.hole { (far - r + 0.1).abs() < 0.01 } else { (near - r - 0.1).abs() < 0.01 };
        assert!(right, "{}: a ring of radius {r} is cut from {near} to {far}", job.tag);
    }
}

/// The steps of a person who follows the texts, in a plate with holes and an island, with a line and
/// a closed frame (pre-read 8222097677 of #9707, finding 3). No step says to take the whole profile
/// or to pick the frame, which would cut each side wrong. The last step is the right cut.
#[test]
fn the_texts_lead_to_a_drawing_without_the_lines_and_without_the_frame() {
    let picks = || vec![layer("cut"), layer("holes"), layer("stays")];
    let made = |mark, frame| {
        let (world, mut h) = doc_of(&mixed(mark, frame));
        cut_picks(&world, &mut h, picks())
    };
    let of = |why: &str| {
        for text in ["take the whole profile", "Pick also each closed outline that", "per-chain", "Inside or Outside"] {
            assert!(!why.contains(text), "'{text}' is in: {why}");
        }
        assert!(why.contains(FRAME), "{why}");
    };
    // The whole drawing with the line, then the picks, then the drawing without the line.
    let (world, _) = doc_of(&mixed(true, true));
    let whole = GenerateOperation::new(&world, "Laser1").err().expect("a line in the drawing").to_string();
    of(&whole);
    assert!(whole.contains("inside a part without holes") && whole.contains("needs a drawing without the lines"), "{whole}");
    of(&made(true, true).expect_err("a line beside the holes"));
    let turned = made(false, true).expect_err("the frame turns the sides round");
    of(&turned);
    assert!(turned.contains("a hole in the drawing, but the picks make it an outline"), "{turned}");
    let p = made(false, false).expect("the drawing without the line and the frame");
    let at: Vec<_> = cuts(&p).concat().iter().map(|q| [q.0 - AT.0, q.1 - AT.1]).collect();
    let off = stands(&at, 0.15).map(|d| d.map(|d| (d * 10.0).round() / 10.0));
    assert_eq!(off, [Some(-0.1), Some(-0.1), Some(-0.1), Some(0.1), Some(0.1)]);
}

/// The way out of the texts, the drawing, in each layout: it posts, and no pierce, lead or cut comes to a
/// contour nearer than half of the kerf. The text names no other way out.
#[test]
fn the_way_out_of_a_laser_text_cuts_each_contour_right_and_posts() {
    for l in layouts() {
        let picks = || l.layers(&PART).into_iter().map(layer).collect::<Vec<_>>();
        for frames in 0..3 {
            let (world, mut h) = doc_of(&l.dxf(true, frames));
            refuses(l.tag, cut_picks(&world, &mut h, picks()));
        }
        let (world, mut h) = doc_of(&l.dxf(false, 0));
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 260.0, dy: 200.0, dz: 3.0 }, Location::default()).expect("stock"));
        let p = cut_picks(&world, &mut h, picks()).unwrap_or_else(|e| panic!("{}: {e}", l.tag));
        let back = |mut m: camcraft_app::cl::Move| {
            for q in [&mut m.from, &mut m.to] {
                (q.x, q.y) = (q.x - AT.0, q.y - AT.1);
            }
            if let Some(arc) = &mut m.arc {
                (arc.center.x, arc.center.y) = (arc.center.x - AT.0, arc.center.y - AT.1);
            }
            m
        };
        let moves: Vec<_> = p.moves.iter().copied().map(back).collect();
        assert_eq!(faults(&moves, &l.shapes, &PART, 0.1, 0.1), Vec::<String>::new(), "{}", l.tag);
        h.execute(&world, SelectPost::new(&world, PostRef::Named(POST.into())).expect("select the laser post"));
        posting::post_setup_unwritten(&world).unwrap_or_else(|e| panic!("{}: {e}", l.tag));
    }
}

/// Slits that are picked by themselves are stated runs. The outline holds them all, so it is cut.
/// A hole beside the slits does not hold them, so it asks.
#[test]
fn an_outline_that_holds_the_picked_slits_is_cut_and_a_hole_beside_them_asks() {
    let hole = square(18.0, 22.0).replace("cut", "holes");
    let (world, mut h) = dxf_doc(&(slits() + &hole));
    let with = |world: &World, name: &str| [open_runs(world), vec![layer(name)]].concat();
    let picks = with(&world, "cut");
    let p = cut_picks(&world, &mut h, picks).expect("the outline and the slits");
    assert_eq!((upright(&p).len(), cuts(&p).len()), (4, 5));
    let picks = with(&world, "holes");
    refuses("hole", cut_picks(&world, &mut h, picks));
    // One slit is not picked, so nothing states it.
    let mut picks = with(&world, "cut");
    picks.remove(0);
    refuses("slit", cut_picks(&world, &mut h, picks));
    // A line that crosses the outline is not held by it.
    let (world, mut h) = dxf_doc(&path_of(&[(30.0, 20.0), (50.0, 20.0)]));
    let picks = with(&world, "cut");
    refuses("across", cut_picks(&world, &mut h, picks));
}

/// #10168: the outline is only a HATCH, so the hole is the outermost ring. The whole profile asks
/// too. A laser has no side to state, so the text offers none. A fill in a drawn plate asks nothing.
#[test]
fn a_hole_in_an_outline_that_is_only_a_hatch_asks() {
    let job = hatch_only();
    for picks in [vec![layer("ring")], Vec::new()] {
        let make = |dxf: &str, picks: Vec<GeoSel>| {
            let (world, mut h) = doc_of(dxf);
            if picks.is_empty() {
                return GenerateOperation::new(&world, "Laser1").map(|made| { h.execute(&world, made); path(&world) }).map_err(|e| e.to_string());
            }
            cut_picks(&world, &mut h, picks)
        };
        let why = make(&job.open, picks.clone()).expect_err("asks");
        for text in ["cannot determine inside vs outside automatically", "a HATCH on layer 'fill'", "A laser profile has no side for one chain", FRAME] {
            assert!(why.contains(text), "'{text}' is not in: {why}");
        }
        assert!(!why.contains("Inside") && !why.contains("A side that you choose"), "{why}");
        let with_outline = if picks.is_empty() { picks } else { [picks, vec![layer("outer")]].concat() };
        let made = make(&job.closed, with_outline).expect("the plate with a fill");
        let [x, y, r] = job.ring;
        let far = cuts(&made)[0].iter().map(|q| (q.0 - x - AT.0).hypot(q.1 - y - AT.1)).fold(0.0, f64::max);
        assert!((far - r + 0.1).abs() < 0.01, "the kerf stands in the hole: {far}");
    }
}
