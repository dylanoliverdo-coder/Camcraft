//! Provenance: offline measurement of placed solid sections, excluding load and census.
use camcraft_geometry::{geo2d::Point2, geometry::Point3};
use camcraft_motion::drilling::Hole;
use camcraft_plan::floor::Floors;
use serde::Deserialize;
use serde_json::json;
use std::time::Instant;

#[derive(Deserialize)]
struct Model {
    step: String,
    pos: [f64; 3],
    rot: [f64; 4],
    sections: Vec<Section>,
}
#[derive(Deserialize)]
struct Section {
    xy: [f64; 2],
    radius: f64,
    entry_z: f64,
    floor_z: f64,
    through: bool,
    stepped: bool,
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let m: Model = serde_json::from_reader(std::io::stdin().lock())?;
    let [x, y, z] = m.pos;
    let holes: Vec<_> = m
        .sections
        .into_iter()
        .map(|s| Hole {
            xy: Point2::new(s.xy[0], s.xy[1]),
            radius: s.radius,
            entry_z: s.entry_z,
            floor_z: s.floor_z,
            through: s.through,
            stepped: s.stepped,
        })
        .collect();
    let t = Instant::now();
    let bytes = std::fs::read(m.step)?;
    use camcraft_kernel::floor_probe::capture::{Loaded, with_probe};
    with_probe(|| {
        Loaded::read(&bytes, &camcraft_kernel::CancelToken::new(), None)
            .map_err(|e| e.to_string())?
            .retain();
        Ok(())
    })?;
    let import = t.elapsed().as_secs_f64();
    let t = Instant::now();
    let mut floors = Floors::placed(&bytes, Point3::new(x, y, z), m.rot);
    let load = t.elapsed().as_secs_f64();
    let t = Instant::now();
    let rows: Vec<_> = holes
        .iter()
        .map(|h| {
            let start = Instant::now();
            let reading = floors.read(h);
            (reading, start.elapsed().as_secs_f64())
        })
        .collect();
    let seconds = t.elapsed().as_secs_f64();
    println!(
        "{}",
        json!({"import":import,"prep":load,"seconds":seconds,"rows":rows})
    );
    Ok(())
}
