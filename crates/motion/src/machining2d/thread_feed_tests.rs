//! Pins for the feed of the thread mill's teeth (#9391): the stated feed is the feed of the tooth in the wall, on the helix and on the arcs into it and out of it.
//!
//! Provenance: plane kinematics of a tool that moves on a circle without a
//! turn of its own path frame: a point of the tool's rim on the line through
//! the circle's centre goes as much faster than the tool centre as it stands
//! farther from that centre. The feed of the edge is the handbook statement
//! that [`super::thread_mill`] cites. Every expected number is worked by hand;
//! the checks are our own.

use crate::cl::{Move, ThreadHand};
use crate::geo2d::Point2;

use super::thread_mill::{thread_mill, ThreadHole, ThreadParams};
use super::thread_passes::ThreadPasses;

const FEED: f64 = 400.0;
const AT: Point2 = Point2 { x: 10.0, y: 20.0 };

/// One thread of pitch 1.25 on a wall of `radius`.
fn thread(external: bool, radius: f64, mill: f64, rows: u32) -> ThreadParams {
    ThreadParams {
        through_run: None,
        holes: vec![ThreadHole { xy: AT, radius, top_z: 0.0, floor_z: -8.0, stepped: false, through: false }],
        pitch: 1.25,
        form: Default::default(),
        tool_diameter: mill,
        rows,
        infeed: 0.3,
        external,
        hand: ThreadHand::Right,
        climb: true,
        passes: ThreadPasses::default(),
        clearance_z: 30.0,
        r_z: None,
        retract_z: None,
        feed: FEED,
        plunge_feed: 120.0,
    }
}

/// The arcs that cut: `(on the helix, speed of the tooth in the wall)`. The
/// tooth is read where the arc meets the helix, on the line from the thread's
/// axis through the tool centre: outside the centre in a hole, inside it
/// beside a boss.
fn tooth_speeds(p: &ThreadParams) -> Vec<(bool, f64)> {
    let r = 0.5 * p.tool_diameter;
    let path = thread_mill(p).expect("a valid thread");
    let about_axis = |m: &Move| m.arc.is_some_and(|a| (a.center.x - AT.x).hypot(a.center.y - AT.y) < 1e-6);
    let climbs = |m: &Move| (m.to.z - m.from.z).abs() > 1e-9;
    let mut out = Vec::new();
    for (i, m) in path.moves.iter().enumerate() {
        // The level arc between two starts of a boss is in air.
        let Some(arc) = m.arc.filter(|_| climbs(m)) else { continue };
        let helix = about_axis(m);
        let joins = path.moves.get(i + 1).is_some_and(|n| about_axis(n) && climbs(n));
        let at = if helix || !joins { m.from } else { m.to };
        let (dx, dy) = (at.x - AT.x, at.y - AT.y);
        let rho = dx.hypot(dy);
        let wall = (if p.external { rho - r } else { rho + r }) / rho;
        let tooth = (AT.x + dx * wall, AT.y + dy * wall);
        let far = |x: f64, y: f64| (x - arc.center.x).hypot(y - arc.center.y);
        out.push((helix, m.feed.expect("a feed") * far(tooth.0, tooth.1) / far(at.x, at.y)));
    }
    out
}

/// The rows of the report: the tooth went 1.84, 3.86, 5.09 and 3.08 times
/// the stated feed on the arcs.
#[test]
fn the_tooth_keeps_the_stated_feed_on_the_arcs_in_and_out() {
    for (external, radius, mill) in [(false, 3.4, 6.0), (true, 4.0, 6.0), (true, 4.0, 10.0), (true, 10.0, 10.0)] {
        let speeds = tooth_speeds(&thread(external, radius, mill, 1));
        let arcs: Vec<f64> = speeds.iter().filter(|s| !s.0).map(|s| s.1).collect();
        assert!(!arcs.is_empty() && arcs.len().is_multiple_of(2), "each pass has an arc in and an arc out: {}", arcs.len());
        for v in &arcs {
            assert!((v - FEED).abs() < 0.02, "external {external}, wall {radius}, mill {mill}: the tooth goes {v} on an arc");
        }
    }
}

/// Each hand, orbit, row count, start count and pass control: no arc of the
/// path moves the tooth faster than stated, and none starves it.
#[test]
fn no_thread_moves_its_tooth_faster_than_stated() {
    let mut read = 0;
    for (external, radius, mill) in [(false, 3.4, 6.0), (false, 12.0, 8.0), (true, 6.0, 6.0), (true, 15.0, 12.0)] {
        for hand in ThreadHand::ALL {
            for (climb, rows, starts) in [(true, 1, 1), (false, 1, 1), (true, 4, 1), (true, 1, 2), (false, 1, 3)] {
                let passes = ThreadPasses { starts, spring: 1, finish: 0.05, ..ThreadPasses::default() };
                let p = ThreadParams { hand, climb, passes, ..thread(external, radius, mill, rows) };
                for (helix, v) in tooth_speeds(&p) {
                    read += 1;
                    assert!((v - FEED).abs() < 0.02, "external {external}, wall {radius}, {hand:?}, climb {climb}, rows {rows}, starts {starts}, helix {helix}: {v}");
                }
            }
        }
    }
    assert!(read > 1000, "the grid reads arcs: {read}");
}

/// The programmed words, worked by hand. Beside a boss the arc has the mill's
/// own radius and the tooth stands two radii from its centre: half the feed.
/// In a hole of 3.4 mm the last pass of a 6 mm mill has its centre circle at
/// 3.4 - 3 + 0.5413 x 1.25 mm, and the arc has half that radius.
#[test]
fn the_arcs_have_a_feed_of_their_own() {
    let arcs = |p: &ThreadParams| -> Vec<f64> {
        let moves = thread_mill(p).expect("a valid thread").moves;
        let off = |m: &&Move| m.arc.is_some_and(|a| (a.center.x - AT.x).hypot(a.center.y - AT.y) > 1e-6);
        moves.iter().filter(off).filter_map(|m| m.feed).collect()
    };
    assert!(arcs(&thread(true, 4.0, 6.0, 1)).iter().all(|f| *f == 200.0));
    let rho = 3.4 - 3.0 + super::THREAD_DEPTH_PER_PITCH * 1.25;
    let last = arcs(&thread(false, 3.4, 6.0, 1)).last().copied().expect("an arc out");
    assert!((last - FEED * rho / (rho + 6.0)).abs() < 1e-3, "{last}");
}
