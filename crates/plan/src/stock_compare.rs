//! Compare a registered, upright stock prefix to a stored binary STL in mm.
//! Provenance: CamCraft stock_sim::part_surface and the existing planning prefix.
//! A top grid cannot test the underside, hidden voids or machine clearance.
use crate::remaining::Prefix;
use camcraft_sim::{
    geometry::{Point3, Triangle},
    stock_sim::{Dexel, part_surface},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::io::Read;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Check {
    prefix: Prefix,
    /// Only an explicit stock-state acceptance tolerance can qualify a comparison.
    tolerance_mm: Option<f64>,
}

// The file suffix is not evidence of its encoding. Stream large triangle soups
// through the same simulator projection, keeping only the upper envelope.
fn projection(
    mut stream: impl Read,
    len: u64,
    d: &Dexel,
    low: [f64; 3],
    high: [f64; 3],
) -> Result<(Vec<f64>, f64), String> {
    let mut outside = 0_f64;
    let mut header = [0u8; 84];
    stream.read_exact(&mut header).map_err(|e| e.to_string())?;
    let mut count = u32::from_le_bytes(std::array::from_fn(|i| header[80 + i])) as usize;
    if count == 0 || count as u64 * 50 + 84 != len {
        return Err("reference is not a complete binary STL".into());
    }
    let mut heights = vec![f64::NEG_INFINITY; d.nx * d.ny];
    let mut buf = vec![0u8; 50 * count.min(262144)];
    while count > 0 {
        let n = count.min(buf.len() / 50);
        stream
            .read_exact(&mut buf[..n * 50])
            .map_err(|e| e.to_string())?;
        let mut batch = Vec::with_capacity(n);
        for record in buf[..n * 50].as_chunks::<50>().0 {
            let coord =
                |i: usize| f64::from(f32::from_le_bytes(std::array::from_fn(|j| record[i + j])));
            let point = |i: usize| Point3::new(coord(i), coord(i + 4), coord(i + 8));
            let t = Triangle::new(point(12), point(24), point(36));
            if ![t.a, t.b, t.c].iter().all(|v| v.is_finite()) {
                return Err("non-finite facet".into());
            }
            for p in [t.a, t.b, t.c] {
                for (i, v) in [p.x, p.y, p.z].into_iter().enumerate() {
                    outside = outside.max(low[i] - v).max(v - high[i]);
                }
            }
            batch.push(t);
        }
        let patch = part_surface(&batch, d.x0, d.y0, d.cell, d.nx, d.ny);
        for (top, z) in heights.iter_mut().zip(patch) {
            *top = top.max(z);
        }
        count -= n;
    }
    if !heights.iter().any(|z| z.is_finite()) {
        return Err("no reference surface on this grid".into());
    }
    Ok((heights, outside))
}

impl Check {
    pub fn run(&self, stream: impl Read, len: u64) -> Result<Value, String> {
        if self.prefix.cylinder.is_some() {
            return Err("comparison requires box stock".into());
        }
        if self.tolerance_mm.is_some_and(|t| !t.is_finite() || t < 0.) {
            return Err("invalid comparison tolerance".into());
        }
        let [_, _, floor] = self.prefix.low;
        let [x1, y1, _] = self.prefix.high;
        let mut previous = Vec::new();
        let mut steps = Vec::new();
        let inside = |d: &Dexel, k: usize| {
            let c = d.center(k % d.nx, k / d.nx);
            c.x < x1 && c.y < y1
        };
        let (snapshots, d) = self.prefix.walk(|d| {
            let mut cells = 0;
            let mut loss = 0.;
            let mut top = f64::NEG_INFINITY;
            for (k, z) in d.tops().enumerate() {
                if !inside(d, k) {
                    continue;
                }
                let h = z.max(floor);
                top = top.max(h);
                if !previous.is_empty() && previous[k] > h {
                    cells += 1;
                    loss += previous[k] - h;
                }
            }
            steps.push(json!({
                "lowered_columns":cells,
                "sampled_removed_mm3":loss*d.cell*d.cell,
                "highest_z_mm":top
            }));
            previous = d.tops().map(|z| z.max(floor)).collect();
        })?;
        if steps.len() < 2 {
            return Err("no operations".into());
        }
        let (reference, outside) = projection(stream, len, &d, self.prefix.low, self.prefix.high)?;
        let mut sample = serde_json::Map::new();
        for (id, p) in &snapshots[0] {
            let [x, y] = p.xy;
            let z = d
                .col(camcraft_sim::geo2d::Point2::new(x, y))
                .filter(|&k| inside(&d, k))
                .map(|k| reference[k])
                .filter(|v| v.is_finite());
            sample.insert(id.clone(), json!(z));
        }
        let (mut cols, mut over, mut present) = (0, 0, 0);
        let mut peak = 0_f64;
        let mut witness = None;
        let mut abs_sum = 0.;
        for (k, &h) in reference.iter().enumerate() {
            if !inside(&d, k) {
                continue;
            }
            if h.is_finite() {
                present += 1;
            }
            let dz = (previous[k] - h.max(floor)).abs();
            cols += 1;
            abs_sum += dz;
            if dz > peak {
                let q = d.center(k % d.nx, k / d.nx);
                peak = dz;
                witness = Some([q.x, q.y, previous[k], h.max(floor)]);
            }
            if self.tolerance_mm.is_some_and(|tol| dz > tol) {
                over += 1;
            }
        }
        if present == 0 {
            return Err("reference grid does not overlap blank".into());
        }
        Ok(
            json!({"pitch_mm":d.cell,"columns":cols,"reference_columns":present,
          "peak_gap_mm":peak,"witness_xy_replay_reference_mm":witness,
          "mean_gap_mm":abs_sum/cols as f64,"tolerance_mm":self.tolerance_mm,
          "columns_over":self.tolerance_mm.map(|_|over),
          "reference_z_mm":sample,"reference_outside_mm":outside,
          "within_top_grid":self.tolerance_mm.map(|tol|over==0 && outside<=tol),
          "operations":steps,"stations":snapshots}),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn square() -> Vec<u8> {
        let mut bytes = vec![0; 80];
        bytes.extend(2_u32.to_le_bytes());
        for xs in [[0., 0., 2., 0., 2., 2.], [0_f32, 0., 2., 2., 0., 2.]] {
            bytes.extend([0; 12]);
            for xy in xs.as_chunks::<2>().0 {
                for v in [xy[0], xy[1], 1.] {
                    bytes.extend(v.to_le_bytes());
                }
            }
            bytes.extend([0; 2]);
        }
        bytes
    }
    #[test]
    fn compares_actual_steps_and_keeps_unknown_limit() {
        let raw = square();
        let test = |z: f64, tol: Option<f64>| {
            let c:Check=serde_json::from_value(json!({"prefix":{"low":[0,0,0],"high":[2,2,3],"cell":0.25,
                "probes":[{"id":"floor","xy":[1,1]}],
                "operations":[{"axis":[0,0,1],"radius":2,"ball":false,"segments":[[[1,1,4],[1,1,z]]]},
                    {"axis":[0,0,1],"radius":2,"ball":false,"segments":[[[1,1,4],[1,1,z]]]}]},
                "tolerance_mm":tol})).unwrap();
            c.run(raw.as_slice(), raw.len() as u64).unwrap()
        };
        let good = test(1., Some(0.01));
        assert_eq!(good["within_top_grid"], true);
        assert_eq!(good["reference_z_mm"]["floor"], 1.0);
        assert_eq!(good["operations"][1]["lowered_columns"], 64);
        assert_eq!(good["operations"][2]["lowered_columns"], 0);
        assert_eq!(test(1.25, Some(0.01))["columns_over"], 64);
        assert_eq!(test(1., None)["within_top_grid"], Value::Null);
        let d = Dexel::block(0., 0., 2., 2., 3., 0.25).unwrap();
        assert!(projection(raw.as_slice(), 100, &d, [0.; 3], [2., 2., 3.]).is_err());
    }

    #[test]
    fn matching_overlap_does_not_excuse_a_displaced_blank() {
        let raw = square();
        let job: Check =
            serde_json::from_value(json!({"prefix":{"low":[0,0,0],"high":[1,2,3],"cell":0.25,
            "probes":[], "operations":[{"axis":[0,0,1],"radius":2,"ball":false,
            "segments":[[[1,1,4],[1,1,1]]]}]},"tolerance_mm":0.01}))
            .unwrap();
        let row = job.run(raw.as_slice(), raw.len() as u64).unwrap();
        assert_eq!(row["columns_over"], 0);
        assert_eq!(row["reference_outside_mm"], 1.0);
        assert_eq!(row["within_top_grid"], false);
    }
}
