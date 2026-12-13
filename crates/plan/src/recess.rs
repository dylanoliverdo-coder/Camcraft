//! Project opposed planar STEP trims into potential side recesses.
//! Provenance: CamCraft face triangles and geo2d swept regions.
//! Feed overlap is a work association. No access, clearance or completion
//! can be inferred here (a void may be enclosed, or contain an island).
use camcraft_geometry::geo2d::{Loop, Point2, Region};
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Query {
    planes: Vec<Plane>,
    #[serde(default)]
    discs: Vec<Disc>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Plane {
    face: usize,
    z: f64,
    up: bool,
    triangles: Vec<[[f64; 2]; 3]>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Disc {
    radius: f64,
    thickness: f64,
    feeds: Vec<[[f64; 3]; 2]>,
}
#[derive(Serialize)]
pub struct Gap {
    faces: [usize; 2],
    floor: f64,
    roof: f64,
    overlap_mm2: f64,
    feed_indices: Vec<usize>,
}

fn footprint(p: &Plane) -> Result<Region, String> {
    if !p.z.is_finite() || p.triangles.is_empty() || p.face == 0 {
        return Err("missing planar support".into());
    }
    let mut rings = vec![];
    for tri in &p.triangles {
        let mut pts = tri.map(|[x, y]| Point2::new(x, y));
        let [a, b, c] = pts;
        let det = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
        if !det.is_finite() || det == 0. {
            return Err("invalid support triangle".into());
        }
        if det < 0. {
            pts.reverse();
        }
        rings.push(Loop::new(pts.to_vec()).map_err(|e| e.to_string())?);
    }
    Region::union_all(rings).map_err(|e| e.to_string())
}
impl Query {
    pub fn pairs(&self) -> Result<Vec<Gap>, String> {
        let mut result = Vec::new();
        let mut ids = std::collections::BTreeSet::new();
        if self.planes.iter().any(|p| !ids.insert(p.face)) {
            return Err("duplicate planar face".into());
        }
        for d in &self.discs {
            if [d.radius, d.thickness]
                .iter()
                .any(|&x| !x.is_finite() || x <= 0.)
                || d.feeds.iter().flatten().flatten().any(|x| !x.is_finite())
            {
                return Err("invalid disc or feed".into());
            }
        }
        let regions = self
            .planes
            .iter()
            .map(footprint)
            .collect::<Result<Vec<_>, _>>()?;
        for (i, lo) in self.planes.iter().enumerate().filter(|(_, p)| p.up) {
            for (j, hi) in self
                .planes
                .iter()
                .enumerate()
                .filter(|(_, p)| !p.up && p.z > lo.z)
            {
                let mut common = regions[i]
                    .intersect(&regions[j])
                    .map_err(|e| e.to_string())?;
                if common.is_empty() {
                    continue;
                }
                for (k, p) in self.planes.iter().enumerate() {
                    if p.z > lo.z && p.z < hi.z {
                        common = common.difference(&regions[k]).map_err(|e| e.to_string())?;
                    }
                }
                if common.area() <= 0. {
                    continue;
                }
                let mut feed_indices = vec![];
                for (index, d) in self.discs.iter().enumerate() {
                    let paths: Vec<_> = d
                        .feeds
                        .iter()
                        .filter(|[a, b]| {
                            a != b && a[2] == b[2] && lo.z <= a[2] && a[2] + d.thickness <= hi.z
                        })
                        .map(|seg| seg.map(|[x, y, _]| Point2::new(x, y)).to_vec())
                        .collect();
                    if paths.is_empty() {
                        continue;
                    }
                    let sweep = Region::sweep(&paths, d.radius).map_err(|e| e.to_string())?;
                    if sweep.intersect(&common).map_err(|e| e.to_string())?.area() > 0. {
                        feed_indices.push(index);
                    }
                }
                result.push(Gap {
                    faces: [lo.face, hi.face],
                    floor: lo.z,
                    roof: hi.z,
                    overlap_mm2: common.area(),
                    feed_indices,
                });
            }
        }
        Ok(result)
    }
}

#[cfg(test)]
#[path = "recess_tests.rs"]
mod tests;
