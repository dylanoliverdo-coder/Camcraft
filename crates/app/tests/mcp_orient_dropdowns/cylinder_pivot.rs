//! Provenance: original MCP fixtures pin selected-model alignment scope (#5616).
//! Gate map: covers app::pick::cylinder, app::mcp::align_tools, app::commands::setup_align.

use super::*;

fn cylinder_job(with_far: bool, segments: u32, placed: bool, measure: bool) -> Vec<Value> {
    let mut c = Client::new(&format!("pivot-{with_far}-{segments}-{placed}"));
    let mesh = cylinder(20.0, 10.0, segments);
    c.import("PART", mesh.clone());
    let half = std::f64::consts::FRAC_1_SQRT_2;
    let model_rotation = if placed {
        json!([half, 0.0, 0.0, half])
    } else {
        json!([0.0, 0.0, 0.0, 1.0])
    };
    let position = if placed { [7.0, -3.0, 11.0] } else { [0.0; 3] };
    if placed {
        c.ok(
            "move_model",
            json!({"name": "PART", "position": position, "rotation": model_rotation}),
        );
    }
    c.import(
        "STK",
        cube(
            Point3::new(-22.0, -22.0, -1.0),
            Point3::new(22.0, 22.0, 12.0),
        ),
    );
    if with_far {
        c.import(
            "FAR",
            cube(
                Point3::new(200.0, 0.0, 290.0),
                Point3::new(210.0, 10.0, 300.0),
            ),
        );
    }
    let features = c.ok("list_features", json!({"model": "PART"}));
    let wall = features["patches"]
        .as_array()
        .expect("patches")
        .iter()
        .max_by_key(|p| p["faces"].as_array().map_or(0, Vec::len))
        .expect("wall");
    let pick = json!({"model": "PART", "id": wall["id"]});
    c.ok("add_setup", json!({"name": "S1"}));
    c.ok("set_stock", json!({"from_model": "STK"}));
    c.ok("set_wcs", json!({"origin": [2.0, 3.0, 4.0]}));
    c.ok("add_setup", json!({"name": "S2", "datum_from": "S1"}));

    let mut results = Vec::new();
    for (target, angle, flip) in [("x", 0.0, false), ("y", 21.0, true), ("z", -13.0, false)] {
        let before = [c.saved_setup("S1"), c.saved_setup("S2")];
        let placed = c.ok(
            "align_part_cylinder",
            json!({"pick": pick, "target": target, "angle_deg": angle, "flip": flip}),
        );
        let after = [c.saved_setup("S1"), c.saved_setup("S2")];
        assert_eq!(
            after[1]["part_alignment"]["translation"],
            placed["alignment"]["origin"]
        );
        assert_eq!(
            after[1]["part_alignment"]["rotation"],
            placed["alignment"]["rotation"]
        );
        c.ok("undo", json!({}));
        assert_eq!([c.saved_setup("S1"), c.saved_setup("S2")], before);
        c.ok("redo", json!({}));
        assert_eq!([c.saved_setup("S1"), c.saved_setup("S2")], after);
        let job = c.ok("get_job", json!({}));
        if measure {
            measure_envelope(
                &mesh,
                &model_rotation,
                position,
                &placed["alignment"],
                target,
                segments,
            );
        }
        results.push(json!({
            "alignment": placed["alignment"],
            "wcs": [job["setups"][0]["wcs"], job["setups"][1]["wcs"]],
            "stock_bounds": [job["setups"][0]["stock_bounds"], job["setups"][1]["stock_bounds"]],
        }));
    }
    results
}

#[test]
fn cylinder_alignment_ignores_unrelated_models() {
    let alone = cylinder_job(false, 48, false, false);
    let far = cylinder_job(true, 48, false, false);
    eprintln!("selected cylinder alone: {}", alone[0]["alignment"]);
    eprintln!("selected cylinder with FAR: {}", far[0]["alignment"]);
    assert_eq!(
        far, alone,
        "unrelated model must not move the cylinder alignment or carried setup state"
    );
}

#[test]
fn placed_cylinder_alignment_ignores_unrelated_models() {
    assert_eq!(
        cylinder_job(true, 48, true, false),
        cylinder_job(false, 48, true, false),
        "unrelated models must not change an already placed cylinder's setup frames",
    );
}

fn measure_envelope(
    mesh: &Mesh,
    model_rotation: &Value,
    position: [f64; 3],
    alignment: &Value,
    target: &str,
    segments: u32,
) {
    let translation: [f64; 3] =
        std::array::from_fn(|i| alignment["origin"][i].as_f64().expect("translation"));
    let expected_center = rotated(model_rotation, [0.0, 0.0, 5.0]);
    let expected_center: [f64; 3] = std::array::from_fn(|i| expected_center[i] + position[i]);
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    for triangle in mesh.facets.iter() {
        for vertex in [triangle.a, triangle.b, triangle.c] {
            let model_point = rotated(model_rotation, [vertex.x, vertex.y, vertex.z]);
            let world_point = std::array::from_fn(|i| model_point[i] + position[i]);
            let aligned = rotated(&alignment["rotation"], world_point);
            for i in 0..3 {
                let coordinate = aligned[i] + translation[i];
                min[i] = min[i].min(coordinate);
                max[i] = max[i].max(coordinate);
            }
        }
    }
    let axis = match target {
        "x" => 0,
        "y" => 1,
        "z" => 2,
        _ => unreachable!("test target"),
    };
    let radial_error = 10.0 * (1.0 - (std::f64::consts::PI / segments as f64).cos()) + 1e-7;
    for i in 0..3 {
        let center = (min[i] + max[i]) * 0.5;
        assert!(
            (center - expected_center[i]).abs() < 1e-7,
            "selected cylinder center must remain fixed on {target}: axis {i}, actual {center}, expected {}",
            expected_center[i]
        );
        let half_span = (max[i] - min[i]) * 0.5;
        let (expected, tolerance) = if i == axis {
            (5.0, 1e-7)
        } else {
            (10.0, radial_error)
        };
        assert!(
            (half_span - expected).abs() <= tolerance,
            "landed cylinder envelope on {target}: axis {i}, half-span {half_span}, expected {expected}"
        );
    }
}

#[test]
#[ignore = "app heavy: full-precision placed cylinder world-space envelope projections"]
fn placed_cylinder_envelope_stays_fixed() {
    assert_eq!(
        cylinder_job(true, 1024, true, true),
        cylinder_job(false, 1024, true, true)
    );
}

#[test]
#[ignore = "light lane: reduced placed cylinder envelope projections"]
fn placed_cylinder_envelope_stays_fixed_light() {
    assert_eq!(
        cylinder_job(true, 32, true, true),
        cylinder_job(false, 32, true, true)
    );
}
