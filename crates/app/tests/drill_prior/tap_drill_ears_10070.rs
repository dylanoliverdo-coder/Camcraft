//! #10070, the second review: a lower ear with a drafted wall in a program
//! that the simulation does not judge, and a thread that is less than one
//! pitch deep in its own hole. #10191: a lower ear whose wall leans more.
//!
//! Provenance: ISO 724 and ISO 965-1 sizes; our own fixtures.

use camcraft_app::operation::Tilt;
use camcraft_app::commands::{ImportModel, LoadMachine};
use camcraft_app::machining2d::FaceHoles;

use super::*;

/// The upper ear (z 12 to 20) at D1 of M8, and a lower ear (z 0 to 5) with
/// the radius `foot` at z 0 and `mouth` at z 5.
fn drafted(foot: f64, mouth: f64) -> Vec<Triangle> {
    [(R_M8, R_M8, 12.0, TOP), (foot, mouth, BOTTOM, 5.0)].iter().flat_map(|&(r0, r1, lo, hi)| turned(&[(r0, lo), (18.0, lo), (18.0, hi), (r1, hi), (r0, lo)])).collect()
}

/// The closed `line` of (r, z) pairs turned about the axis, with 96 flats.
fn turned(line: &[(f64, f64)]) -> Vec<Triangle> {
    let p = |(r, z): (f64, f64), k: usize| {
        let a = std::f64::consts::TAU * (k % 96) as f64 / 96.0;
        Point3::new(r * a.cos(), r * a.sin(), z)
    };
    let quads = |k: usize| line.windows(2).flat_map(move |w| [Triangle::new(p(w[0], k), p(w[0], k + 1), p(w[1], k + 1)), Triangle::new(p(w[0], k), p(w[1], k + 1), p(w[1], k))]);
    (0..96).flat_map(quads).collect()
}

/// A 3+2 face of 1 mm on the +X side of the stock: with it the column
/// engine does not judge the program.
fn face_the_side(world: &World, h: &mut History) {
    h.execute(world, AddTool::new(world, "EM", catalog_tool("EM-0800-4FL")).expect("end mill"));
    let params = OpParams::Face {
        floor_stock: 0.0,
        holes: FaceHoles::CutAir,
        blend_turns: false,
        blend_radius: None,
        tilt: Some(Tilt { basis_version: 1, a_deg: 0.0, b_deg: 90.0, origin: [0.0; 3] }),
        stepover: 5.0,
        clearance_z: Height::fixed(40.0),
        cut_z: Height::fixed(19.0),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    };
    h.execute(world, CreateOperation::new(world, "Side", "EM", SrcRef::Stock, params).expect("Side"));
    generate(world, h, "Side");
}

/// What the post answers, on the shipped tilt head.
fn posted(world: &World, h: &mut History) -> Result<camcraft_app::posting::Posted, String> {
    let head = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/machines/tilthead.mch");
    h.execute(world, LoadMachine::from_file(world, &head).expect("tilthead"));
    camcraft_app::posting::post_setup_unwritten(world)
}

#[test]
fn a_drafted_lower_ear_is_refused_where_the_simulation_does_not_judge() {
    let d1 = R_M8;
    // (the lower hole at its foot and at its mouth, the thread's floor, refused)
    for (foot, mouth, low, refused) in [
        (d1 - 0.05, d1, 12.0, true),
        (d1 + 0.03, d1, 12.0, true),
        (d1 + 0.07, d1, 12.0, true),
        (d1, d1 + 0.07, 12.0, true),
        // No vertex is at D1: from inside the band to the size of the drill.
        (d1 - 0.06, d1 + 0.08, 12.0, true),
        (d1 + 0.05, d1 + 0.08, 12.0, true),
        // Straight, and just inside the drill less the band of the thread.
        (3.26, 3.26, 12.0, true),
        (3.265, 3.265, 12.0, true),
        // Drawn for the drill, and a thread in each ear.
        (3.4, 3.4, 12.0, false),
        (d1, d1 + 0.03, 0.0, false),
    ] {
        // The catalog mill does not reach the lower ear, and a tap does.
        let by = if low < 5.0 { By::Tap(8.0, 1.25) } else { By::Mill(R_M8) };
        let (world, mut h) = eared(drafted(foot, mouth), by, 6.8, low);
        let what = format!("a lower hole from {foot:.3} to {mouth:.3}, the thread to {low}");
        assert_eq!(blocking(&world, "Drill1") > 0, refused, "{what}: the drill's own verdict");
        face_the_side(&world, &mut h);
        let why = simulate_document(&world).map(|_| ()).expect_err("a leaning tool is not judged");
        assert!(why.contains("posed moves"), "{why}");
        // The tilt head can refuse the feed of the tap: only the drill counts.
        match posted(&world, &mut h) {
            Ok(p) => assert!(!refused && p.not_judged.is_some_and(|l| l.contains("posed moves")), "{what}: it posts"),
            Err(why) => assert_eq!(why.contains("Drill1"), refused, "{what}: {why}"),
        }
    }
}

