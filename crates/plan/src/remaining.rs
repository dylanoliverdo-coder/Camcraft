//! Prefix stock readings for the planner. Provenance: camcraft-sim column and sure cuts.
//! Inputs are millimetres, one registered +Z frame. Segments are independent feeds:
//! never join a retract to the next entry or flatten a posed cut.
use camcraft_sim::{
    cl::{Move, MoveKind},
    geometry::Point3,
    stock::StockShape,
    stock_sim::{Dexel, SimOp, simulate, simulate_sure},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Prefix {
    pub(crate) low: [f64; 3],
    pub(crate) high: [f64; 3],
    /// Null for box, otherwise cylinder axis 0, 1 or 2.
    pub(crate) cylinder: Option<usize>,
    cell: f64,
    probes: Vec<Probe>,
    operations: Vec<Operation>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Probe {
    id: String,
    xy: [f64; 2],
    /// Final through diameter only. Never a tap drill or intermediate diameter.
    through_mm: Option<f64>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Operation {
    axis: [f64; 3],
    radius: f64,
    corner: Option<f64>,
    cone: Option<f64>,
    ball: bool,
    segments: Vec<[[f64; 3]; 2]>,
}
#[derive(Serialize)]
pub struct Reading {
    pub xy: [f64; 2],
    pub through_mm: Option<f64>,
    pub center_z_mm: Option<f64>,
    pub disk_upper_z_mm: Option<f64>,
    pub through: bool,
}
pub type Snapshot = BTreeMap<String, Reading>;
fn point([x, y, z]: [f64; 3]) -> Point3 {
    Point3::new(x, y, z)
}

impl Prefix {
    fn blank(&self) -> Result<Dexel, String> {
        let [x, y, z] = self.low;
        let [u, v, w] = self.high;
        let (a, b, h) = (u - x, v - y, w - z);
        if ![a, b, h, self.cell]
            .iter()
            .all(|d| d.is_finite() && *d > 0.)
        {
            return Err("invalid stock span or spacing".into());
        }
        let close = |l: f64, r: f64| (l - r).abs() <= 1e-8;
        let mut d = match self.cylinder {
            None => return Dexel::block(x, y, u, v, w, self.cell).map_err(|e| e.to_string()),
            Some(2) if close(a, b) => Dexel::from_shape(
                &StockShape::Cylinder {
                    diameter: a,
                    height: h,
                },
                self.cell,
            ),
            Some(0) if close(b, h) => Dexel::laid_cylinder(h, a, true, self.cell),
            Some(1) if close(a, h) => Dexel::laid_cylinder(h, b, false, self.cell),
            _ => return Err("stock extents disagree with cylinder axis".into()),
        }
        .map_err(|e| e.to_string())?;
        d.translate_origin(x - d.x0, y - d.y0, w - d.stock_z);
        Ok(d)
    }
    /// Display readings are samples. Only the second (whole-cell upper) grid
    /// can establish absence of material. Use the enclosing box even for bar
    /// so cylinder rim sampling can never make a station look through.
    pub fn replay(&self) -> Result<Vec<Snapshot>, String> {
        Ok(self.walk(|_| {})?.0)
    }
    pub(crate) fn walk(
        &self,
        mut visit: impl FnMut(&Dexel),
    ) -> Result<(Vec<Snapshot>, Dexel), String> {
        let mut d = self.blank()?;
        visit(&d);
        let [x, y, bottom] = self.low;
        let [u, v, w] = self.high;
        let mut upper = Dexel::block(x, y, u, v, w, self.cell).map_err(|e| e.to_string())?;
        let mut axial = BTreeMap::new();
        let mut rows = vec![self.read(&d, &upper, bottom)?];
        for o in &self.operations {
            if o.axis != [0., 0., 1.]
                || o.segments.is_empty()
                || !(o.radius > 0. && o.radius.is_finite())
                || o.cone.is_some_and(|c| !c.is_finite() || c <= 0.)
                || o.corner
                    .is_some_and(|c| !c.is_finite() || c <= 0. || c >= o.radius)
                || [o.corner.is_some(), o.cone.is_some(), o.ball]
                    .iter()
                    .filter(|b| **b)
                    .count()
                    > 1
                || !o.segments.iter().flatten().flatten().all(|v| v.is_finite())
            {
                return Err("missing feed, non-upright axis or invalid cutter".into());
            }
            let moves = o
                .segments
                .iter()
                .map(|[a, b]| Move::new(MoveKind::Feed, point(*a), point(*b), None))
                .collect::<Vec<_>>();
            let ops = [SimOp {
                moves: &moves,
                radius: o.radius,
                ball: o.ball,
                corner: o.corner,
                cone: o.cone,
            }];
            simulate(&mut d, &ops).map_err(|e| e.to_string())?;
            simulate_sure(&mut upper, &ops).map_err(|e| e.to_string())?;
            let mut next = self.read(&d, &upper, bottom)?;
            for (id, reading) in &mut next {
                if let (Some(diameter), Some(grid)) = (reading.through_mm, reading.disk_upper_z_mm)
                {
                    let z = axial.entry(id.clone()).or_insert(w);
                    *z = (*z).min(axial_top(o, reading.xy, diameter, w)?);
                    let upper = grid.min(*z);
                    reading.disk_upper_z_mm = Some(upper);
                    reading.through = upper <= bottom;
                }
            }
            rows.push(next);
            visit(&d);
        }
        Ok((rows, d))
    }
    fn read(&self, d: &Dexel, upper: &Dexel, bottom: f64) -> Result<Snapshot, String> {
        let mut row = Snapshot::new();
        for p in &self.probes {
            let [x, y] = p.xy;
            if p.id.is_empty()
                || row.contains_key(&p.id)
                || !x.is_finite()
                || !y.is_finite()
                || p.through_mm.is_some_and(|f| !f.is_finite() || f <= 0.)
            {
                return Err("invalid or duplicate stock probe".into());
            }
            let center = d
                .col(camcraft_sim::geo2d::Point2::new(x, y))
                .map(|k| d.top_at(k))
                .filter(|v| v.is_finite() && *v >= bottom);
            let high = p.through_mm.and_then(|dia| {
                let r = dia / 2.;
                if x - r < self.low[0]
                    || x + r > self.high[0]
                    || y - r < self.low[1]
                    || y + r > self.high[1]
                {
                    return None;
                }
                let mut peak = f64::NEG_INFINITY;
                let cell = d.cell;
                let ix = |x: f64| ((x - d.x0) / cell).floor() as usize;
                let iy = |y: f64| ((y - d.y0) / cell).floor() as usize;
                for j in iy(y - r)..=iy(y + r).min(d.ny - 1) {
                    for i in ix(x - r)..=ix(x + r).min(d.nx - 1) {
                        let c = d.center(i, j);
                        let gap = |s: f64| (s.abs() - cell * 0.5).max(0.);
                        if gap(c.x - x).hypot(gap(c.y - y)) <= r + 1e-9 {
                            let h = upper.top_at(j * d.nx + i);
                            if !h.is_finite() {
                                return None;
                            }
                            peak = peak.max(h);
                        }
                    }
                }
                peak.is_finite().then_some(peak)
            });
            row.insert(
                p.id.clone(),
                Reading {
                    xy: p.xy,
                    through_mm: p.through_mm,
                    center_z_mm: center,
                    disk_upper_z_mm: high,
                    through: high.is_some_and(|h| h <= bottom),
                },
            );
        }
        Ok(row)
    }
}
// A tangent drill can never clear a square grid cell straddling the rim.
// For a strictly concentric axial stroke the cutter is rotationally symmetric.
// One inscribed square has corners at the required radius. CamCraft's sure
// height there bounds every radius of the disk. No credit for an offset,
// ramp, interpolation, or a smaller tool from this test.
fn axial_top(o: &Operation, [x, y]: [f64; 2], diameter: f64, raw: f64) -> Result<f64, String> {
    if o.radius < diameter / 2. {
        return Ok(raw);
    }
    let moves = o
        .segments
        .iter()
        .filter(|[a, b]| a[..2] == [x, y] && b[..2] == [x, y])
        .map(|[a, b]| {
            Move::new(
                MoveKind::Feed,
                Point3::new(0., 0., a[2]),
                Point3::new(0., 0., b[2]),
                None,
            )
        })
        .collect::<Vec<_>>();
    if moves.is_empty() {
        return Ok(raw);
    }
    let side = diameter * std::f64::consts::FRAC_1_SQRT_2;
    let r = side / 2.;
    let mut cell = Dexel::block(-r, -r, r, r, raw, side).map_err(|e| e.to_string())?;
    simulate_sure(
        &mut cell,
        &[SimOp {
            moves: &moves,
            radius: o.radius,
            cone: o.cone,
            corner: o.corner,
            ball: o.ball,
        }],
    )
    .map_err(|e| e.to_string())?;
    Ok(cell.top_at(0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn point_breakthrough_is_not_full_diameter() {
        let tool = |z: f64| {
            json!({"radius":3,"axis":[0,0,1],"ball":false,"cone":1.0,
            "segments":[[[0,0,11],[0,0,z]]]})
        };
        let mut p: Prefix =
            serde_json::from_value(json!({"low":[-5,-5,0],"high":[5,5,10],"cell":0.1,
            "probes":[{"id":"h","xy":[0,0],"through_mm":4}],
            "operations":[tool(-0.5),tool(-4.)]}))
            .unwrap();
        let r = p.replay().unwrap();
        assert_eq!(r.len(), 3);
        assert_eq!(r[0]["h"].center_z_mm, Some(10.));
        assert!(!r[1]["h"].through);
        assert!(r[2]["h"].through);
        p.operations[1].radius = 2.;
        assert!(p.replay().unwrap()[2]["h"].through);
        p.operations[1].segments[0][1][0] = 0.05;
        assert!(!p.replay().unwrap()[2]["h"].through);
        p.operations[1].axis = [1., 0., 0.];
        assert!(p.replay().is_err());
    }
    #[test]
    fn round_stock_keeps_its_world_origin() {
        for (axis, high, xy) in [(0, [21, 12, 13], [11, 7]), (2, [11, 12, 23], [6, 7])] {
            let p: Prefix = serde_json::from_value(json!({"low":[1,2,3],"high":high,"cell":0.1,
                "cylinder":axis,"probes":[{"id":"h","xy":xy,"through_mm":2}],"operations":[]}))
            .unwrap();
            let r = p.replay().unwrap();
            assert!((r[0]["h"].center_z_mm.unwrap() - f64::from(high[2])).abs() < 0.01);
            assert!(!r[0]["h"].through);
        }
    }
}
