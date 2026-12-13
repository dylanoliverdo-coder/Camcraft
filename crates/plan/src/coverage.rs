//! Strict footprint scoring in the work frame. Provenance: process planning review.
//! Geometry only. These answers do not imply that tolerances or forces pass.
use camcraft_geometry::geo2d::{Loop, Point2, Region};
use serde::{Deserialize, Serialize};
type Xyz = [f64; 3];
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Work {
    pub pieces: Vec<Surface>,
    /// Only feed edges. Never join paths across retracts.
    pub feeds: Vec<[Xyz; 2]>,
    pub radius: f64,
    pub flute: f64,
    pub tolerance: f64,
}
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Surface {
    Floor {
        z: f64,
        loops: Vec<Vec<[f64; 2]>>,
        stock_top: Option<f64>,
    },
    Wall {
        start: [f64; 2],
        end: [f64; 2],
        bottom: f64,
        top: f64,
    },
    Hole {
        xy: [f64; 2],
        bottom: f64,
        top: f64,
        diameter: f64,
    },
}
#[derive(Serialize)]
pub struct Match {
    pub contact: bool,
    pub covered: bool,
    pub pieces_covered: usize,
    pub required: usize,
    pub unmatched_stations: usize,
    pub uncovered_mm2: Vec<Option<f64>>,
}
fn polygon(points: &[[f64; 2]]) -> Result<Loop, String> {
    Loop::new(points.iter().map(|&[x, y]| Point2::new(x, y)).collect()).map_err(|e| e.to_string())
}
fn rect(x: f64, y: f64, u: f64, v: f64) -> Result<Loop, String> {
    polygon(&[[x, y], [u, y], [u, v], [x, v]])
}
fn checked(points: &[f64]) -> bool {
    points.iter().all(|x| x.is_finite())
}
impl Work {
    pub fn measure(&self) -> Result<Match, String> {
        if self.pieces.is_empty()
            || !checked(&[self.radius, self.flute, self.tolerance])
            || self.radius <= 0.
            || self.flute <= 0.
            || self.tolerance < 0.
            || self.tolerance >= self.radius
            || self.feeds.iter().flatten().any(|x| !checked(x))
        {
            return Err("invalid work or feed dimensions".into());
        }
        let mut result = Match {
            contact: false,
            covered: false,
            pieces_covered: 0,
            required: self.pieces.len(),
            unmatched_stations: 0,
            uncovered_mm2: vec![],
        };
        let mut matched = vec![false; self.feeds.len()];
        let cycle = self
            .pieces
            .iter()
            .any(|p| matches!(p, Surface::Hole { .. }));
        let tol = self.tolerance;
        for p in &self.pieces {
            if cycle && !matches!(p, Surface::Hole { .. }) {
                return Err("separate hole cycles from milling".into());
            }
            let (want, got) = match p {
                Surface::Hole {
                    xy: [x, y],
                    bottom,
                    top,
                    diameter,
                } => {
                    if !checked(&[*x, *y, *bottom, *top, *diameter])
                        || top <= bottom
                        || *diameter <= 0.
                    {
                        return Err("invalid hole".into());
                    }
                    let mut complete = false;
                    for (i, [a, b]) in self.feeds.iter().enumerate() {
                        let on = |q: Xyz| (q[0] - x).hypot(q[1] - y) <= tol;
                        if !on(*a) || !on(*b) || a[2] <= b[2] || b[2] >= *top || a[2] <= *bottom {
                            continue;
                        }
                        result.contact = true;
                        if a[2] >= top - tol
                            && b[2] <= bottom + tol
                            && (self.radius * 2. - diameter).abs() <= tol
                            && self.flute >= top - bottom
                            && !matched[i]
                        {
                            matched[i] = true;
                            complete = true;
                        }
                    }
                    result.pieces_covered += usize::from(complete);
                    result.uncovered_mm2.push(None);
                    continue;
                }
                Surface::Floor {
                    z,
                    loops,
                    stock_top,
                } => {
                    if !z.is_finite() || stock_top.is_some_and(|h| !h.is_finite() || h <= *z) {
                        return Err("invalid floor or stock".into());
                    }
                    let want = Region::new(
                        loops
                            .iter()
                            .map(|x| polygon(x))
                            .collect::<Result<Vec<_>, _>>()?,
                    )
                    .map_err(|e| e.to_string())?;
                    let mut full = vec![];
                    for [a, b] in &self.feeds {
                        if a == b || (a[2] - b[2]).abs() > tol {
                            continue;
                        }
                        let path = vec![Point2::new(a[0], a[1]), Point2::new(b[0], b[1])];
                        if (a[2] - z).abs() <= tol && (b[2] - z).abs() <= tol {
                            full.push(path);
                        } else if stock_top
                            .is_some_and(|h| a[2] > *z && a[2] < h && b[2] > *z && b[2] < h)
                        {
                            let region =
                                Region::sweep(&[path], self.radius).map_err(|e| e.to_string())?;
                            result.contact |=
                                region.intersect(&want).map_err(|e| e.to_string())?.area() > 0.;
                        }
                    }
                    (
                        want,
                        Region::sweep(&full, self.radius).map_err(|e| e.to_string())?,
                    )
                }
                Surface::Wall {
                    start: [x, y],
                    end: [u, v],
                    bottom,
                    top,
                } => {
                    let len = (u - x).hypot(v - y);
                    if !checked(&[*x, *y, *u, *v, *bottom, *top, len]) || len <= 0. || top <= bottom
                    {
                        return Err("invalid wall".into());
                    }
                    let (dx, dy) = ((u - x) / len, (v - y) / len);
                    let mut strips = vec![];
                    let project = |p: Xyz| {
                        (
                            (p[0] - x) * dx + (p[1] - y) * dy,
                            (p[1] - y) * dx - (p[0] - x) * dy,
                        )
                    };
                    for [a, b] in &self.feeds {
                        let ((s, d), (t, e)) = (project(*a), project(*b));
                        if d.signum() != e.signum()
                            || (d.abs() - self.radius).abs() > tol
                            || (e.abs() - self.radius).abs() > tol
                        {
                            continue;
                        }
                        let (lo, hi) = (a[2].max(b[2]), a[2].min(b[2]) + self.flute);
                        if lo < hi && s != t {
                            strips.push(rect(s.min(t), lo, s.max(t), hi)?)
                        }
                    }
                    (
                        Region::new(vec![rect(0., *bottom, len, *top)?])
                            .map_err(|e| e.to_string())?,
                        if strips.is_empty() {
                            Region::empty()
                        } else {
                            Region::union_all(strips).map_err(|e| e.to_string())?
                        },
                    )
                }
            };
            if want.is_empty() {
                return Err("empty required surface".into());
            }
            let residual = want.difference(&got).map_err(|e| e.to_string())?;
            result.contact |= got.intersect(&want).map_err(|e| e.to_string())?.area() > 0.;
            result.pieces_covered += usize::from(residual.is_empty());
            result.uncovered_mm2.push(Some(residual.area()));
        }
        if cycle {
            result.unmatched_stations = matched.iter().filter(|x| !**x).count()
        }
        result.covered = result.pieces_covered == result.required && result.unmatched_stations == 0;
        Ok(result)
    }
}
