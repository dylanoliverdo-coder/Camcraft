//! Sampled-region overlap depth and curved boundary controls (#4649).
//! Gate map: covers app::operation (chamfer_sketch, contour_sketch_pick),
//! app::commands::move_sketch, app::posting.
//! Provenance: synthetic circles, half-disks and planar rigid transforms;
//! sagitta r(1-cos(pi/n)) and Euclidean point-to-segment distance.

use super::*;
use super::overlap::{named_refusal, selection_fixture};
use camcraft_app::commands::MoveSketch;
use camcraft_app::geo2d::Point2;

// Pair depth allowance for fixed-point conversion, Boolean truncation and
// integer round-offset/cleanup rounding and fine arc flattening (rounded up).
// Kept explicit beside the sagitta bound: this is not machining tolerance.
const PAIR_GRID: f64 = 16e-6;

fn circle(x: f64, y: f64, radius: f64, layer: &str) -> String {
    format!("0\nCIRCLE\n8\n{layer}\n10\n{x}\n20\n{y}\n40\n{radius}\n")
}

fn large_stock(world: &World, history: &mut History, radius: f64) {
    if radius > 20.0 {
        run(world, history, SetStock::new(world,
            StockShape::Box { dx: 1000.0, dy: 1000.0, dz: 10.0 }, Location::default()), "large synthetic stock");
    }
}

fn points(world: &World, name: &str) -> Vec<Point2> {
    let (_, sketch) = sketch::find(world, name).expect("profile");
    sketch.data.chains().all().next().expect("closed chain").sample(0.01)
}

fn generate_touch(world: &World, history: &mut History, label: &str, must_post: bool) {
    run(world, history, GenerateOperation::new(world, "Break"), "touching profiles generate");
    let entity = model::find_by_name(world, "Break").expect("operation");
    let cache = model::toolpath_of(world, &entity).expect("touching profiles keep their path");
    assert!(!cache.path.moves.is_empty());
    assert_eq!(cache.path.breaks.len(), 2);
    let blocking: Vec<_> = cache.warnings.iter().filter(|w| w.blocks_post()).collect();
    assert!(blocking.iter().all(|w| matches!(w, camcraft_app::verify::Warning::Crossing { .. })),
        "only the existing crossing check may hold this generated control: {blocking:?}");
    posting::post_set(world, &camcraft_app::schema::PostRef::Named("Haas".into()));
    let result = posting::post_setup_unwritten(world);
    if must_post {
        assert!(blocking.is_empty(), "this fixed clean control must not gain a blocker: {label}: {blocking:?}");
        assert!(!result.expect("clean touching path posts").program.is_empty());
        eprintln!("{label}: generated two rides, no blocking warnings, posted");
    } else {
        assert!(!blocking.is_empty(), "this fixed held control must retain Crossing: {label}");
        let message = result.expect_err("existing crossings must still block normal post").to_string();
        assert!(message.contains("post blocked -") && message.contains("cross in XY at shared depth"), "{message}");
        eprintln!("{label}: generated two rides, unchanged warnings {blocking:?}; {message}");
    }
}

