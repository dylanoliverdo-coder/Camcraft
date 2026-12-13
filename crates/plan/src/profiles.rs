//! Provenance: planning replay of parallel wall passes and circular profiles.
//! Return possible associations only. The caller must check these witnesses
//! against the trimmed native face. No area or final-size credit is inferred.
use crate::coverage::{Surface, Work};
use serde::{Deserialize, Serialize};

type P = [f64; 3];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    feeds: Vec<[P; 2]>,
    walls: Vec<Face>,
    radius: f64,
    allowance: f64,
    flute: f64,
    tolerance: f64,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
enum Face {
    Wall {
        start: [f64; 2],
        end: [f64; 2],
        bottom: f64,
        top: f64,
    },
    Cylinder {
        xy: [f64; 2],
        radius: f64,
        internal: bool,
        bottom: f64,
        top: f64,
    },
}

#[derive(Serialize)]
pub struct Witness {
    wall: usize,
    feed: usize,
    /// Points on the model, not on the offset surface.
    points: [P; 2],
}
fn finite(a: &[f64]) -> bool {
    a.iter().all(|v| v.is_finite())
}

impl Profile {
    pub fn witnesses(&self) -> Result<Vec<Witness>, String> {
        let r = self.radius + self.allowance;
        if !finite(&[self.radius, self.allowance, r, self.flute, self.tolerance])
            || self.tolerance < 0.
            || self.tolerance >= self.radius.min(r)
            || self.flute <= 0.
            || self.feeds.iter().flatten().any(|p| !finite(p))
        {
            return Err("invalid feed, flute or wall offset".into());
        }
        let mut rows = vec![];
        for (wall, w) in self.walls.iter().enumerate() {
            let (bottom, top) = match *w {
                Face::Wall {
                    start,
                    end,
                    bottom,
                    top,
                } => {
                    if !finite(&start) || !finite(&end) || start == end {
                        return Err("invalid profile line".into());
                    }
                    (bottom, top)
                }
                Face::Cylinder {
                    xy,
                    radius,
                    bottom,
                    top,
                    ..
                } => {
                    if !finite(&xy) || !radius.is_finite() || radius <= 0. {
                        return Err("invalid profile circle".into());
                    }
                    (bottom, top)
                }
            };
            if !finite(&[bottom, top]) || top <= bottom {
                return Err("invalid wall heights".into());
            }
            for (feed, &[a, b]) in self.feeds.iter().enumerate() {
                let lo = bottom.max(a[2].max(b[2]));
                let hi = top.min(a[2].min(b[2]) + self.flute);
                if lo >= hi || a[..2] == b[..2] {
                    continue;
                }
                let z = lo.midpoint(hi);
                let pair = match *w {
                    Face::Wall { start, end, .. } => {
                        let dx = end[0] - start[0];
                        let dy = end[1] - start[1];
                        let len = dx.hypot(dy);
                        let project = |p: P| {
                            let t = ((p[0] - start[0]) * dx + (p[1] - start[1]) * dy) / len;
                            let side = ((p[1] - start[1]) * dx - (p[0] - start[0]) * dy) / len;
                            (t, side)
                        };
                        let ((s, d), (t, e)) = (project(a), project(b));
                        if (d - r).abs() > self.tolerance || (e - r).abs() > self.tolerance {
                            continue;
                        }
                        let left = s.min(t).max(0.);
                        let right = s.max(t).min(len);
                        if left >= right {
                            continue;
                        }
                        // Delegate strip intersection to the existing coverage check, on
                        // a virtual offset radius. Do not use its completion result.
                        let work = Work {
                            pieces: vec![Surface::Wall {
                                start,
                                end,
                                bottom,
                                top,
                            }],
                            feeds: vec![[a, b]],
                            radius: r,
                            flute: self.flute,
                            tolerance: self.tolerance,
                        };
                        if !work.measure()?.contact {
                            continue;
                        }
                        [left, right].map(|l| [start[0] + l * dx / len, start[1] + l * dy / len, z])
                    }
                    Face::Cylinder {
                        xy,
                        radius,
                        internal,
                        ..
                    } => {
                        let target = if internal { radius - r } else { radius + r };
                        if target <= 0. {
                            continue;
                        }
                        let point = |p: P| {
                            let x = p[0] - xy[0];
                            let y = p[1] - xy[1];
                            let len = x.hypot(y);
                            (len > 0. && (len - target).abs() <= self.tolerance)
                                .then(|| [xy[0] + radius * x / len, xy[1] + radius * y / len, z])
                        };
                        let (Some(x), Some(y)) = (point(a), point(b)) else {
                            continue;
                        };
                        // Reject chords across a bore. Compare the sag with the same
                        // tolerance, never increase the tolerance for a rough pass.
                        let mid = [a[0].midpoint(b[0]), a[1].midpoint(b[1]), z];
                        if point(mid).is_none() {
                            continue;
                        }
                        [x, y]
                    }
                };
                rows.push(Witness {
                    wall,
                    feed,
                    points: pair,
                });
            }
        }
        Ok(rows)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn line() -> Profile {
        Profile {
            radius: 2.,
            allowance: 1.,
            flute: 6.,
            tolerance: 0.005,
            feeds: vec![[[1., 3., 0.], [9., 3., 0.]]],
            walls: vec![Face::Wall {
                start: [0., 0.],
                end: [10., 0.],
                bottom: 0.,
                top: 3.,
            }],
        }
    }
    #[test]
    fn allowance_does_not_relax_the_band() {
        let mut q = line();
        assert_eq!(q.witnesses().unwrap().len(), 1);
        q.allowance = 0.;
        assert!(q.witnesses().unwrap().is_empty());
        q.allowance = 1.;
        q.feeds[0][1][1] += 0.01;
        assert!(q.witnesses().unwrap().is_empty());
    }
    #[test]
    fn internal_circle_needs_a_short_flank_segment_in_depth() {
        let mut q = line();
        q.walls = vec![Face::Cylinder {
            xy: [0., 0.],
            radius: 9.,
            internal: true,
            bottom: 0.,
            top: 3.,
        }];
        q.feeds = vec![[[6., 0., 1.], [5.9999, 0.03, 1.]]];
        assert_eq!(q.witnesses().unwrap().len(), 1);
        q.feeds[0][1] = [-6., 0., 1.];
        assert!(q.witnesses().unwrap().is_empty());
        q.feeds[0][1] = [5.9999, 0.03, 4.];
        assert!(q.witnesses().unwrap().is_empty());
    }
}
