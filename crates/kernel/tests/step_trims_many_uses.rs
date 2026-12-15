//! #2802: the kernel pcurves (`KernelTrims`) of one face with many edge
//! uses: a cancelled read is refused by name, the uses get the same trims as
//! before the lookups were indexed, and (ignored, run by hand in release) the
//! read time as the uses grow.
//! Provenance: our own fixture, a cylinder face cut into arcs (elementary
//! geometry); no file or third-party data.
//!
//! Gate map (M12.1): covers camcraft_kernel::solidcore_trims (KernelTrims).

use std::f64::consts::TAU;

use camcraft_kernel::solidcore_trims::KernelTrims;
use solidcore::kernel::CancelToken;
use solidcore_ops::pcurve::{TrimEdge, TrimFace, TrimUse, Trims};
use solidcore_record::brep::{Curve, Curve2, Surface};

/// The cylinder's radius and height (mm).
const RADIUS: f64 = 50.0;
const HEIGHT: f64 = 20.0;
/// Every tolerance of the fixture (mm).
const TOL: f64 = 1e-6;

/// The curves and the vertices of a cylinder face whose top and bottom
/// circles are each cut into `m` arcs.
struct Fixture {
    surface: Surface,
    curves: Vec<Curve>,
    intervals: Vec<[f64; 2]>,
    ends: Vec<[u32; 2]>,
    vertices: Vec<[f64; 3]>,
    loops: Vec<Vec<TrimUse>>,
}

/// The cylinder as a rational patch: u in `[0, 1]` once round the axis from
/// +x (four rational quadratic quarters), v the height in `[0, HEIGHT]`.
fn cylinder() -> Surface {
    let w = std::f64::consts::FRAC_1_SQRT_2;
    let ring = [
        [1.0, 0.0, 1.0],
        [1.0, 1.0, w],
        [0.0, 1.0, 1.0],
        [-1.0, 1.0, w],
        [-1.0, 0.0, 1.0],
        [-1.0, -1.0, w],
        [0.0, -1.0, 1.0],
        [1.0, -1.0, w],
        [1.0, 0.0, 1.0],
    ];
    let homogeneous = ring
        .iter()
        .map(|&[x, y, w]| {
            [0.0, HEIGHT]
                .iter()
                .map(|&z| [RADIUS * x * w, RADIUS * y * w, z * w, w])
                .collect()
        })
        .collect();
    Surface::RationalSpline {
        u_knots: vec![
            0.0, 0.0, 0.0, 0.25, 0.25, 0.5, 0.5, 0.75, 0.75, 1.0, 1.0, 1.0,
        ],
        v_knots: vec![0.0, 0.0, HEIGHT, HEIGHT],
        homogeneous,
    }
}

/// The arc of the circle at height `z` from angle `a0` to `a1` (at most a
/// quarter turn) as one rational quadratic on `[0, 1]`: a free-form edge,
/// which is what the kernel pcurves are for.
fn arc(a0: f64, a1: f64, z: f64) -> Curve {
    let half = 0.5 * (a1 - a0);
    let w = half.cos();
    let mid = 0.5 * (a0 + a1);
    let r = RADIUS / w;
    Curve::RationalSpline {
        knots: vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
        homogeneous: vec![
            [RADIUS * a0.cos(), RADIUS * a0.sin(), z, 1.0],
            [r * mid.cos() * w, r * mid.sin() * w, z * w, w],
            [RADIUS * a1.cos(), RADIUS * a1.sin(), z, 1.0],
        ],
    }
}

/// The one loop runs (the surface's normal outward, so counter-clockwise in
/// u, v) up the seam at u = 1, back along the top arcs, down the seam at
/// u = 0, then along the bottom arcs: the seam is the face's one edge used
/// twice, and it comes first. Edges and vertices are numbered as the loop
/// first meets them (the record's canonical order). `m` is at least 4.
fn fixture(m: u32) -> Fixture {
    // Point `i` of a ring is at angle i/m of a turn; `(i, z)` with z 0 for
    // the bottom ring and 1 for the top.
    let point = |(i, z): (u32, u32)| {
        let a = TAU * f64::from(i % m) / f64::from(m);
        [RADIUS * a.cos(), RADIUS * a.sin(), f64::from(z) * HEIGHT]
    };
    let mut f = Fixture {
        surface: cylinder(),
        curves: Vec::new(),
        intervals: Vec::new(),
        ends: Vec::new(),
        vertices: Vec::new(),
        loops: Vec::new(),
    };
    let mut keys: Vec<(u32, u32)> = Vec::new();
    let mut vertex = |f: &mut Fixture, key: (u32, u32)| -> u32 {
        let key = (key.0 % m, key.1);
        let at = keys.iter().position(|&k| k == key).unwrap_or_else(|| {
            keys.push(key);
            f.vertices.push(point(key));
            keys.len() - 1
        });
        u32::try_from(at).expect("few vertices")
    };
    let mut edge = |f: &mut Fixture, curve: Curve, from: (u32, u32), to: (u32, u32)| -> u32 {
        let ends = [vertex(f, from), vertex(f, to)];
        f.curves.push(curve);
        f.intervals.push([0.0, 1.0]);
        f.ends.push(ends);
        u32::try_from(f.curves.len() - 1).expect("few edges")
    };
    let bare = |edge: u32, forward: bool| TrimUse {
        edge,
        forward,
        pcurve: None,
    };
    let seam = Curve::Line {
        start: point((0, 0)),
        end: point((0, 1)),
    };
    let s = edge(&mut f, seam, (0, 0), (0, 1));
    let mut uses = vec![bare(s, true)];
    for i in (0..m).rev() {
        let e = edge(&mut f, ring_arc(m, i, HEIGHT), (i, 1), (i + 1, 1));
        uses.push(bare(e, false));
    }
    uses.push(bare(s, false));
    for i in 0..m {
        let e = edge(&mut f, ring_arc(m, i, 0.0), (i, 0), (i + 1, 0));
        uses.push(bare(e, true));
    }
    f.loops.push(uses);
    f
}

