//! The star bar of the #9489 probes as ONE closed mesh: the disc band of the
//! ring (z 0..band) under the star prism (z band..top). The two disjoint
//! prisms of the old build leave the seam without shared corners: the stock
//! has no exact body, the scan runs on the finest grid, every rect is slim
//! and reads Unread, and the scan holds the depth of the box. One mesh gives
//! the stock its exact body, a cell of the extent over 120, readable rects,
//! and no hold from the scan.
//! Provenance: our own fixture for the probes P1a and P1b of the #9489 review.

use super::*;

/// Ear-clips one simple polygon (walked CCW) into its triangles: index
/// triples into `poly`. A polygon that is not simple gives fewer triangles;
/// the caller checks the count.
fn clip_ears(poly: &[Point3]) -> Vec<[usize; 3]> {
    let n = poly.len();
    let mut left: Vec<usize> = (0..n).collect();
    let mut tris: Vec<[usize; 3]> = Vec::new();
    let mut area = 0.0;
    for k in 0..n {
        let j = (k + 1) % n;
        area += poly[k].x * poly[j].y - poly[j].x * poly[k].y;
    }
    if area < 0.0 {
        left.reverse();
    }
    while left.len() > 2 {
        let m = left.len();
        let mut ear = None;
        for pos in 0..m {
            let (a, b, c) = (left[(pos + m - 1) % m], left[pos], left[(pos + 1) % m]);
            let cross =
                (poly[b].x - poly[a].x) * (poly[c].y - poly[a].y) - (poly[b].y - poly[a].y) * (poly[c].x - poly[a].x);
            if cross <= 1e-12 {
                continue;
            }
            let inside = |q: usize| {
                let p = poly[q];
                let s1 = (poly[b].x - poly[a].x) * (p.y - poly[a].y) - (poly[b].y - poly[a].y) * (p.x - poly[a].x);
                let s2 = (poly[c].x - poly[b].x) * (p.y - poly[b].y) - (poly[c].y - poly[b].y) * (p.x - poly[b].x);
                let s3 = (poly[a].x - poly[c].x) * (p.y - poly[c].y) - (poly[a].y - poly[c].y) * (p.x - poly[c].x);
                (s1 >= 0.0 && s2 >= 0.0 && s3 >= 0.0) || (s1 <= 0.0 && s2 <= 0.0 && s3 <= 0.0)
            };
            if left.iter().all(|&q| q == a || q == b || q == c || !inside(q)) {
                ear = Some([a, b, c]);
                left.remove(pos);
                break;
            }
        }
        match ear {
            Some(tri) => tris.push(tri),
            None => break,
        }
    }
    tris
}

/// The star bar: the ring disc (z 0..band) under the star prism (z band..top),
/// one closed mesh. `star` is the star-shaped profile as `(angle in degrees,
/// radius)` in CCW order; the vertices whose radius is `ring_r` touch the
/// ring, and the shoulder between the ring and the star is one ear-clipped
/// lune per pair of touching vertices.
pub(super) fn star_bar(ring_r: f64, star: &[(f64, f64)], band: f64, top: f64) -> Mesh {
    let p = Point3::new;
    let pt = |deg: f64, r: f64, z: f64| p(r * deg.to_radians().cos(), r * deg.to_radians().sin(), z);
    // The ring: a 128-gon turned half a step, so no probe ray angle stands on
    // a fan edge, with a vertex at every angle where the star reaches the
    // ring radius. The 128-gon's extreme vertices stand at +/-1.40625 degrees
    // from the axes, so the ring's flats at the axes stand at the bbox edge:
    // the grid of the exact body ends its rects one cell inside them, and the
    // jaw faces at the grip radius never stand inside a scanned rect.
    let mut angles: Vec<f64> = (0..128).map(|k| (k as f64 + 0.5) * 360.0 / 128.0).collect();
    for &(deg, r) in star {
        if (r - ring_r).abs() < 1e-9 {
            let deg = deg.rem_euclid(360.0);
            if !angles.iter().any(|&a| (a - deg).abs() < 1e-6 || (a - deg).abs() > 360.0 - 1e-6) {
                angles.push(deg);
            }
        }
    }
    angles.sort_by(f64::total_cmp);
    let ring: Vec<Point3> = angles.iter().map(|&a| pt(a, ring_r, 0.0)).collect();
    let ring_top: Vec<Point3> = angles.iter().map(|&a| pt(a, ring_r, band)).collect();
    let (cb, ct) = (p(0.0, 0.0, 0.0), p(0.0, 0.0, top));
    let mut t: Vec<Triangle> = Vec::new();
    let n = ring.len();
    for k in 0..n {
        let j = (k + 1) % n;
        t.push(Triangle::new(cb, ring[j], ring[k]));
        t.push(Triangle::new(ring[k], ring[j], ring_top[j]));
        t.push(Triangle::new(ring[k], ring_top[j], ring_top[k]));
    }
    // The star prism: its walls stand from the band to the top, its top fans
    // up from the centre, in the star's own (CCW) order.
    let m = star.len();
    let lo: Vec<Point3> = star.iter().map(|&(deg, r)| pt(deg, r, band)).collect();
    let hi: Vec<Point3> = star.iter().map(|&(deg, r)| pt(deg, r, top)).collect();
    for k in 0..m {
        let j = (k + 1) % m;
        t.push(Triangle::new(lo[k], lo[j], hi[j]));
        t.push(Triangle::new(lo[k], hi[j], hi[k]));
        t.push(Triangle::new(ct, hi[k], hi[j]));
    }
    // The shoulder: the region between the ring and the star at the band
    // height, one lune per pair of touching vertices in ring order. The fan
    // of a lune bulges below the star chord where the star path dips, so each
    // lune is ear-clipped, not fanned.
    let touches: Vec<usize> = star
        .iter()
        .enumerate()
        .filter(|&(_, &(_, r))| (r - ring_r).abs() < 1e-9)
        .map(|(i, _)| i)
        .collect();
    assert!(touches.len() >= 2, "the star must touch the ring at two vertices");
    let ring_of = |deg: f64| -> usize {
        let deg = deg.rem_euclid(360.0);
        angles
            .iter()
            .position(|&a| (a - deg).abs() < 1e-6 || (a - deg).abs() > 360.0 - 1e-6)
            .unwrap_or_else(|| panic!("the ring holds the star angle {deg}"))
    };
    for w in 0..touches.len() {
        let (ti, tj) = (touches[w], touches[(w + 1) % touches.len()]);
        let (ai, aj) = (ring_of(star[ti].0), ring_of(star[tj].0));
        let mut poly: Vec<Point3> = vec![ring_top[ai]];
        let mut k = (ai + 1) % n;
        while k != aj {
            poly.push(ring_top[k]);
            k = (k + 1) % n;
        }
        poly.push(ring_top[aj]);
        let mut k = if tj == 0 { m - 1 } else { tj - 1 };
        while k != ti {
            poly.push(lo[k]);
            k = if k == 0 { m - 1 } else { k - 1 };
        }
        if poly.len() < 3 {
            continue;
        }
        let tris = clip_ears(&poly);
        assert_eq!(tris.len(), poly.len() - 2, "the lune {ti}->{tj} clips to triangles");
        for [a, b, c] in tris {
            t.push(Triangle::new(poly[a], poly[b], poly[c]));
        }
    }
    Mesh::from_facets(t)
}
