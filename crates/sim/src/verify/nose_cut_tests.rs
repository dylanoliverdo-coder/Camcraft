//! Tests of the spindle nose against the stock (#10179); our own shapes. The block, the channel and the two tools are those of the
//! issue, and each depth is read a second time from the numbers of the shape.

use super::*;
use crate::cl::ArcPlane;
use crate::geo2d::Point2;
use crate::geometry::cube;
use crate::stock_sim::simulate;
use crate::tools::ToolGeom;

const NOSE_R: f64 = 45.0;
const TOP: f64 = 100.0;

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

/// The end mill of the issue: 70 mm from the tip to the nose, and `more`.
fn mill(more: f64) -> Cutter {
    Cutter::flat(&ToolGeom { radius: 5.0, nose_radius: 0.0, flute_len: 25.0, shank_radius: 5.0, shank_len: 15.0 + more, holder_radius: 15.0, holder_len: 30.0 })
}

fn nose(more: f64) -> Nose {
    Nose::on(&mill(more), NOSE_R, 0.01)
}

const OWN: OwnCut = OwnCut { radius: 5.0, ball: false, cone: None, corner: None, lift: 0.0 };

/// The block of the issue, 100 x 120 x 100.
fn block(cell: f64) -> Dexel {
    Dexel::from_facets(&cube(p(-50.0, -60.0, 0.0), p(50.0, 60.0, TOP)).facets, cell).expect("a block")
}

/// The block with a channel along Y of half width `half` down to `floor`.
fn channel(half: f64, floor: f64, cell: f64) -> Dexel {
    let mut dex = block(cell);
    let moves = [feed(p(0.0, -200.0, floor), p(0.0, 200.0, floor))];
    simulate(&mut dex, &[SimOp { moves: &moves, radius: half, ball: false, cone: None, corner: None }]).expect("the channel");
    dex
}

fn feed(a: Point3, b: Point3) -> Move {
    Move::new(MoveKind::Feed, a, b, None)
}

fn rapid(a: Point3, b: Point3) -> Move {
    Move::new(MoveKind::Rapid, a, b, None)
}

/// The second slot of the issue at `z`, with its way in and out `end` mm from the middle.
fn slot_from(end: f64, z: f64) -> Toolpath {
    let (a, b) = (p(0.0, -end, z), p(0.0, end, z));
    Toolpath::new(vec![rapid(p(0.0, -end, 120.0), a), feed(a, b), rapid(b, p(0.0, end, 120.0))])
}

/// The nose is beside the block at the two ends.
fn slot(z: f64) -> Toolpath {
    slot_from(110.0, z)
}

fn read(nose: Nose, path: &Toolpath, stock: &Dexel) -> NoseRead {
    nose.read(path, Some(&OWN), stock).expect("a read")
}

#[test]
fn the_nose_of_the_issue_goes_22_mm_into_the_walls() {
    let NoseRead::Meets(hit) = read(nose(0.0), &slot(8.0), &channel(30.0, 10.0, 0.6)) else { panic!("a hit") };
    assert_eq!(hit.at, 1, "the cut, and not the way in beside the block");
    assert!((hit.deep - 22.0).abs() < 1e-6, "{hit:?}");
    // The way in 20 mm from the block is under the nose too: a rapid is read as a cut is.
    assert!(matches!(read(nose(0.0), &slot_from(80.0, 8.0), &channel(30.0, 10.0, 0.6)), NoseRead::Meets(h) if h.at == 0 && (h.deep - 22.0).abs() < 1e-6));
}

#[test]
fn a_long_tool_a_wide_channel_and_no_channel_ahead() {
    let path = slot(8.0);
    assert_eq!(read(nose(22.0), &path, &channel(30.0, 10.0, 0.6)), NoseRead::Clear, "the nose is on the top");
    assert!(matches!(read(nose(21.9), &path, &channel(30.0, 10.0, 0.6)), NoseRead::Meets(h) if (h.deep - 0.1).abs() < 1e-6));
    assert_eq!(read(nose(0.0), &path, &channel(46.0, 10.0, 0.6)), NoseRead::Clear, "1 mm of air on each side");
    assert!(matches!(read(nose(0.0), &path, &channel(44.0, 10.0, 0.6)), NoseRead::Meets(_)), "1 mm in each wall");
}