/// Arc `i` of `m` of the ring at height `z`, counter-clockwise.
fn ring_arc(m: u32, i: u32, z: f64) -> Curve {
    let a0 = TAU * f64::from(i) / f64::from(m);
    let a1 = TAU * f64::from(i + 1) / f64::from(m);
    arc(a0, a1, z)
}

fn face(f: &Fixture) -> TrimFace<'_> {
    TrimFace {
        surface: &f.surface,
        nurbs: None,
        domain: [[0.0, 1.0], [0.0, HEIGHT]],
        edges: f
            .curves
            .iter()
            .zip(&f.intervals)
            .zip(&f.ends)
            .map(|((curve, &interval), &vertices)| TrimEdge {
                curve,
                nurbs: None,
                interval,
                vertices,
                tolerance: TOL,
            })
            .collect(),
        vertices: f.vertices.clone(),
        vertex_tolerances: vec![TOL; f.vertices.len()],
        loops: f.loops.clone(),
        tolerance: TOL,
    }
}

/// The (u, v) control points of a pcurve, weights divided out.
fn uv(pc: &Curve2) -> Vec<[f64; 2]> {
    match pc {
        Curve2::Spline { points, .. } => points.clone(),
        Curve2::RationalSpline { homogeneous, .. } => homogeneous
            .iter()
            .map(|&[u, v, w]| [u / w, v / w])
            .collect(),
    }
}

fn trims_of(m: u32, cancel: Option<CancelToken>) -> Result<Vec<Vec<Curve2>>, String> {
    let f = fixture(m);
    let mut kernel = solidcore::Kernel {
        cancel,
        ..Default::default()
    };
    let trims = KernelTrims::new(&mut kernel);
    trims.trims(&face(&f))
}

/// A read whose stop token is cancelled refuses the face's trims by name,
/// in the kernel's own cancel wording, from the trims' own loops.
#[test]
fn a_cancelled_read_stops_the_face_trims_by_name() {
    let stop = CancelToken::new();
    stop.cancel();
    let err = trims_of(128, Some(stop)).expect_err("a cancelled read must not make trims");
    assert!(
        err.starts_with("kernel pcurves: operation cancelled in solidcore_trims::"),
        "{err}"
    );
}

/// Every use of a face of 258 uses gets its trim; the seam, used twice and
/// first in the loop, gets one trim on each side of the period, and each arc
/// lies on its own circle's v.
#[test]
fn a_face_of_many_uses_makes_every_trim() {
    let m = 128;
    let out = trims_of(m, None).expect("the face's trims");
    let [pcs] = out.as_slice() else {
        panic!("{} loops", out.len());
    };
    assert_eq!(pcs.len(), 2 * m as usize + 2);
    let constant_u = |pc: &Curve2| {
        let p = uv(pc);
        let u = p[0][0];
        assert!(p.iter().all(|q| (q[0] - u).abs() < 1e-9), "{p:?}");
        u
    };
    let up = constant_u(&pcs[0]);
    let down = constant_u(&pcs[m as usize + 1]);
    assert!((up - down - 1.0).abs() < 1e-9, "seam u {up} and {down}");
    for (i, pc) in pcs.iter().enumerate() {
        let v = if (1..=m as usize).contains(&i) {
            HEIGHT
        } else if i > m as usize + 1 {
            0.0
        } else {
            continue;
        };
        assert!(
            uv(pc).iter().all(|q| (q[1] - v).abs() < 1e-6),
            "use {i}: {pc:?}"
        );
    }
}

/// The read time of one face as its uses grow. Measurement only: run by
/// hand with `--release -- --ignored --nocapture`.
#[test]
#[ignore = "measurement: prints trims time for M = 32..2048; run by hand in release"]
fn many_uses_read_time() {
    for m in [32, 128, 512, 2048] {
        let t = std::time::Instant::now();
        let out = trims_of(m, None);
        let ms = t.elapsed().as_secs_f64() * 1e3;
        assert!(out.is_ok(), "M = {m}: {out:?}");
        println!("M = {m} ({} uses): {ms:.1} ms", 2 * m + 2);
    }
}
