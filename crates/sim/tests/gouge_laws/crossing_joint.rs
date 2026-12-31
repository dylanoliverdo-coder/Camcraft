//! #7035: the crossing law (a) reads two chord ends a fraction of a
//! micron apart as one vertex where the walks through them only touch
//! there: the reach is a tenth of the gouge tolerance (1 um at the
//! 0.01 mm the operation layer verifies at). A zigzag 3D Pocket seated
//! the end of one ring and the start of the next 0.57 um apart; the
//! chord that left the later one crossed the first chord of the earlier
//! one 3 um (and 30 um) from that point, over floor both had cut, and
//! the post was held. A walk that passes through the other at the joint,
//! a joint past the reach, an end with no joined walk, a ray shorter
//! than two reaches and a crossing away from every end keep warning.
//!
//! Gate map (#7035): covers camcraft_sim::verify (crossing).
//!
//! Provenance: the orientation predicate (O'Rourke, "Computational
//! Geometry in C") the law already cites; our own fixtures (a reduced
//! path, no part data).

use camcraft_sim::cl::{Move, MoveKind, Toolpath};
use camcraft_sim::geometry::Point3;
use camcraft_sim::verify::{VERTEX_SNAP_SHARE, crossed_pairs, crossed_pairs_all, verify_crossed_pairs, verify_crossed_pairs_all};

const Z: f64 = -21.25;
/// The gouge tolerance the pairs are read at (the operation layer's).
const TOL: f64 = 0.01;

type P = (f64, f64);

fn feed(a: P, za: f64, b: P, zb: f64) -> Move {
    Move::new(MoveKind::Feed, Point3::new(a.0, a.1, za), Point3::new(b.0, b.1, zb), Some(1200.0))
}

fn flat(a: P, b: P) -> Move {
    feed(a, Z, b, Z)
}

fn add(p: P, d: P) -> P {
    (p.0 + d.0, p.1 + d.1)
}

/// Both readings of the verifier's law agree and give these pairs.
fn pairs(t: &Toolpath) -> Vec<[usize; 2]> {
    let all = verify_crossed_pairs_all(t, TOL);
    assert_eq!(verify_crossed_pairs(t, TOL), all, "bucketed == all-pairs");
    all
}

/// Both readings of the exact law the generators check by.
fn exact_pairs(t: &Toolpath) -> Vec<[usize; 2]> {
    let all = crossed_pairs_all(t, TOL);
    assert_eq!(crossed_pairs(t, TOL), all, "bucketed == all-pairs");
    all
}