/// A wall closer to the nose than a cell can tell is never clear, and a finer cell tells it.
#[test]
fn a_wall_in_the_cell_is_near() {
    let path = slot(8.0);
    let mut seen = [false; 2];
    for k in 1..40 {
        let gap = 0.05 * f64::from(k);
        for (i, cell) in [1.0, 0.1].into_iter().enumerate() {
            match read(nose(0.0), &path, &channel(NOSE_R + gap, 10.0, cell)) {
                NoseRead::Meets(_) => panic!("{gap} mm of air is no hit, cell {cell}"),
                NoseRead::Near(_) => seen[i] = true,
                NoseRead::Clear => assert!(gap > 0.0),
            }
        }
        let stock = channel(NOSE_R - gap, 10.0, 0.1);
        assert_ne!(read(nose(0.0), &path, &stock), NoseRead::Clear, "{gap} mm in the wall");
    }
    assert!(seen[0], "a coarse cell cannot tell");
    assert_eq!(read(nose(0.0), &path, &channel(NOSE_R + 0.2, 10.0, 0.1)), NoseRead::Clear);
}

/// The path that clears a floor makes room for its nose. Beside the edge of the block the nose is over nothing.
#[test]
fn the_own_cuts_and_the_edge_make_room() {
    let z = 25.0;
    // Rows along Y from outside of the block to X 50, at most 4 mm apart, in levels of 5 mm: the nose is never under the top.
    let mut moves = Vec::new();
    let level = |z: f64, moves: &mut Vec<Move>| {
        for k in 0..=30 {
            let x = -60.0 + 4.0 * f64::from(k);
            moves.push(rapid(p(x, -70.0, 150.0), p(x, -70.0, z)));
            moves.push(feed(p(x, -70.0, z), p(x, 70.0, z)));
            moves.push(rapid(p(x, 70.0, z), p(x, 70.0, 150.0)));
        }
    };
    level(35.0, &mut moves);
    level(z, &mut moves);
    let path = Toolpath::new(moves);
    assert_eq!(read(nose(0.0), &path, &block(0.6)), NoseRead::Clear);
    // The deep level alone has the block round it.
    let deep = Toolpath::new(path.moves.iter().skip(93).copied().collect());
    assert!(matches!(read(nose(0.0), &deep, &block(0.6)), NoseRead::Meets(_)));
    // The path is no cutter here: nothing goes away.
    assert!(matches!(nose(0.0).read(&path, None, &block(0.6)), Some(NoseRead::Meets(_))));

    let beside = |x: f64| Toolpath::new(vec![feed(p(x, -80.0, 8.0), p(x, 80.0, 8.0))]);
    assert_eq!(read(nose(0.0), &beside(96.0), &block(0.6)), NoseRead::Clear);
    assert!(matches!(read(nose(0.0), &beside(94.0), &block(0.6)), NoseRead::Meets(_)));
}