fn midpoint_clearance(points: &[Point2]) -> f64 {
    let crossings = points.iter().zip(points.iter().cycle().skip(1)).take(points.len()).filter(|(a, b)| {
        (a.y > 0.0) != (b.y > 0.0) && a.x - a.y * (b.x - a.x) / (b.y - a.y) > 0.0
    }).count();
    assert_eq!(crossings % 2, 1, "the midpoint is inside each sampled polygon");
    points.iter().zip(points.iter().cycle().skip(1)).take(points.len()).map(|(a, b)| {
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let t = (-(a.x * dx + a.y * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
        (a.x + t * dx).hypot(a.y + t * dy)
    }).fold(f64::INFINITY, f64::min)
}

fn early_refusal_ok(world: &World, history: &mut History, labels: &[String]) -> bool {
    named_refusal(world, history, labels, "sampled boundaries conflict", "curved overlap")
}

fn above_pair_allowance(radius: f64, steps: usize) {
    let mut just_above = false;
    let mut failures = Vec::new();
    let error = radius * (1.0 - (std::f64::consts::PI / steps as f64).cos());
    let pair = 2.0 * error + PAIR_GRID;
    // Sampled overlap depth is twice the intersection's inscribed radius.
    // With equal chord errors e and E=2e+grid, d=E+2e+0.05E
    // leaves a midpoint disk of radius >E/2 after worst chord loss.
    // Actual segment distances below establish that premise without
    // invoking the production predicate. This is not an analytic-curve
    // overlap guarantee: the rule compares sampled depth with E.
    let penetration = pair + 2.0 * error + 0.05 * pair;
    for angle in [0.0_f64, 180.0 / steps as f64, 17.0, 53.0] {
        let (s, c) = angle.to_radians().sin_cos();
        let half = radius - penetration / 2.0;
        for side in [Side::Outside, Side::Auto] {
            let (dir, world, mut history, labels) = selection_fixture(
                &format!("curved-deep-{radius}-{angle}-{side:?}"),
                &circle(-half * c, -half * s, radius, "first"),
                &circle(half * c, half * s, radius, "second"), side, 0.0, 2, false,
            );
            large_stock(&world, &mut history, radius);
            let mut clearance = f64::INFINITY;
            for name in ["rim", "other"] {
                let sampled = points(&world, name);
                assert_eq!(sampled.len(), steps, "actual sampler step count, including cap");
                clearance = clearance.min(midpoint_clearance(&sampled));
            }
            let depth = 2.0 * clearance;
            assert!(depth > pair, "sampled midpoint depth {depth} must exceed pair allowance {pair}");
            just_above |= depth <= 1.06 * pair;
            eprintln!("R{radius}, angle {angle}: n={steps}, e={error}, E={pair}, sampled depth={depth}");
            if !early_refusal_ok(&world, &mut history, &labels) {
                failures.push(format!("R{radius}, angle {angle}, {side:?}"));
            }
            std::fs::remove_dir_all(dir).expect("remove fixture");
        }
    }
    assert!(just_above, "at least one sampled depth is within 6 percent above its allowance");
    assert!(failures.is_empty(), "every sampled depth above allowance needs a named early refusal: {failures:?}");
}

#[test]
fn small_curved_overlap_above_pair_allowance_refuses_at_rotated_sample_phases() {
    above_pair_allowance(4.0, 199);
}

#[test]
fn capped_curved_overlap_above_pair_allowance_refuses_at_rotated_sample_phases() {
    above_pair_allowance(200.0, 1024);
}

#[test]
fn l_shaped_overlap_keeps_its_inscribed_disk_above_the_pair_allowance() {
    let width = 16e-6;
    let disk_radius = (2.0 - 2.0_f64.sqrt()) * width;
    let center_distance = (2.0_f64.sqrt() - 1.0) * width;
    // The overlap is an L with width w. The disk centred at (-a,-a),
    // a=(sqrt(2)-1)w, touches x=-w, y=-w and the concave vertex (0,0):
    // r=w-a=sqrt(2)a=(2-sqrt(2))w. Its radius exceeds G/2 even
    // though a miter erosion would collapse both width-w arms at G/2.
    assert!((disk_radius - (width - center_distance)).abs() < 1e-15);
    assert!((disk_radius - 2.0_f64.sqrt() * center_distance).abs() < 1e-15);
    assert!(disk_radius > PAIR_GRID / 2.0, "round erosion must preserve the overlap's corner disk");
    let a = "0\nLWPOLYLINE\n8\nfirst\n90\n6\n70\n1\n10\n-10\n20\n-10\n10\n10\n20\n-10\n10\n10\n20\n0\n10\n0\n20\n0\n10\n0\n20\n10\n10\n-10\n20\n10\n";
    let b = format!("0\nLWPOLYLINE\n8\nsecond\n90\n4\n70\n1\n10\n{}\n20\n{}\n10\n10\n20\n{}\n10\n10\n20\n10\n10\n{}\n20\n10\n", -width, -width, -width, -width);
    let (dir, world, mut history, labels) = selection_fixture(
        "l-shaped-overlap-disk", a, &b, Side::Outside, 0.0, 2, false,
    );
    let region = |name| camcraft_app::geo2d::Region::new(vec![
        camcraft_app::geo2d::Loop::new(points(&world, name)).expect("sampled closed loop"),
    ]).expect("sampled region");
    let first = region("rim");
    let second = region("other");
    assert!(first.intersect(&second).expect("intersection").area() > 0.0);
    assert!(first.difference(&second).expect("first outside second").area() > 0.0);
    assert!(second.difference(&first).expect("second outside first").area() > 0.0);
    assert!(early_refusal_ok(&world, &mut history, &labels), "L-shaped deep overlap requires both names, no path and no post");
    std::fs::remove_dir_all(dir).expect("remove fixture");
}

#[test]
fn tangent_circles_at_rotated_sample_phases_generate_at_zero_offset() {
    for radius in [4.0, 200.0] {
        for angle in [0.0_f64, 17.0, 53.0] {
            let (s, c) = angle.to_radians().sin_cos();
            for side in [Side::Outside, Side::Auto] {
                let (dir, world, mut history, _) = selection_fixture(
                    &format!("curved-tangent-{radius}-{angle}-{side:?}"),
                    &circle(-radius * c, -radius * s, radius, "first"),
                    &circle(radius * c, radius * s, radius, "second"), side, 0.0, 2, false,
                );
                large_stock(&world, &mut history, radius);
                assert_eq!(generate(&world, &mut history).breaks.len(), 2);
                assert!(!post(&world).is_empty());
                std::fs::remove_dir_all(dir).expect("remove fixture");
            }
        }
    }
}

#[test]
fn turned_partial_edge_t_junction_remains_a_zero_offset_touch() {
    let a = "0\nLWPOLYLINE\n8\nfirst\n90\n4\n70\n1\n10\n-8\n20\n-6\n10\n0\n20\n-6\n10\n0\n20\n6\n10\n-8\n20\n6\n";
    let b = "0\nLWPOLYLINE\n8\nsecond\n90\n4\n70\n1\n10\n0\n20\n-3\n10\n8\n20\n-3\n10\n8\n20\n3\n10\n0\n20\n3\n";
    for angle in [17.0, 53.0] {
        for side in [Side::Outside, Side::Inside, Side::Auto] {
            let (dir, world, mut history, _) = selection_fixture(
                &format!("turned-t-junction-{angle}-{side:?}"), a, b, side, 0.0, 2, false,
            );
            for name in ["rim", "other"] {
                run(&world, &mut history, MoveSketch::new(&world, name, 0.0, 0.0, angle), "turn touching profiles");
            }
            generate_touch(&world, &mut history, &format!("turned T-junction {angle} {side:?}"), false);
            std::fs::remove_dir_all(dir).expect("remove fixture");
        }
    }
}

fn arc(radius: f64, start: f64, end: f64, layer: &str) -> String {
    format!("0\nARC\n8\n{layer}\n10\n0\n20\n0\n40\n{radius}\n50\n{start}\n51\n{end}\n")
}

fn shared_arc_points(world: &World, name: &str) -> Vec<(i64, i64)> {
    let mut pts: Vec<_> = points(world, name).into_iter().filter(|p| (p.x.hypot(p.y) - 4.0).abs() < 1e-8)
        .map(|p| ((p.x * 1e8).round() as i64, (p.y * 1e8).round() as i64)).collect();
    pts.sort_unstable();
    pts.dedup();
    pts
}

#[test]
fn opposite_material_shared_arcs_generate_with_equal_and_unequal_samples() {
    let a = format!("{}0\nLINE\n8\nfirst\n10\n-4\n20\n0\n11\n4\n21\n0\n", arc(4.0, 0.0, 180.0, "first"));
    for split in [false, true] {
        let inner = if split { format!("{}{}", arc(4.0, 0.0, 70.0, "second"), arc(4.0, 70.0, 180.0, "second")) }
            else { arc(4.0, 0.0, 180.0, "second") };
        // The half-disk's material lies below the common R4 arc. The
        // annular half-strip's material lies above it. Only a boundary is
        // shared; splitting that arc changes its chord vertices, not steel.
        let b = format!("{inner}0\nLINE\n8\nsecond\n10\n-4\n20\n0\n11\n-8\n21\n0\n{}0\nLINE\n8\nsecond\n10\n8\n20\n0\n11\n4\n21\n0\n", arc(8.0, 0.0, 180.0, "second"));
        for angle in [0.0, 31.0] {
            for side in [Side::Outside, Side::Auto] {
                let (dir, world, mut history, _) = selection_fixture(
                    &format!("shared-arc-{split}-{angle}-{side:?}"), &a, &b, side, 0.0, 2, false,
                );
                let first = shared_arc_points(&world, "rim");
                let second = shared_arc_points(&world, "other");
                assert!(first.len() > 90 && second.len() > 90, "both contain curved shared samples");
                assert_eq!(first == second, !split, "same or different sampler phases are real fixture properties");
                for name in ["rim", "other"] {
                    run(&world, &mut history, MoveSketch::new(&world, name, 0.0, 0.0, angle), "turn shared arcs");
                }
                let must_post = !split && angle == 31.0;
                generate_touch(&world, &mut history, &format!("shared arc split={split} angle={angle} {side:?}"), must_post);
                std::fs::remove_dir_all(dir).expect("remove fixture");
            }
        }
    }
}

#[test]
fn near_concentric_circle_phase_is_an_explicit_sampled_region_limit() {
    let mut failures = Vec::new();
    for half_step in [false, true] {
        for reverse in [false, true] {
            let case = format!("near-concentric-half-step-{half_step}-reverse-{reverse}");
            let (dir, world, mut history, labels) = selection_fixture(
                &case, &circle(0.0, 0.0, 4.0, "first"), &circle(0.0, 0.0, 3.9999, "second"),
                Side::Outside, 0.0, 2, reverse,
            );
            assert_eq!(points(&world, "rim").len(), 199);
            assert_eq!(points(&world, "other").len(), 199);
            if half_step {
                run(&world, &mut history, MoveSketch::new(&world, "other", 0.0, 0.0, 180.0 / 199.0), "half-step inner circle phase");
                // The authored circles are nested, but these rotated sampled
                // boundaries interpenetrate. This case is explicitly held;
                // it does not claim an analytic nesting classifier.
                if !early_refusal_ok(&world, &mut history, &labels) { failures.push(case); }
            } else {
                run(&world, &mut history, GenerateOperation::new(&world, "Break"), "equal-phase nested circles generate");
                let entity = model::find_by_name(&world, "Break").expect("operation");
                let cache = model::toolpath_of(&world, &entity).expect("two nested rides");
                assert_eq!(cache.path.breaks.len(), 2);
                posting::post_set(&world, &camcraft_app::schema::PostRef::Named("Haas".into()));
                let result = posting::post_setup_unwritten(&world).map(|output| output.program.lines().count());
                eprintln!("{case}: generated two rides; normal post diagnostic {result:?}; no clean-post claim");
            }
            std::fs::remove_dir_all(dir).expect("remove fixture");
        }
    }
    for reverse in [false, true] {
        let case = format!("coincident-circle-control-{reverse}");
        let (dir, world, mut history, labels) = selection_fixture(
            &case, &circle(0.0, 0.0, 4.0, "first"), &circle(0.0, 0.0, 4.0, "second"),
            Side::Outside, 0.0, 2, reverse,
        );
        if !named_refusal(&world, &mut history, &labels, "coincident sampled boundaries", &case) { failures.push(case); }
        std::fs::remove_dir_all(dir).expect("remove fixture");
    }
    assert!(failures.is_empty(), "known phase limit and coincident control need specific named holds: {failures:?}");
}
