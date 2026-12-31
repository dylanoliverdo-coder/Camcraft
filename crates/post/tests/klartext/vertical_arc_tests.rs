//! #9436: the Klartext post writes an arc in the XZ or YZ plane as L blocks along its chords.
//! Each chord stays within 0.001 mm of the arc (plus the 4-decimal output grid), the last block
//! is the arc's own end point, and every block has the feed of the arc.
//! Provenance: circle geometry; the streams are synthetic.

use super::*;

const ARCS: &str = "Plunge X 110000 Y 25000 Z 9000 F 120000\n\
Arc CCW X 100000 Y 35000 Z 9000 F 350000 I 100000 J 25000\n\
Arc CW X 110000 Y 25000 Z 9000 F 350000 I 100000 J 25000\n";

/// The chord sagitta of the post and the largest rounding of a point on its output grid, mm.
const BAND: f64 = 0.001 + 0.0001;

/// The contour stream with a plunge to `start` and then `arc`, in place of its plunge and arcs.
fn with_arc(start: &str, arc: &str) -> String {
    let out = STREAM.replacen(ARCS, &format!("Rapid {start}\n{arc}\n"), 1);
    assert_ne!(out, STREAM, "the variant must change the stream");
    out
}

/// The points of the L blocks that have the feed of the arc (F350), in the preset frame.
fn chords(nc: &str) -> Vec<[f64; 3]> {
    nc.lines()
        .filter(|l| l.contains(" L ") && l.ends_with(" R0 F350"))
        .map(|l| [axis(l, 'X'), axis(l, 'Y'), axis(l, 'Z')])
        .collect()
}

/// Post `arc` from `start` (stream words) and hold the chords to the circle. `s`, `e` and `c` are
/// the start, the end and the centre in the preset frame, `(u, v)` the right-handed axes of the
/// plane and `turn` the signed sweep in radians.
fn check(start: &str, arc: &str, s: [f64; 3], e: [f64; 3], c: [f64; 3], (u, v): (usize, usize), turn: f64) {
    let nc = post(MCH, &with_arc(start, arc), &Value::Null).unwrap_or_else(|e| panic!("{arc}: {e}"));
    assert!(!nc.lines().any(|l| l.contains(" CC ") || l.contains(" C X") || l.contains(" CP ")), "no circle block:\n{nc}");
    let pts = chords(&nc);
    assert!(pts.len() > 4, "{arc}: {} chords\n{nc}", pts.len());
    assert_eq!(*pts.last().unwrap(), e, "{arc}: the last block is the arc end\n{nc}");
    let r = (s[u] - c[u]).hypot(s[v] - c[v]);
    let w = 3 - u - v;
    let (mut at, mut swept) = (s, 0.0);
    for q in pts {
        let end = (q[u] - c[u]).hypot(q[v] - c[v]);
        assert!((end - r).abs() <= 0.0001, "{arc}: {q:?} is off the circle by {}", end - r);
        let mid = ((at[u] + q[u]) * 0.5 - c[u]).hypot((at[v] + q[v]) * 0.5 - c[v]);
        assert!((r - mid).abs() <= BAND, "{arc}: the chord to {q:?} leaves the arc by {}", r - mid);
        // The signed angle of this chord: the walk goes round in one direction only.
        let (a, b) = ((at[u] - c[u], at[v] - c[v]), (q[u] - c[u], q[v] - c[v]));
        let d = (a.0 * b.1 - a.1 * b.0).atan2(a.0 * b.0 + a.1 * b.1);
        assert!(d * turn > 0.0, "{arc}: the chord to {q:?} goes the wrong way");
        swept += d;
        // The axis off the plane is in proportion to the sweep.
        let want = s[w] + (e[w] - s[w]) * swept / turn;
        assert!((q[w] - want).abs() <= 0.001, "{arc}: {q:?} off the plane, wanted {want}");
        at = q;
    }
    assert!((swept - turn).abs() < 1e-3, "{arc}: swept {swept}, wanted {turn}");
}

const QUARTER: f64 = std::f64::consts::FRAC_PI_2;

#[test]
fn an_entry_arc_along_x_posts_as_chords_in_each_direction() {
    // Down to the bottom of the circle, towards -X and towards +X. XZ is (Z, X) about +Y.
    let c = [0.0, 0.0, 6.0];
    let (s, e) = ([2.0, 0.0, 6.0], [0.0, 0.0, 4.0]);
    check("X 102000 Y 25000 Z 11000", "Arc CCW X 100000 Y 25000 Z 9000 F 350000 I 100000 K 11000", s, e, c, (2, 0), QUARTER);
    let s = [-2.0, 0.0, 6.0];
    check("X 98000 Y 25000 Z 11000", "Arc CW X 100000 Y 25000 Z 9000 F 350000 I 100000 K 11000", s, e, c, (2, 0), -QUARTER);
}

#[test]
fn an_entry_arc_along_y_posts_as_chords_in_each_direction() {
    // YZ is (Y, Z) about +X.
    let c = [0.0, 0.0, 6.0];
    let (s, e) = ([0.0, 2.0, 6.0], [0.0, 0.0, 4.0]);
    check("X 100000 Y 27000 Z 11000", "Arc CW X 100000 Y 25000 Z 9000 F 350000 J 25000 K 11000", s, e, c, (1, 2), -QUARTER);
    let s = [0.0, -2.0, 6.0];
    check("X 100000 Y 23000 Z 11000", "Arc CCW X 100000 Y 25000 Z 9000 F 350000 J 25000 K 11000", s, e, c, (1, 2), QUARTER);
}

#[test]
fn an_arc_that_also_moves_off_its_plane_moves_that_axis_with_the_sweep() {
    let c = [0.0, 0.0, 6.0];
    check(
        "X 102000 Y 25000 Z 11000",
        "Arc CCW X 100000 Y 28000 Z 9000 F 350000 I 100000 K 11000",
        [2.0, 0.0, 6.0],
        [0.0, 3.0, 4.0],
        c,
        (2, 0),
        QUARTER,
    );
}

#[test]
fn a_full_turn_and_a_long_way_round_keep_their_sweep() {
    let c = [0.0, 0.0, 7.0];
    let s = [2.0, 0.0, 7.0];
    let from = "X 102000 Y 25000 Z 12000";
    check(from, "Arc CCW X 102000 Y 25000 Z 12000 F 350000 I 100000 K 12000", s, s, c, (2, 0), 4.0 * QUARTER);
    check(from, "Arc CW X 100000 Y 25000 Z 10000 F 350000 I 100000 K 12000", s, [0.0, 0.0, 5.0], c, (2, 0), -3.0 * QUARTER);
}

#[test]
fn a_vertical_arc_whose_radii_disagree_is_refused_with_the_radii_and_the_limit() {
    let stream = with_arc("X 102000 Y 25000 Z 11000", "Arc CCW X 100000 Y 25000 Z 8980 F 350000 I 100000 K 11000");
    let err = post(MCH, &stream, &Value::Null).expect_err("0.02 mm radius difference must be refused");
    for part in ["inconsistent XZ arc centre or radius", "start radius 2.0000 mm", "end radius 2.0200 mm", "limit 0.016 mm"] {
        assert!(err.contains(part), "{part}: {err}");
    }
}