/// A closed pocket, a drilled hole, a helix and an arc in a vertical plane.
#[test]
fn each_shape_of_a_move_is_read() {
    let deep = |path: &Toolpath, stock: &Dexel| match read(nose(0.0), path, stock) {
        NoseRead::Meets(hit) => hit.deep,
        other => panic!("{other:?}"),
    };
    let hole = Toolpath::new(vec![rapid(p(0.0, 0.0, 120.0), p(0.0, 0.0, 102.0)), feed(p(0.0, 0.0, 102.0), p(0.0, 0.0, 20.0))]);
    assert!((deep(&hole, &block(0.6)) - 10.0).abs() < 1e-6);
    let round = |z0: f64, z1: f64| {
        let run = Move::new(MoveKind::Feed, p(10.0, 0.0, z0), p(-10.0, 0.0, z1), None);
        Toolpath::new(vec![run.with_arc(Point2::new(0.0, 0.0), true)])
    };
    assert!((deep(&round(40.0, 20.0), &channel(30.0, 0.0, 0.6)) - 10.0).abs() < 0.5);
    assert_eq!(read(nose(0.0), &round(40.0, 30.0), &channel(30.0, 0.0, 0.6)), NoseRead::Clear);
    // The two ends are over the stock, and the middle of the arc is 20 mm under them.
    let dip = [true, false].map(|ccw| {
        let run = Move::new(MoveKind::Feed, p(-20.0, 0.0, 40.0), p(20.0, 0.0, 40.0), None);
        Toolpath::new(vec![run.with_arc_in(Point2::new(0.0, 40.0), ccw, ArcPlane::Xz)])
    });
    let low = |path: &Toolpath| path.moves[0].segments3(1e-3).iter().map(|(a, _)| a.z).fold(f64::INFINITY, f64::min);
    let dip = dip.iter().find(|path| low(path) < 25.0).expect("fixture: one of the two goes down");
    assert!(nose(0.0).goes_under(dip, TOP));
    assert!((deep(dip, &channel(30.0, 0.0, 0.6)) - 10.0).abs() < 0.5);
}

#[test]
fn what_cannot_be_read_is_not_clear() {
    let stock = channel(30.0, 10.0, 0.6);
    let mut leans = slot(8.0);
    leans.moves[1].axis = Some([0.0, 0.5, 0.75_f64.sqrt()]);
    assert_eq!(nose(0.0).read(&leans, Some(&OWN), &stock), None);
    let mut lost = slot(8.0);
    lost.moves[1].to.x = f64::NAN;
    assert_eq!(nose(0.0).read(&lost, Some(&OWN), &stock), None);
    lost.moves[1].to = p(0.0, 80.0, f64::NAN);
    assert!(nose(0.0).goes_under(&lost, TOP));
    assert_eq!(nose(0.0).read(&slot(8.0), Some(&OwnCut { radius: f64::NAN, ..OWN }), &stock), None);
    assert_eq!(Nose { radius: f64::INFINITY, ..nose(0.0) }.read(&slot(8.0), None, &stock), None);
}

/// The stock can be larger than its field by the size under 0.
#[test]
fn an_allowance_under_0_makes_the_nose_larger() {
    let stock = channel(30.0, 10.0, 0.6);
    let with = |allow: f64, more: f64| Nose::on(&mill(more), NOSE_R, allow).read(&slot(8.0), Some(&OWN), &stock);
    assert_eq!(with(0.0, 22.0), Some(NoseRead::Clear));
    assert!(matches!(with(-0.5, 22.4), Some(NoseRead::Meets(_))));
    assert_eq!(with(-0.5, 22.5), Some(NoseRead::Clear));
}

/// A first feed that goes up starts under the top, and its end is over it.
#[test]
fn the_start_of_a_first_feed_counts() {
    let up = |kind| Toolpath::new(vec![Move::new(kind, p(0.0, 0.0, 8.0), p(0.0, 0.0, 120.0), None)]);
    assert!(nose(0.0).goes_under(&up(MoveKind::Feed), TOP));
    assert!(matches!(read(nose(0.0), &up(MoveKind::Feed), &channel(30.0, 8.0, 0.6)), NoseRead::Meets(h) if h.at == 0));
    assert!(!nose(0.0).goes_under(&up(MoveKind::Rapid), TOP), "where a first rapid comes from is not known");
}

