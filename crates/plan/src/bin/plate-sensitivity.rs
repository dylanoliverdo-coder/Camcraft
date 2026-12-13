//! Provenance: bench probes of the simulator's real column verdict.
//! A broad straight wall and a broad floor, not a bound on isolated nicks.
use camcraft_geometry::geometry::{Point3, Triangle};
use camcraft_sim::stock_sim::{Dexel, deviate};
use serde_json::{Value, json};

fn plane(x0: f64, x1: f64, z: f64) -> [Triangle; 2] {
    let at = |x, y| Point3::new(x, y, z);
    let (a, b, c, d) = (at(x0, -20.), at(x1, -20.), at(x1, 20.), at(x0, 20.));
    [Triangle::new(a, b, c), Triangle::new(a, c, d)]
}

fn first(cell: f64, tol: f64, phase: f64, wall: bool) -> Result<f64, String> {
    let x0 = (phase - 4.5) * cell;
    let mut target = plane(-20., if wall { 0. } else { 20. }, 0.).to_vec();
    if wall {
        target.extend(plane(0., 20., 1.));
    }
    let radius = 5. * cell;
    for um in 0..=((cell + tol) * 1000.).ceil() as u32 + 3 {
        let delta = um as f64 / 1000.;
        let (x, z) = if wall {
            (-radius + delta, 0.)
        } else {
            (0., -delta)
        };
        let mut s = Dexel::block(x0, -3. * cell, x0 + 8. * cell, 3. * cell, 1., cell)
            .map_err(|e| e.to_string())?;
        s.cut_chord(Point3::new(x, -5., z), Point3::new(x, 5., z), radius);
        if deviate(&s, &target, tol)
            .map_err(|e| e.to_string())?
            .gouge_cells
            > 0
        {
            if um == 0 {
                return Err("control gouged".into());
            }
            return Ok(delta);
        }
    }
    Err("gouge not detected in sweep".into())
}
fn measure((cell, tol): (f64, f64)) -> Result<Value, String> {
    if !(0.001..=1.).contains(&cell) || !(0.0..=1.).contains(&tol) {
        return Err("outside probe range".into());
    }
    let probe = |wall| {
        (0..16)
            .map(|i| first(cell, tol, (f64::from(i) + 0.5) / 16., wall))
            .collect::<Result<Vec<_>, _>>()
    };
    Ok(json!({"cell_mm":cell,"tolerance_mm":tol,"wall_mm":probe(true)?,"floor_mm":probe(false)?}))
}
fn main() -> Result<(), String> {
    let grids: Vec<(f64, f64)> =
        serde_json::from_reader(std::io::stdin()).map_err(|e| e.to_string())?;
    let rows = grids
        .into_iter()
        .map(measure)
        .collect::<Result<Vec<_>, _>>()?;
    println!("{}", json!(rows));
    Ok(())
}

#[test]
fn wall_depends_on_phase_and_floor_on_height() {
    let v = measure((0.2, 0.01)).unwrap();
    assert_ne!(v["wall_mm"][1], v["wall_mm"][10]);
    for i in 0..16 {
        assert_eq!(v["floor_mm"][i], 0.011);
    }
}