#[test]
fn a_thread_of_less_than_one_pitch_is_a_thread_of_its_own_hole() {
    // M8 x 1.25, as `mcp::thread_shallow`: a thread 1 mm deep is cut.
    let chamfer = [(R_M8 + 0.5, TOP), (R_M8, TOP - 0.5), (R_M8, DRILL_FLOOR)];
    for by in [By::Tap(8.0, 1.25), By::Mill(R_M8)] {
        for (what, profile) in [("a straight hole", &straight(R_M8)[..]), ("a chamfered hole", &chamfer[..])] {
            let (world, mut h) = job(block([0.0, 0.0], 18.0, profile, 96), &[Threaded { at: [0.0, 0.0], by }], 6.8, DRILL_FLOOR);
            set_floor(&world, &mut h, TOP - 1.0);
            generate(&world, &mut h, "Drill1");
            generate(&world, &mut h, "Thread0");
            assert_posts(&world, &format!("{what}, {by:?} 1 mm deep"));
        }
        // It is no thread of the ear under it.
        let (world, _) = eared(ears(R_M8, R_M8), by, 6.8, TOP - 1.0);
        assert_refused(&world, &format!("two ears, {by:?} 1 mm deep"));
        assert!(blocking(&world, "Drill1") > 0, "{by:?}: the drill's own verdict");
    }
}

/// An ear from `lo` to `hi` with a hole of the radius `foot` at its low end and
/// `mouth` at its high end.
fn ear((foot, mouth): (f64, f64), lo: f64, hi: f64) -> Vec<Triangle> {
    turned(&[(foot, lo), (18.0, lo), (18.0, hi), (mouth, hi), (foot, lo)])
}

#[test]
fn a_short_thread_of_a_thin_ear_is_no_thread_of_the_ear_under_it() {
    let d1 = R_M8;
    // The rows of the second review: a thin upper ear, z 19 to 20, a lower one
    // up to z 18.8, and a tap that only touches the lower one.
    // (the holes at the foot and at the mouth, the foot of the lower ear, the
    // thread's floor, whether the lower ear is a second model)
    for (upper, lower, foot, low, two) in [
        ((d1, d1), (d1, d1), BOTTOM, 18.7, false),
        ((d1, d1 + 0.03), (d1, d1), BOTTOM, 18.7, false),
        ((d1, d1), (d1 - 0.05, d1), 14.0, 18.6, false),
        ((d1, d1), (d1, d1 + 0.04), 14.0, 18.6, false),
        // The drill does not cut the upper ear, and the tap does.
        ((3.402, 3.402), (d1, d1), BOTTOM, 18.7, false),
        ((3.402, 3.402), (d1, d1), BOTTOM, 18.7, true),
        ((d1, d1), (d1, d1), 14.0, 18.6, true),
    ] {
        let what = format!("upper {upper:?}, lower {lower:?} in a second model: {two}, the thread to {low}");
        let (top, under) = (ear(upper, 19.0, TOP), ear(lower, foot, 18.8));
        for by in [By::Tap(8.0, 1.25), By::Mill(R_M8)] {
            let what = format!("{what}, {by:?}");
            let (world, mut h) = if two {
                let (world, mut h) = eared(top.clone(), by, 6.8, low);
                h.execute(&world, ImportModel::from_mesh("under", Mesh::from_facets(under.clone())));
                generate(&world, &mut h, "Drill1");
                generate(&world, &mut h, "Thread0");
                (world, h)
            } else {
                eared([top.clone(), under.clone()].concat(), by, 6.8, low)
            };
            assert_refused(&world, &what);
            assert!(blocking(&world, "Drill1") > 0, "{what}: the drill's own verdict");
            // With a 3+2 face the verdict of the drill is the only one. The
            // tilt head refuses the feed of the tap before that.
            if matches!(by, By::Mill(_)) {
                face_the_side(&world, &mut h);
                let why = posted(&world, &mut h).map(|_| ()).expect_err(&what);
                assert!(why.contains("Drill1"), "{what}: {why}");
            }
        }
    }
}

