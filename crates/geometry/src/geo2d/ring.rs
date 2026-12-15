//! The closed loop of the even-odd region model (#2771 split): validation,
//! area, parity containment and the Clipper path bridge.
//!
//! Provenance: the standard closed-boundary polygon formulation from the
//! published polygon-clipping literature; our own code.

use clipper2_rust::{Path64, Point64};

use super::{COORD_LIMIT, GeoError, Point2, SCALE, quantize};

/// One closed boundary, an ordered ring of points. Orientation is not part
/// of the contract: `Region` interprets its loops by even-odd parity, and
/// `Region::new` normalizes whatever it is handed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Loop {
    pub(super) pts: Vec<Point2>,
}

impl Loop {
    /// Validate for external input (sketch points, sliced geometry): finite,
    /// in range, at least three distinct vertices. Consecutive duplicates
    /// are dropped, not refused - quantization round-trips create them.
    pub fn new(pts: Vec<Point2>) -> Result<Self, GeoError> {
        for p in &pts {
            if !p.is_finite() {
                return Err(GeoError::Invalid("non-finite vertex".into()));
            }
            if p.x.abs() >= COORD_LIMIT || p.y.abs() >= COORD_LIMIT {
                return Err(GeoError::OutOfRange);
            }
        }
        let looped = Self::dedup(pts);
        if looped.len() < 3 {
            return Err(GeoError::Invalid("loop has fewer than 3 vertices".into()));
        }
        Ok(Loop { pts: looped })
    }

    /// Drop consecutive repeats, including the closing wrap (input may or
    /// may not repeat the first vertex).
    pub(super) fn dedup(pts: Vec<Point2>) -> Vec<Point2> {
        let mut out: Vec<Point2> = Vec::with_capacity(pts.len());
        for p in pts {
            if out.last().is_none_or(|q| q.x != p.x || q.y != p.y) {
                out.push(p);
            }
        }
        if out.len() > 1 && out[0].x == out[out.len() - 1].x && out[0].y == out[out.len() - 1].y {
            out.pop();
        }
        out
    }

    pub fn points(&self) -> &[Point2] {
        &self.pts
    }

    /// Signed shoelace area in mm^2; positive when the ring runs
    /// counterclockwise. Zero only for collinear (degenerate) rings.
    pub fn area(&self) -> f64 {
        let mut sum = 0.0f64;
        for i in 0..self.pts.len() {
            let a = self.pts[i];
            let b = self.pts[(i + 1) % self.pts.len()];
            sum += a.x * b.y - b.x * a.y;
        }
        sum * 0.5
    }

    pub fn is_ccw(&self) -> bool {
        self.area() > 0.0
    }

    pub(super) fn contains_xy(&self, p: Point2) -> bool {
        // Ray parity to +x with the half-open edge rule: an edge counts if
        // p.y is in [yi, yj) (lower-inclusive, upper-exclusive, after the
        // swap), which makes shared vertices and horizontal rays exact.
        let mut inside = false;
        let n = self.pts.len();
        for i in 0..n {
            let a = self.pts[i];
            let b = self.pts[(i + 1) % n];
            let (ylo, yhi) = if a.y <= b.y { (a.y, b.y) } else { (b.y, a.y) };
            if p.y >= ylo && p.y < yhi && n != 0 {
                let x_at = a.x + (p.y - a.y) * (b.x - a.x) / (b.y - a.y);
                if p.x < x_at {
                    inside = !inside;
                }
            }
        }
        inside
    }

    pub(super) fn to_path64(&self) -> Result<Path64, GeoError> {
        let mut path = Path64::with_capacity(self.pts.len());
        for p in &self.pts {
            path.push(Point64 {
                x: quantize(p.x)?,
                y: quantize(p.y)?,
            });
        }
        Ok(path)
    }

    pub(super) fn from_path64(path: &Path64) -> Loop {
        Loop {
            pts: path
                .iter()
                .map(|q| Point2 {
                    x: q.x as f64 / SCALE,
                    y: q.y as f64 / SCALE,
                })
                .collect(),
        }
    }
}
