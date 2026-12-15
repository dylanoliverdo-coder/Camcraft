//! Fuzz-style degenerate input for the thread detector (#6374 S2): jittered
//! vertices, scrambled face labels and swapped face kinds must give a
//! result or a clean error, never a panic or a hang. A fixed seed keeps the
//! runs repeatable.

use camcraft_kernel::CancelToken;
use camcraft_kernel::thread_detect::{DetectLimits, FaceKind, detect};

use crate::one;
use crate::thread_util::{Spec, thread};

/// A repeatable value in [-1, 1) (a 64-bit linear congruential step).
pub fn noise(seed: &mut u64) -> f64 {
    *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    ((*seed >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0
}

fn small() -> crate::thread_util::Model {
    let mut s = Spec::iso(6.0, 1.0, 5.0);
    s.segs = 48;
    thread(&s)
}

#[test]
fn jittered_vertices_never_panic() {
    let base = small();
    let mut seed = 11u64;
    for amp in [0.01, 0.05, 0.3, 2.0] {
        for _ in 0..4 {
            let mut m = base.clone();
            for p in &mut m.positions {
                for c in p.iter_mut() {
                    *c += noise(&mut seed) * amp;
                }
            }
            let _ = detect(&m.input(), DetectLimits::default(), &CancelToken::new());
        }
    }
}

#[test]
fn scrambled_labels_and_kinds_never_panic() {
    let base = small();
    let mut seed = 23u64;
    let kinds = [
        FaceKind::Spline,
        FaceKind::Other,
        FaceKind::Plane { origin: [0.0; 3], normal: [0.0, 1.0, 0.0] },
        FaceKind::Cylinder { origin: [0.0; 3], axis: [0.0, 0.0, 1.0], radius: 2.9 },
        FaceKind::Cone { origin: [0.0; 3], axis: [0.0, 0.0, 1.0], radius_at_origin: 2.0, half_angle: 0.05 },
    ];
    for round in 0..24 {
        let mut m = base.clone();
        for f in &mut m.tri_face {
            if noise(&mut seed) > 0.6 {
                *f = ((noise(&mut seed) + 1.0) * 3.5) as u32 % m.faces.len() as u32;
            }
        }
        let k = round % m.faces.len();
        m.faces[k] = kinds[round % kinds.len()].clone();
        let _ = detect(&m.input(), DetectLimits::default(), &CancelToken::new());
    }
}

#[test]
fn collapsed_and_far_points_never_panic() {
    let base = small();
    let mut m = base.clone();
    m.positions.fill([1.0, 1.0, 1.0]);
    let _ = detect(&m.input(), DetectLimits::default(), &CancelToken::new());
    let mut m = base.clone();
    for p in &mut m.positions {
        *p = [p[0] * 1e12, p[1] * 1e12, p[2] * 1e12];
    }
    let _ = detect(&m.input(), DetectLimits::default(), &CancelToken::new());
    let mut m = base;
    for f in &mut m.faces {
        if let FaceKind::Cylinder { radius, .. } = f {
            *radius = 1e-300;
        }
    }
    let _ = detect(&m.input(), DetectLimits::default(), &CancelToken::new());
}

#[test]
fn triangle_order_does_not_change_the_reading() {
    let base = small();
    let want = one(&base);
    let mut m = base.clone();
    let mut order: Vec<usize> = (0..m.triangles.len()).collect();
    let mut seed = 5u64;
    for i in (1..order.len()).rev() {
        let j = ((noise(&mut seed) + 1.0) / 2.0 * (i + 1) as f64) as usize % (i + 1);
        order.swap(i, j);
    }
    m.triangles = order.iter().map(|&i| base.triangles[i]).collect();
    m.tri_face = order.iter().map(|&i| base.tri_face[i]).collect();
    assert_eq!(one(&m), want);
}
