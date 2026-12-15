//! #6780: Detect holes on a 4-corner rectangular plate with a
//! bottom-opening 118° blind bore refuses on Mill (Drill, Bore, Thread)
//! and Mill-Turn (Drill) with the bottom-opening solid-cut note.
//!
//! Provenance: our own synthetic 4-corner rectangular plate and bore;
//! no vendor material consulted.

use camcraft_app::commands::{CreateSetup, History, ImportModel, LoadMachine};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::machine::{AxisLimits, Machine};
use camcraft_app::operation::{self, OpType, SrcRef, seed_params};
use camcraft_app::world::new_world;

const N: usize = 32;
const BORE_R: f64 = 5.0;
const SHOULDER_Z: f64 = 10.0;
const PART_Z: f64 = 20.0;

fn circle(r: f64) -> Vec<(f64, f64)> {
    (0..N)
        .map(|i| {
            let a = std::f64::consts::TAU * i as f64 / N as f64;
            (r * a.cos(), r * a.sin())
        })
        .collect()
}

/// 4-corner 40 × 40 × 20 plate with a D10 bottom-opening 118° blind bore.
fn rect_plate_bottom_bore() -> Mesh {
    let (hx, hy) = (20.0, 20.0);
    let corners = [(hx, hy), (-hx, hy), (-hx, -hy), (hx, -hy)];
    let p3 = |x: f64, y: f64, z: f64| Point3::new(x, y, z);
    let mut m = Vec::new();
    for q in 0..4 {
        let (x0, y0) = corners[q];
        let (x1, y1) = corners[(q + 1) % 4];
        m.push(Triangle::new(p3(x0, y0, 0.0), p3(x1, y1, PART_Z), p3(x0, y0, PART_Z)));
        m.push(Triangle::new(p3(x0, y0, 0.0), p3(x1, y1, 0.0), p3(x1, y1, PART_Z)));
    }
    m.push(Triangle::new(
        p3(corners[0].0, corners[0].1, PART_Z),
        p3(corners[1].0, corners[1].1, PART_Z),
        p3(corners[2].0, corners[2].1, PART_Z),
    ));
    m.push(Triangle::new(
        p3(corners[0].0, corners[0].1, PART_Z),
        p3(corners[2].0, corners[2].1, PART_Z),
        p3(corners[3].0, corners[3].1, PART_Z),
    ));

    let rim = circle(BORE_R);
    let step = N / 4;
    for q in 0..4 {
        let c0 = p3(corners[q].0, corners[q].1, 0.0);
        let c1 = p3(corners[(q + 1) % 4].0, corners[(q + 1) % 4].1, 0.0);
        for k in 0..step {
            let i = q * step + k;
            let j = (i + 1) % N;
            m.push(Triangle::new(p3(rim[i].0, rim[i].1, 0.0), p3(rim[j].0, rim[j].1, 0.0), c0));
        }
        let end_v = rim[((q + 1) * step) % N];
        m.push(Triangle::new(p3(end_v.0, end_v.1, 0.0), c1, c0));
    }

    // Inner bore cylinder wall (normals facing inward toward axis).
    for i in 0..N {
        let j = (i + 1) % N;
        let (a0, a1) = (p3(rim[i].0, rim[i].1, 0.0), p3(rim[j].0, rim[j].1, 0.0));
        let (b0, b1) = (p3(rim[i].0, rim[i].1, SHOULDER_Z), p3(rim[j].0, rim[j].1, SHOULDER_Z));
        m.push(Triangle::new(a0, b0, b1));
        m.push(Triangle::new(a0, b1, a1));
    }

    // 118° drill-point cone closing the inner end at SHOULDER_Z.
    let tip = p3(0.0, 0.0, SHOULDER_Z + BORE_R / 59.0_f64.to_radians().tan());
    for i in 0..N {
        let j = (i + 1) % N;
        m.push(Triangle::new(
            p3(rim[i].0, rim[i].1, SHOULDER_Z),
            p3(rim[j].0, rim[j].1, SHOULDER_Z),
            tip,
        ));
    }
    Mesh::from_facets(m)
}

fn mill_turn_machine() -> Machine {
    Machine {
        model: "TestBench mill-turn".into(),
        kind: Some("mill-turn".into()),
        axes: vec![
            AxisLimits { name: "X".into(), feed: Some(4000.0), ..Default::default() },
            AxisLimits { name: "Y".into(), feed: Some(4000.0), ..Default::default() },
            AxisLimits { name: "Z".into(), feed: Some(4000.0), ..Default::default() },
            AxisLimits { name: "C".into(), rotary: true, axis: Some([0.0, 0.0, 1.0]), feed: Some(3600.0), ..Default::default() },
        ],
        ..Default::default()
    }
}

#[test]
fn detect_holes_on_four_corner_plate_names_bottom_opening_bore_and_refuses() {
    for (use_mill_turn, kinds) in [
        (false, vec![OpType::Drill, OpType::Bore, OpType::Thread]),
        (true, vec![OpType::Drill]),
    ] {
        for kind in kinds {
            let world = new_world();
            let mut h = History::default();
            if use_mill_turn {
                h.execute(&world, LoadMachine::new(&world, "bench.mch".into(), Some(mill_turn_machine())).expect("mill-turn"));
            }
            h.execute(&world, ImportModel::from_mesh("plate", rect_plate_bottom_bore()));
            h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
            let p = seed_params(kind as usize);
            let err = operation::detect_holes(&world, "Op", &p, Some("Setup1"), &SrcRef::Entity("plate".into()))
                .expect_err("bottom-opening blind bore must be refused, never stored");
            assert!(err.contains("opens on the bottom"), "mill_turn={use_mill_turn} kind={kind:?}: {err}");
            assert!(err.contains("cut solid"), "mill_turn={use_mill_turn} kind={kind:?}: {err}");
            assert!(!err.contains("radial hole"), "mill_turn={use_mill_turn} kind={kind:?}: {err}");
            assert!(!err.contains("no turret"), "mill_turn={use_mill_turn} kind={kind:?}: {err}");
        }
    }
}