#[test]
fn a_short_thread_under_a_counterbore_or_a_countersink_posts() {
    let bore = [(6.0, TOP), (6.0, 15.0), (R_M8, 15.0), (R_M8, DRILL_FLOOR)];
    let sink = [(R_M8 + 3.0, TOP), (R_M8, 17.0), (R_M8, DRILL_FLOOR)];
    for (what, profile, low) in [("a counterbore", &bore[..], 14.0), ("a countersink", &sink[..], 16.0)] {
        let (world, mut h) = job(block([0.0, 0.0], 18.0, profile, 96), &[Threaded { at: [0.0, 0.0], by: By::Tap(8.0, 1.25) }], 6.8, DRILL_FLOOR);
        set_floor(&world, &mut h, low);
        generate(&world, &mut h, "Drill1");
        generate(&world, &mut h, "Thread0");
        assert_eq!(blocking(&world, "Drill1"), 0, "{what}: the drill's own verdict");
        assert_posts(&world, &format!("a thread 1 mm deep under {what}"));
    }
}

#[test]
fn a_steep_relief_under_the_thread_posts() {
    // D1 down to 10, then a wall that gets 0.5 mm wider down to the floor.
    let profile = [(R_M8, TOP), (R_M8, 10.0), (R_M8 + 0.5, DRILL_FLOOR)];
    for by in [By::Tap(8.0, 1.25), By::Mill(R_M8)] {
        let (world, mut h) = job(block([0.0, 0.0], 18.0, &profile, 96), &[Threaded { at: [0.0, 0.0], by }], 6.8, DRILL_FLOOR);
        set_floor(&world, &mut h, 12.0);
        generate(&world, &mut h, "Drill1");
        generate(&world, &mut h, "Thread0");
        assert_posts(&world, &format!("{by:?}"));
    }
}

#[test]
fn a_second_ear_that_has_no_thread_is_refused() {
    let (insert, m8) = (By::Insert(3.0, 0.5, STI), By::Tap(8.0, 1.25));
    // (the job, its holes, the thread, the drill, the thread's floor, refused)
    for (what, r, by, drill, low, held) in [
        ("an insert in the upper ear", 1.5, insert, 3.15, 12.0, true),
        ("an M8 tap through the upper ear", R_M8, m8, 6.8, 8.0, true),
        ("an M8 tap through the two ears", R_M8, m8, 6.8, 0.0, false),
    ] {
        let (world, _) = eared(ears(r, r), by, drill, low);
        if held { assert_refused(&world, what) } else { assert_posts(&world, what) }
        assert_eq!(blocking(&world, "Drill1") > 0, held, "{what}: the drill's own verdict");
    }
}

#[test]
fn a_lower_ear_that_is_drawn_for_the_drill_posts() {
    let (world, _) = eared(ears(R_M8, 3.4), By::Tap(8.0, 1.25), 6.8, 8.0);
    assert_posts(&world, "the lower hole has the size of the drill");
}

/// How much wider a cone with this lean (the Z part of its unit normal) gets
/// in each mm of height.
fn per_mm(lean: f64) -> f64 {
    lean / (1.0 - lean * lean).sqrt()
}