/// Where a first rapid comes from is not known to the path. A start that is written down in the wall is no hit, and the end is read.
#[test]
fn a_first_rapid_is_read_at_its_end_only() {
    let stock = channel(30.0, 10.0, 0.5);
    let low = p(-40.0, 0.0, 12.0);
    let from_low = |z: f64| Toolpath::new(vec![rapid(low, p(0.0, 0.0, z))]);
    assert_eq!(read(nose(0.0), &from_low(110.0), &stock), NoseRead::Clear);
    assert!(nose(0.0).surely_clear(&from_low(110.0), Some(&OWN), &stock) && !nose(0.0).goes_under(&from_low(110.0), TOP));
    assert!(matches!(read(nose(0.0), &from_low(12.0), &stock), NoseRead::Meets(_)), "its end is in the channel");
    let second = Toolpath::new(vec![rapid(low, low), rapid(low, p(0.0, 0.0, 110.0))]);
    assert!(matches!(read(nose(0.0), &second, &stock), NoseRead::Meets(_)), "a later one is read from its start");
}

/// The job of the review: a rib 8 wide stands in the way of a cutter 10 wide with no shank and no holder. The nose is over the rib
/// before the cutter is, also where the two ends of the move are past the block.
#[test]
fn a_rib_ahead_of_the_cutter_is_met() {
    let facets: Vec<_> = [(p(-50.0, -60.0, 0.0), p(50.0, 60.0, 10.0)), (p(-4.0, -60.0, 0.0), p(4.0, 60.0, TOP))].iter().flat_map(|(a, b)| cube(*a, *b).facets.to_vec()).collect();
    let (centre, cover) = (Dexel::from_facets(&facets, 0.6).expect("a field"), Dexel::covering(&facets, 0.6).expect("a field"));
    for end in [120.0, 110.0, 80.0] {
        let path = slot_from(end, 12.0);
        assert!(matches!(read(nose(0.0), &path, &centre), NoseRead::Meets(h) if (h.deep - 18.0).abs() < 1e-6), "{end}");
        assert!(!nose(0.0).surely_clear(&path, Some(&OWN), &cover));
        // 18 mm more keeps the nose over the rib. So does a cutter that comes down on the rib from over it.
        assert_eq!(read(nose(18.0), &path, &centre), NoseRead::Clear);
        assert!(nose(18.0).surely_clear(&path, Some(&OWN), &cover));
    }
    // Down through the rib in levels, each one with the nose over what the last one left.
    let levels = [60.0, 35.0, 12.0].into_iter().flat_map(|z| [rapid(p(0.0, -120.0, 120.0), p(0.0, -120.0, z)), feed(p(0.0, -120.0, z), p(0.0, 120.0, z)), rapid(p(0.0, 120.0, z), p(0.0, 120.0, 120.0))]);
    let path = Toolpath::new(levels.collect());
    assert_eq!(read(nose(0.0), &path, &centre), NoseRead::Clear);
    assert!(nose(0.0).surely_clear(&path, Some(&OWN), &cover));
}

/// A small stream of numbers from 0 to 1.
struct Dice(u64);

impl Dice {
    fn from(&mut self, lo: f64, hi: f64) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        lo + (hi - lo) * ((self.0 >> 11) as f64 / (1u64 << 53) as f64)
    }
}

/// How deep the nose goes into some ribs, by small steps in time over points of the ribs. It shares no code with the read.
fn walk(path: &Toolpath, ribs: &[[f64; 5]], foot: f64) -> f64 {
    let mut points: Vec<[f64; 3]> = Vec::new();
    for [x0, x1, y0, y1, top] in ribs {
        for (i, j) in (0..=6).flat_map(|i| (0..=12).map(move |j| (f64::from(i) / 6.0, f64::from(j) / 12.0))) {
            points.push([x0 + i * (x1 - x0), y0 + j * (y1 - y0), *top]);
        }
    }
    let mut deep = f64::NEG_INFINITY;
    for m in &path.moves {
        for (a, b) in m.segments3(0.01) {
            let long = (b.x - a.x).hypot(b.y - a.y).hypot(b.z - a.z);
            let n = (long / 0.5).ceil().max(1.0);
            for k in 0..=n as usize {
                let t = k as f64 / n;
                let tip = [a.x + t * (b.x - a.x), a.y + t * (b.y - a.y), a.z + t * (b.z - a.z)];
                for q in &mut points {
                    let off = (q[0] - tip[0]).hypot(q[1] - tip[1]);
                    // The steel of the cutter is there first.
                    if off < 5.0 && m.kind != MoveKind::Rapid {
                        q[2] = q[2].min(tip[2]);
                    }
                    if off < NOSE_R {
                        deep = deep.max(q[2] - tip[2] - foot);
                    }
                }
            }
        }
    }
    deep
}