/// The exact-sign predicate, to show a fixture is on its knife edge.
fn exact(a0: P, a1: P, b0: P, b1: P) -> bool {
    let o = |a: P, b: P, c: P| (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
    let (oa, ob, oc, od) = (o(a0, a1, b0), o(a0, a1, b1), o(b0, b1, a0), o(b0, b1, a1));
    oa != 0.0 && ob != 0.0 && oc != 0.0 && od != 0.0 && (oa > 0.0) != (ob > 0.0) && (oc > 0.0) != (od > 0.0)
}

/// The reduced case at vertex `v`: ring A is entered by a ramp along it
/// that comes back to `v` (`ramp`: the last ramp chord descends onto the
/// plane, else it is flat) and cuts away from `v`; ring B arrives along
/// the same edge to `v + off` and leaves it by the chord to `v + off +
/// out`. Moves: 0 ramp back, 1 A's first cut, 2 B's arrival, 3 B's leave.
fn joint(v: P, off: P, out: P, ramp: bool, arrive: P) -> (Toolpath, [P; 4]) {
    joint_at(v, off, out, ramp, arrive, 1.0)
}

/// [`joint`] with every ray but the joint's offset `k` times as long.
fn joint_at(v: P, off: P, out: P, ramp: bool, arrive: P, k: f64) -> (Toolpath, [P; 4]) {
    let (out, arrive) = ((out.0 * k, out.1 * k), (arrive.0 * k, arrive.1 * k));
    let a1 = add(v, (0.279 * k, 0.0002 * k));
    let q = add(v, off);
    let (b0, b1) = (add(q, arrive), add(q, out));
    let moves = vec![feed(a1, if ramp { Z + 0.015 } else { Z }, v, Z), flat(v, a1), flat(b0, q), flat(q, b1)];
    (Toolpath { moves, ..Toolpath::default() }, [v, a1, q, b1])
}

/// The two leave chords of the case (2 mm up and 4.3 mm along).
const OUTS: [P; 2] = [(1.994, 0.34), (4.272, 0.084)];
/// B's arrival along the edge, 18 um long.
const ARRIVE: P = (-0.0182, 0.00066);
/// The case's joint: B's end 1 nm along and 0.573 um below A's start.
const OFF: P = (1e-6, -0.000573);
const ORIGINS: [P; 3] = [(0.0, 0.0), (-40.671829, -39.631244), (1000.0, -500.0)];

#[test]
fn the_reach_is_a_tenth_of_the_gouge_tolerance() {
    assert!((VERTEX_SNAP_SHARE * TOL - 1e-3).abs() < 1e-15, "1 um at 0.01 mm");
}

#[test]
fn a_ring_joint_under_a_micron_apart_that_only_touches_does_not_warn() {
    for v in ORIGINS {
        for out in OUTS {
            for ramp in [true, false] {
                let (t, [a0, a1, b0, b1]) = joint(v, OFF, out, ramp, ARRIVE);
                // The knife edge is real: the exact sign reads a crossing.
                assert!(exact(a0, a1, b0, b1), "{v:?} {out:?}: the fixture does not cross");
                assert_eq!(pairs(&t), Vec::<[usize; 2]>::new(), "{v:?} {out:?} ramp {ramp}");
            }
        }
    }
}

#[test]
fn a_walk_through_the_other_at_a_joint_under_a_micron_apart_still_warns() {
    // A runs straight through its vertex along +X; B comes up from below
    // to the same joint and leaves upward: it passes through A there.
    for v in ORIGINS {
        let q = add(v, OFF);
        let moves = vec![
            flat(add(v, (-1.0, 0.0)), v),
            flat(v, add(v, (1.0, 0.0))),
            flat(add(q, (0.0, -1.0)), q),
            flat(q, add(q, (0.3, 1.0))),
        ];
        let got = pairs(&Toolpath { moves, ..Toolpath::default() });
        assert!(got.contains(&[1, 3]), "{v:?}: the pass-through was hidden: {got:?}");
    }
}

#[test]
fn a_joint_one_to_two_microns_apart_keeps_the_exact_reading() {
    // The walks only touch, but the ends stand past the reach. The rays
    // are also 300 times as long (the shortest 5.5 mm), so no reach up to
    // 2.7 mm can stand the joint down by the short-ray rule instead.
    for v in ORIGINS {
        for dy in [-0.0011, -0.0015, -0.002] {
            for out in OUTS {
                for k in [1.0, 300.0] {
                    let (t, [a0, a1, b0, b1]) = joint_at(v, (1e-6, dy), out, true, ARRIVE, k);
                    assert!(exact(a0, a1, b0, b1), "{v:?} {dy} {out:?} x{k}: the fixture does not cross");
                    assert_eq!(pairs(&t), vec![[1, 3]], "{v:?} {dy} {out:?} x{k}");
                }
            }
        }
    }
}

#[test]
fn a_joint_with_no_walk_past_an_end_keeps_the_exact_reading() {
    // Only A's first cut and B's leave: no joined walk shows a touch.
    for v in ORIGINS {
        let (t, _) = joint(v, OFF, OUTS[0], true, ARRIVE);
        let lone = Toolpath { moves: t.moves[1..2].iter().chain(&t.moves[3..4]).cloned().collect(), ..Toolpath::default() };
        assert_eq!(pairs(&lone), vec![[0, 1]], "{v:?}");
    }
}

#[test]
fn a_ray_shorter_than_two_reaches_keeps_the_exact_reading() {
    // B arrives by a 1.5 um chord: its direction says nothing at a 1 um reach.
    for v in ORIGINS {
        let (t, _) = joint(v, OFF, OUTS[0], true, (-0.0015, 0.0));
        assert_eq!(pairs(&t), vec![[1, 3]], "{v:?}");
    }
}

#[test]
fn a_crossing_through_uncut_floor_away_from_every_end_still_warns() {
    // Two rows at cutting depth crossing mid-chord, each walk joined on
    // both sides: no end is near, the exact sign is the law.
    for v in ORIGINS {
        let moves = vec![
            flat(add(v, (-1.0, 0.0)), v),
            flat(v, add(v, (10.0, 0.0))),
            flat(add(v, (10.0, 0.0)), add(v, (11.0, 1.0))),
            flat(add(v, (4.0, -6.0)), add(v, (5.0, -5.0))),
            flat(add(v, (5.0, -5.0)), add(v, (5.0, 5.0))),
            flat(add(v, (5.0, 5.0)), add(v, (6.0, 6.0))),
        ];
        assert_eq!(pairs(&Toolpath { moves, ..Toolpath::default() }), vec![[1, 4]], "{v:?}");
    }
}

#[test]
fn the_generators_exact_check_keeps_reading_the_joint_as_a_crossing() {
    // The joint rule is the verifier's only: the trochoidal and pocket
    // generators refuse or lift by `crossed_pairs`, so their output does
    // not move with it.
    for v in ORIGINS {
        for out in OUTS {
            let (t, _) = joint(v, OFF, out, true, ARRIVE);
            assert_eq!(exact_pairs(&t), vec![[1, 3]], "{v:?} {out:?}");
        }
    }
}

#[test]
fn a_walk_from_above_through_a_short_ray_still_warns() {
    // B arrives 0.05 um above A's line, its end 1 um (the reach) from A's,
    // crosses A's first cut at 1 um and leaves below. Seen from the
    // joint's midpoint, B's arrival reads on the side of its leave; the
    // band keeps the exact reading.
    for o in ORIGINS {
        let at = |x: f64, y: f64| add(o, (x, y));
        let moves = vec![
            flat(at(-0.003, 0.0), at(0.0, 0.0)),
            flat(at(0.0, 0.0), at(1.0, 0.0)),
            flat(at(-0.0022, 0.00005), at(0.0, 0.001)),
            flat(at(0.0, 0.001), at(0.002, -0.001)),
            flat(at(0.002, -0.001), at(0.5, -0.5)),
        ];
        let t = Toolpath { moves, ..Toolpath::default() };
        assert!(exact_pairs(&t).contains(&[1, 3]), "{o:?}: the fixture does not cross");
        assert!(pairs(&t).contains(&[1, 3]), "{o:?}: the pass-through was hidden: {:?}", pairs(&t));
    }
}

/// A seeded xorshift: the same joints on every run and every host.
struct Rng(u64);

impl Rng {
    fn unit(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// A ray from `base` along `dir`, 2.5 um to 10 mm long (log-uniform).
fn ray(rng: &mut Rng, base: P, dir: f64) -> P {
    let len = 10f64.powf(-2.6 + 3.6 * rng.unit());
    add(base, (len * dir.cos(), len * dir.sin()))
}

/// Which side of the wedge at `o` (rays to `r0`, `r1`) point `t` stands on.
fn wedge_side(o: P, r0: P, r1: P, t: P) -> bool {
    let ang = |q: P| (q.1 - o.1).atan2(q.0 - o.0);
    let turn = |q: P| (ang(q) - ang(r0)).rem_euclid(std::f64::consts::TAU);
    turn(t) < turn(r1)
}

#[test]
fn no_random_joint_hides_a_walk_that_passes_through() {
    // The oracle reads the sides exactly, from each walk's own vertex: B's
    // far points against A's wedge at p, and A's against B's at q. Half
    // the joints lay B's rays within 1e-6..0.1 rad of A's (the near-along
    // case); every joint stands within the reach.
    let snap = VERTEX_SNAP_SHARE * TOL;
    let mut rng = Rng(0x7035_7035_7035_7035);
    let (mut through, mut excused, mut hidden) = (0usize, 0usize, Vec::new());
    for n in 0..60_000 {
        let p = ((rng.unit() - 0.5) * 2000.0, (rng.unit() - 0.5) * 2000.0);
        let (r, a) = (snap * rng.unit(), std::f64::consts::TAU * rng.unit());
        let q = add(p, (r * a.cos(), r * a.sin()));
        let (da, dw) = (std::f64::consts::TAU * rng.unit(), std::f64::consts::TAU * rng.unit());
        let (u, w) = (ray(&mut rng, p, da), ray(&mut rng, p, dw));
        let near = n % 2 == 0;
        let dir = |rng: &mut Rng, of: f64| {
            if near {
                let tilt = 10f64.powf(-6.0 + 5.0 * rng.unit());
                of + if rng.unit() < 0.5 { tilt } else { -tilt }
            } else {
                std::f64::consts::TAU * rng.unit()
            }
        };
        let (dv, dx) = (dir(&mut rng, da), dir(&mut rng, dw));
        let (v, x) = (ray(&mut rng, q, dv), ray(&mut rng, q, dx));
        let t = Toolpath { moves: vec![flat(w, p), flat(p, u), flat(x, q), flat(q, v)], ..Toolpath::default() };
        let passes = wedge_side(p, u, w, v) != wedge_side(p, u, w, x) || wedge_side(q, v, x, u) != wedge_side(q, v, x, w);
        let exact_hit = !crossed_pairs(&t, TOL).is_empty();
        let verify_hit = !verify_crossed_pairs(&t, TOL).is_empty();
        if passes && exact_hit {
            through += 1;
            if !verify_hit {
                hidden.push(format!("p {p:?} u {u:?} w {w:?} q {q:?} v {v:?} x {x:?}"));
            }
        } else if exact_hit && !verify_hit {
            excused += 1;
        }
    }
    eprintln!("joints 60000: pass-throughs the exact law reports {through}, hidden {}, touches excused {excused}", hidden.len());
    assert!(hidden.is_empty(), "{} of {through} pass-throughs hidden, first: {:?}", hidden.len(), &hidden[..hidden.len().min(3)]);
    assert!(through > 1000, "the sample holds pass-throughs: {through}");
    assert!(excused > 100, "the rule still reads touching joints: {excused}");
}
