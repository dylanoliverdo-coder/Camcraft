//! #5191: the limits a turning block holds in the words it prints - the
//! tip's sampled path never passes the programmed feed, X Y Z never pass
//! the machine's linear feed, and the path the printed words run stays
//! within the post's tolerance.
//! Provenance: our own tests over our own machine file and post (the
//! sources are named in `haas_wrapped_a.rs`).
//!
//! Gate map (M4.4): covers post::post (haas.cps wrapped A), post::machine
//! (rotary speeds mirror), app::posting (MACHINES registry).

use super::haas_wrapped_a_support::*;
use camcraft_app::cl::MoveKind;
use camcraft_app::post::cnc;
use serde_json::json;

/// Read the control's rounded words and independently sample its linear
/// XYZ/A interpolation in the part frame. Endpoint distance alone misses
/// the bow, even when both stream endpoints are the same world point.
#[test]
fn posted_trajectory_length_obeys_the_feed_even_for_coincident_world_endpoints() {
    for (units, unit_mm, places) in [("mm", 1.0, 1_000.0), ("inch", 25.4, 10_000.0)] {
        for (angle, radius) in [(3.0, 10.0), (-3.0, 10.0), (0.003, 10.0), (3.0, 0.0001)] {
            let feed = 0.1;
            let mut recs = head();
            let mut end = mv(MoveKind::Feed, angle, [0.0, 0.0, radius], Some(feed));
            if let cnc::Record::Move(m) = &mut end {
                m.x = 0.0;
                m.y = 0.0;
                m.z = radius;
            }
            section(&mut recs, "STATIONARY WORLD", vec![mv(MoveKind::Rapid, 0.0, [0.0, 0.0, radius], None), end]);
            let out = run_opts(&mirrored(), &cnc::serialize(&recs), &json!({ "Units": units }));
            assert!(out.warnings.is_empty(), "{:?}", out.warnings);
            let mut xyz0 = [0.0, 0.0, (radius / unit_mm * places).round() / places * unit_mm];
            let mut a0 = 0.0_f64;
            let mut checked = 0;
            for line in out.program.lines() {
                let words: Vec<_> = line.split_whitespace().collect();
                if !words.contains(&"G1") || !words.iter().any(|w| w.starts_with('A')) {
                    continue;
                }
                let mut xyz1 = xyz0;
                for (i, axis) in ['X', 'Y', 'Z'].iter().enumerate() {
                    if let Some(v) = words.iter().find_map(|w| w.strip_prefix(*axis).and_then(|s| s.parse::<f64>().ok())) {
                        xyz1[i] = v * unit_mm;
                    }
                }
                let a1 = tool_angle(line);
                let duration = 1.0 / f_of(line);
                let mut previous = world(a0, xyz0);
                let mut length = 0.0;
                for j in 1..=10_000 {
                    let u = f64::from(j) / 10_000.0;
                    let machine = std::array::from_fn(|i| xyz0[i] + (xyz1[i] - xyz0[i]) * u);
                    let part = world(a0 + (a1 - a0) * u, machine);
                    length += part.iter().zip(previous).map(|(p, q)| (p - q).powi(2)).sum::<f64>().sqrt();
                    previous = part;
                }
                assert!(
                    length / duration <= feed + 1e-9,
                    "{units}, A{angle}, radius {radius}: sampled {length} mm in {duration} min exceeds F{feed}: {line}"
                );
                assert!((a1 - a0).abs() / duration <= A_RATE + 1e-9, "A rate: {line}");
                xyz0 = xyz1;
                a0 = a1;
                checked += 1;
            }
            assert!(checked > 0, "no turning feed: {}", out.program);
        }
    }
}

#[test]
fn a_turning_block_never_drives_x_y_z_past_the_machines_feed() {
    // 335 mm off the axis at the A rate, Y would run about 26,000 mm/min.
    let out = run(&mirrored(), &held_point_stream(335.0));
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let mut xyz0 = [0.0, 0.0, 335.0];
    for l in held_turns(&out.program) {
        let xyz = [word(l, 'X'), word(l, 'Y'), word(l, 'Z')];
        let speed = (0..3).map(|i| (xyz[i] - xyz0[i]).powi(2)).sum::<f64>().sqrt() * f_of(l);
        assert!(speed <= LINEAR_FEED + 1e-9, "X Y Z at {speed} mm/min: {l}\n{}", out.program);
        xyz0 = xyz;
    }
}

#[test]
fn a_turning_move_holds_its_tolerance_in_the_words_it_prints() {
    // Split in 16, the held point bows 0.00498 mm unrounded; the printed
    // words add up to 0.0009 more. The control runs the words.
    let out = run(&mirrored(), &held_point_stream(335.0));
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let (mut xyz0, mut a0) = ([0.0, 0.0, 335.0], 0.0);
    for l in held_turns(&out.program) {
        let (xyz, a) = ([word(l, 'X'), word(l, 'Y'), word(l, 'Z')], tool_angle(l));
        for j in 0..=64 {
            let u = f64::from(j) / 64.0;
            let q = world(a0 + (a - a0) * u, std::array::from_fn(|i| xyz0[i] + (xyz[i] - xyz0[i]) * u));
            let off = (q[0].powi(2) + q[1].powi(2) + (q[2] - 335.0).powi(2)).sqrt();
            assert!(off <= 0.005, "the tip strays {off} mm at {u} of {l}\n{}", out.program);
        }
        (xyz0, a0) = (xyz, a);
    }
}