/// Each kind of move with an upright tool over ribs that stand anywhere: level and sloped feeds, rapids, plunges, arcs, helices and arcs
/// in the vertical planes, in one path. A nose that a walk finds in a rib is never clear, and one that is far from each rib is.
#[test]
fn a_nose_in_a_rib_is_never_clear_on_each_kind_of_move() {
    let mut dice = Dice(0x2545_f491_4f6c_dd1d);
    let (mut hits, mut clear) = (0, 0);
    let mut kinds = [0; 6];
    for case in 0..260 {
        let ribs: Vec<[f64; 5]> = (0..1 + case % 3).map(|_| {
            let (x, y) = (dice.from(-70.0, 70.0), dice.from(-70.0, 70.0));
            [x, x + dice.from(1.0, 12.0), y, y + dice.from(1.0, 60.0), dice.from(60.0, 100.0)]
        }).collect();
        let facets: Vec<_> = ribs.iter().flat_map(|[x0, x1, y0, y1, z]| cube(p(*x0, *y0, 0.0), p(*x1, *y1, *z)).facets.to_vec()).collect();
        let (centre, cover) = (Dexel::from_facets(&facets, 0.5).expect("a field"), Dexel::covering(&facets, 0.5).expect("a field"));
        let mut at = p(dice.from(-90.0, 90.0), dice.from(-90.0, 90.0), 101.0);
        let mut moves = vec![rapid(p(0.0, 0.0, 200.0), at)];
        let mut used = [false; 6];
        for _ in 0..4 {
            let kind = dice.from(0.0, 6.0) as usize;
            used[kind] = true;
            let to = p(dice.from(-90.0, 90.0), dice.from(-90.0, 90.0), dice.from(8.0, 60.0));
            let middle = |a: (f64, f64), b: (f64, f64)| Point2::new(0.5 * (a.0 + b.0), 0.5 * (a.1 + b.1));
            let m = match kind {
                0 => feed(at, p(to.x, to.y, at.z)),
                1 => feed(at, to),
                2 => rapid(at, to),
                3 => feed(at, p(at.x, at.y, to.z)),
                4 => feed(at, to).with_arc(middle((at.x, at.y), (to.x, to.y)), case % 2 == 0),
                // Down and up again in the XZ plane, 15 mm under its ends.
                _ => feed(at, p(at.x + 30.0, at.y, at.z)).with_arc_in(Point2::new(at.x + 15.0, at.z), case % 2 == 0, ArcPlane::Xz),
            };
            at = m.to;
            moves.push(m);
        }
        let path = Toolpath::new(moves);
        let deep = walk(&path, &ribs, 70.0);
        let (seen, sure) = (read(nose(0.0), &path, &centre), nose(0.0).surely_clear(&path, Some(&OWN), &cover));
        assert!(!sure || seen == NoseRead::Clear, "case {case}: a proof against a hit: {seen:?}");
        if deep > 0.05 {
            hits += 1;
            assert!(!sure && seen != NoseRead::Clear, "case {case}: {deep} deep, {seen:?}: {path:?} {ribs:?}");
        } else if sure {
            clear += 1;
            (0..6).filter(|k| used[*k]).for_each(|k| kinds[k] += 1);
        }
    }
    assert!(hits > 50 && clear > 100 && kinds.iter().all(|n| *n > 5), "{hits} hits, {clear} clear, {kinds:?}");
}