#[test]
fn a_neck_of_a_lower_ear_is_refused_at_each_lean() {
    // #10191: the wall gets down to D1, or near it, at one place only.
    // (the lean, the radius of the neck less D1, the thread's floor, refused)
    for (lean, off, low, refused) in [
        (0.18, 0.0, 12.0, true),
        (0.25, 0.0, 12.0, true),
        (0.30, -0.05, 12.0, true),
        (0.5, 0.0, 12.0, true),
        (0.7, 0.015, 12.0, true),
        (0.9, 0.0, 12.0, true),
        // The same cone with the thread through the two ears.
        (0.25, 0.0, 0.0, false),
        (0.7, 0.0, 0.0, false),
        // Its neck has the size of the drill.
        (0.25, 3.4 - R_M8, 12.0, false),
        (0.7, 3.4 - R_M8, 12.0, false),
    ] {
        let (neck, wide) = (R_M8 + off, 5.0 * per_mm(lean));
        // The neck at the foot, and at the mouth, of the lower ear.
        for (foot, mouth) in [(neck, neck + wide), (neck + wide, neck)] {
            let by = if low < 5.0 { By::Tap(8.0, 1.25) } else { By::Mill(R_M8) };
            let (world, mut h) = eared(drafted(foot, mouth), by, 6.8, low);
            let what = format!("lean {lean}, a lower hole from {foot:.3} to {mouth:.3}, the thread to {low}");
            assert_eq!(blocking(&world, "Drill1") > 0, refused, "{what}: the drill's own verdict");
            if refused {
                assert_refused(&world, &what);
            }
            face_the_side(&world, &mut h);
            match posted(&world, &mut h) {
                Ok(p) => assert!(!refused && p.not_judged.is_some_and(|l| l.contains("posed moves")), "{what}: it posts"),
                // The tilt head can refuse the feed of the tap: only the drill counts.
                Err(why) => assert_eq!(why.contains("Drill1"), refused, "{what}: {why}"),
            }
        }
    }
}

#[test]
fn a_neck_in_a_second_model_is_refused_also_when_it_comes_later() {
    // The upper ear is the part. The cone is a second model that is there
    // before the drill is generated, or that comes after it.
    let (neck, wide) = (R_M8, R_M8 + 5.0 * per_mm(0.5));
    for later in [false, true] {
        let (world, mut h) = eared(ear((R_M8, R_M8), 12.0, TOP), By::Mill(R_M8), 6.8, 12.0);
        assert_eq!(blocking(&world, "Drill1"), 0, "the upper ear alone");
        face_the_side(&world, &mut h);
        assert!(posted(&world, &mut h).is_ok(), "the upper ear alone posts");
        h.execute(&world, ImportModel::from_mesh("under", Mesh::from_facets(ear((neck, wide), BOTTOM, 5.0))));
        if !later {
            generate(&world, &mut h, "Drill1");
            assert!(blocking(&world, "Drill1") > 0, "the drill's own verdict");
        }
        let why = camcraft_app::posting::post_setup_unwritten(&world).map(|_| ()).expect_err("the cone has no thread");
        assert!(why.contains("Drill1"), "it comes later: {later}: {why}");
    }
}

#[test]
fn a_chamfer_at_the_mouth_and_at_the_foot_of_a_threaded_hole_posts() {
    // One ear from z 12 to 20 with a chamfer, `size` wide and `high` high, at
    // each end.
    let both = |size: f64, high: f64| {
        turned(&[(R_M8 + size, 12.0), (18.0, 12.0), (18.0, TOP), (R_M8 + size, TOP), (R_M8, TOP - high), (R_M8, 12.0 + high), (R_M8 + size, 12.0)])
    };
    for (what, size, high) in [("45 degrees", 0.7, 0.7), ("a countersink", 2.0, 2.0), ("30 degrees", 0.5, 0.866), ("60 degrees", 0.866, 0.5)] {
        let (world, mut h) = eared(both(size, high), By::Mill(R_M8), 6.8, 12.0);
        assert_eq!(blocking(&world, "Drill1"), 0, "{what}: the drill's own verdict");
        assert_posts(&world, what);
        face_the_side(&world, &mut h);
        // The verdict of the thread mill has no credit for the chamfer at its
        // mouth, as on `main` before: only the drill counts.
        if let Err(why) = posted(&world, &mut h) {
            assert!(!why.contains("Drill1"), "{what}: {why}");
        }
    }
}

#[test]
fn a_verdict_that_did_not_read_a_leaning_wall_is_asked_again() {
    // A record of one version, and not a value to calculate: the stamp that
    // `main` gave to this job before #10191. A 3+2 program posts on the saved
    // verdict, so a drill that was saved with it must not be fresh.
    let world = one(&straight(R_M8), By::Tap(8.0, 1.25), 6.8, DRILL_FLOOR);
    assert_eq!(drill_status(&world), OpStatus::Ok);
    let e = model::find_by_name(&world, "Drill1").expect("Drill1");
    let mut op = model::operation_of(&world, &e).expect("Drill1");
    op.stamp = Some(GenStamp(12_592_599_584_077_953_185));
    e.entity_view(&world).set(op);
    assert_eq!(drill_status(&world), OpStatus::Stale);
}
