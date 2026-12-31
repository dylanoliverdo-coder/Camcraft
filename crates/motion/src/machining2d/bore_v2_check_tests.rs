//! Unit tests of the proofs of the V2 Bore (#4889) on hand-changed moves: each
//! claim goes red on a path that breaks it.
//! Provenance: our own tests.

use super::check::{Facts, joined, judge};
use super::tests::{HELICAL, band, params, plan};
use super::*;
use crate::cl::{ArcMove, Move};

/// The facts of the seeded hole; `edit` changes them.
fn judged(moves: Vec<Move>, edit: impl Fn(&mut Facts<'_>)) -> Result<(), String> {
    let flute = band("flute", 0.0, 22.0, 5.0);
    let shank = band("shank", 22.0, 62.0, 5.0);
    let bands = [(&flute, 20.0), (&shank, 20.0)];
    let mut f = Facts { at: Point2::new(4.0, -7.0), rc: 3.0, r: 5.0, stands: 20.0, tip: -1.0, clearance: 40.0, pitch: 1.0, steepest: 15.0, circles: 1, feed: 1200.0, climb: true, open: 0.0, centre: true, bands: &bands };
    edit(&mut f);
    judge(&Toolpath::new(moves), &f)
}

fn good() -> Vec<Move> {
    plan(&params(HELICAL)).expect("planned").moves
}

/// The moves with `edit` at the ends too, so that the path stays chained.
fn moved(m: &mut [Move], k: usize, to: Point3) {
    m[k].to = to;
    if let Some(n) = m.get_mut(k + 1) {
        n.from = to;
    }
}

#[test]
fn each_claim_of_the_helix_goes_red_on_its_own_fault() {
    let good = good();
    assert_eq!(judged(good.clone(), |_| ()), Ok(()));
    // The way in, 43 half turns, the circle, the way off, and a rapid at each end.
    assert_eq!(good.len(), 1 + 1 + 43 + 2 + 1 + 1);
    let (helix, circle, off) = (2, 45, 47);
    let red = |why: &str, words: &str, edit: &dyn Fn(&mut Vec<Move>)| {
        let mut m = good.clone();
        edit(&mut m);
        let e = judged(m, |_| ()).expect_err(why);
        assert!(e.contains(words), "{why}: {e}");
    };
    red("a gap", "one path", &|m| m.retain(|n| *n != good[9]));
    red("no lift", "clearance plane", &|m| m.truncate(good.len() - 1));
    red("a lift over the clearance plane", "over the clearance plane", &|m| {
        let at = m[1].from;
        let up = Point3::new(at.x, at.y, 41.7);
        m.splice(1..1, [Move::new(MoveKind::Rapid, at, up, None), Move::new(MoveKind::Rapid, up, at, None)]);
    });
    red("a wrong feed", "wrong feed", &|m| m[9].feed = Some(300.0));
    red("a chord", "straight cut", &|m| m[9].arc = None);
    red("the wrong hand", "wrong way round", &|m| m[9].arc = m[9].arc.map(|a| ArcMove { ccw: false, ..a }));
    red("0.01 over the wall", "over the wall", &|m| {
        let q = m[9].to;
        moved(m, 9, Point3::new(q.x + 0.01 * (q.x - 4.0).signum(), q.y, q.z));
    });
    red("0.01 off the wall", "not the one helix", &|m| {
        let q = m[9].to;
        moved(m, 9, Point3::new(q.x - 0.01 * (q.x - 4.0).signum(), q.y, q.z));
    });
    red("a turn that is too deep", "for each turn", &|m| {
        let q = m[9].to;
        moved(m, 9, Point3::new(q.x, q.y, q.z - 0.01));
    });
    red("a flat turn in the helix", "no circle at the bottom", &|m| {
        let q = m[9].to;
        let z = m[9].from.z;
        moved(m, 9, Point3::new(q.x, q.y, z));
    });
    red("a cut upwards", "upwards", &|m| {
        let q = m[9].to;
        let z = m[9].from.z + 0.1;
        moved(m, 9, Point3::new(q.x, q.y, z));
    });
    // Without a half circle the rest of the path is on the other side of the axis.
    red("half a circle", "0.500 circles", &|m| {
        m.remove(circle);
        let over = |q: Point3| Point3::new(8.0 - q.x, q.y, q.z);
        for n in &mut m[circle..] {
            (n.from, n.to) = (over(n.from), over(n.to));
            n.arc = n.arc.map(|a| ArcMove { center: Point2::new(8.0 - a.center.x, a.center.y), ..a });
        }
    });
    red("a rapid in the helix", "rapid", &|m| (m[20].kind, m[20].feed, m[20].arc) = (MoveKind::Rapid, None, None));
    red("a lift from the wall", "lift on the wall", &|m| {
        m.truncate(off);
        let q = m[off - 1].to;
        m.push(Move::new(MoveKind::Rapid, q, Point3::new(q.x, q.y, 40.0), None));
    });
    let start = good[helix].from.z;
    assert_eq!(start, 20.5);
    let e = judged(good.clone(), |f| f.stands = 20.6).expect_err("stock over the start");
    assert!(e.contains("into the stock"), "{e}");
    for (why, words, edit) in [
        ("a wider wall", "not the one helix", (|f| f.rc = 3.01) as fn(&mut Facts<'_>)),
        ("a smaller wall", "over the wall", |f| f.rc = 2.99),
        ("a smaller pitch", "for each turn", |f| f.pitch = 0.99),
        ("a deeper bottom", "no circle at the bottom", |f| f.tip = -1.01),
        ("a higher bottom", "under the bottom", |f| f.tip = -0.99),
        ("two circles", "1.000 circles at the bottom and not 2", |f| f.circles = 2),
        ("another axis", "over the wall", |f| f.at.x += 0.01),
        ("a tool that leaves a core", "core of 1.000 mm", |f| f.r = 2.5),
        ("a drill that is too thin", "core", |f| (f.r, f.open) = (2.5, 0.59)),
        ("conventional", "wrong way round", |f| f.climb = false),
    ] {
        let e = judged(good.clone(), edit).expect_err(why);
        assert!(e.contains(words), "{why}: {e}");
    }
    // A dead centre: half of the radius of 7 mm stands over an axis that is 3 mm away.
    let e = judged(good.clone(), |f| (f.r, f.centre) = (7.0, false)).expect_err("a dead centre");
    assert!(e.contains("over the solid axis"), "{e}");
    assert_eq!(judged(good.clone(), |f| (f.r, f.centre, f.open) = (7.0, false, 0.6)), Ok(()), "a drilled axis");
    let e = judged(good.clone(), |f| f.steepest = 3.0).expect_err("over the limit of the tool");
    assert!(e.contains("for each turn"), "{e}");
    assert_eq!(judged(good, |f| (f.r, f.open) = (2.5, 0.6)), Ok(()), "a drilled core");
}

#[test]
fn the_joined_path_is_held_to_its_holes() {
    let p = {
        let mut p = params(HELICAL);
        let mut second = p.holes[0];
        second.xy = Point2::new(60.0, 5.0);
        p.holes.push(second);
        p
    };
    let path = plan(&p).expect("planned");
    let n = (path.moves.len() - 1) / 2;
    let (a, b) = (Point2::new(4.0, -7.0), Point2::new(60.0, 5.0));
    let spans = [(a, 3.0, 0..n), (b, 3.0, n + 1..2 * n + 1)];
    assert_eq!(joined(&path, &spans, 40.0), Ok(()));
    let red = |words: &str, path: &Toolpath, spans: &[(Point2, f64, Range<usize>)], clearance: f64| {
        let e = joined(path, spans, clearance).expect_err(words);
        assert!(e.contains(words), "{words}: {e}");
    };
    red("outside the hole at (60.000, 5.000)", &path, &[(a, 3.0, 0..n), (b, 2.9, n + 1..2 * n + 1)], 40.0);
    red("outside the hole at (4.000, -7.000)", &path, &[(a, 3.0, 0..n), (a, 3.0, n + 1..2 * n + 1)], 40.0);
    red("clearance", &path, &spans, 41.0);
    red("more moves", &path, &spans[..1], 40.0);
    red("hold each hole", &path, &[(a, 3.0, 0..n), (b, 3.0, n + 1..2 * n + 9)], 40.0);
    let mut low = path.clone();
    (low.moves[n - 1].to.z, low.moves[n].from.z) = (30.0, 30.0);
    red("at the clearance plane", &low, &spans, 40.0);
}
