//! #8510: an untabbed captured cut whose outline lies fully inside an
//! opening that an earlier cut already removed cuts air and must be
//! refused with NothingFreed instead of passing and posting.
//! Provenance: our own fixtures matching the #8510 repro.

use super::*;

#[test]
fn a_captured_cut_inside_an_earlier_opening_is_refused() {
    let cps = posting::builtin_post_text("Generic ISO Wire EDM").expect("registered");
    let setup = |dx: f64, dy: f64| {
        let (mut h, world) = wire_iso_world();
        let big = camcraft_app::geometry::cube(Point3::new(-20.0, -10.0, 0.0), Point3::new(20.0, 10.0, 12.0));
        let small = camcraft_app::geometry::cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(5.0, 5.0, 12.0));
        h.execute(&world, ImportModel::from_mesh("big", big));
        h.execute(&world, ImportModel::from_mesh("small", small));
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx, dy, dz: 12.0 }, Location::default()).expect("stock"));
        (h, world)
    };
    let captured = |side: WireSide, start: [f64; 2]| {
        let mut p = wire_op(side, Some(start), None);
        if let OpParams::WireContour(w) = &mut p {
            w.capture = true;
        }
        p
    };

    // Case 1: 10 x 10 captured punch inside an earlier 40 x 20 punch opening.
    let (mut h, world) = setup(80.0, 60.0);
    h.execute(&world, CreateOperation::new(&world, "Punch1", "EDM-W025", SrcRef::Entity("big".into()), captured(WireSide::Punch, [-23.0, 0.0])).expect("op1"));
    h.execute(&world, GenerateOperation::new(&world, "Punch1").expect("gen1"));
    h.execute(&world, CreateOperation::new(&world, "Punch2", "EDM-W025", SrcRef::Entity("small".into()), captured(WireSide::Punch, [-8.0, 0.0])).expect("op2"));
    h.execute(&world, GenerateOperation::new(&world, "Punch2").expect("gen2"));
    let problems = posting::verification_gate(&world);
    assert!(
        problems.iter().any(|p| p.starts_with("Punch2: wire the cut frees no material")),
        "expected Punch2 NothingFreed refusal, got: {problems:?}"
    );
    let out = std::env::temp_dir().join(format!("camcraft-8510-inner-{}.nc", std::process::id()));
    let err = posting::post_script(&world, &out, cps).expect_err("air cut must not post");
    let _ = std::fs::remove_file(&out);
    assert!(err.contains("the cut frees no material"), "{err}");

    // Case 2: a second copy of Punch1 in the exact same 40 x 20 opening,
    // both on the wide stock (80 x 60) and on a thin-rim stock (40.4 x 20.4)
    // where Punch1's kerf consumes the entire remaining plate, and for a
    // tabbed copy of Punch1 on that thin-rim stock.
    for (label, dx, dy, op2) in [
        ("wide-captured", 80.0, 60.0, captured(WireSide::Punch, [-23.0, 0.0])),
        ("thin-rim-captured", 40.4, 20.4, captured(WireSide::Punch, [-23.0, 0.0])),
        ("thin-rim-tabbed", 40.4, 20.4, wire_op(WireSide::Punch, Some([-23.0, 0.0]), Some([0.0, -10.0]))),
    ] {
        let (mut h2, world2) = setup(dx, dy);
        h2.execute(&world2, CreateOperation::new(&world2, "Punch1", "EDM-W025", SrcRef::Entity("big".into()), captured(WireSide::Punch, [-23.0, 0.0])).expect("op1"));
        h2.execute(&world2, GenerateOperation::new(&world2, "Punch1").expect("gen1"));
        h2.execute(&world2, CreateOperation::new(&world2, "Punch2", "EDM-W025", SrcRef::Entity("big".into()), op2).expect("op2"));
        h2.execute(&world2, GenerateOperation::new(&world2, "Punch2").expect("gen2"));
        let problems2 = posting::verification_gate(&world2);
        assert!(
            problems2.iter().any(|p| p.starts_with("Punch2: wire the cut frees no material")),
            "{label}: expected Punch2 NothingFreed refusal, got: {problems2:?}"
        );
        let out2 = std::env::temp_dir().join(format!("camcraft-8510-{label}-{}.nc", std::process::id()));
        let err2 = posting::post_script(&world2, &out2, cps).expect_err("air cut must not post");
        let _ = std::fs::remove_file(&out2);
        assert!(err2.contains("the cut frees no material"), "{label}: {err2}");
    }
}

/// #8510 follow-up (PR #8585 review): a part taller than its untouched
/// stock keeps `main`'s `part.union(stock)` verdict at heights above the
/// stock, both alone and with an earlier cut elsewhere; an earlier cut
/// that empties thin-rim stock still refuses a second cut in the opening
/// even when the part stands taller than the stock.
#[test]
fn a_part_taller_than_its_stock_keeps_main_refusal_and_prior_emptying() {
    let cps = posting::builtin_post_text("Generic ISO Wire EDM").expect("registered");
    let setup = |dx: f64, dy: f64, dz: f64| {
        let (mut h, world) = wire_iso_world();
        let big = camcraft_app::geometry::cube(Point3::new(-20.0, -10.0, 0.0), Point3::new(20.0, 10.0, 12.0));
        let small = camcraft_app::geometry::cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(5.0, 5.0, 12.0));
        h.execute(&world, ImportModel::from_mesh("big", big));
        h.execute(&world, ImportModel::from_mesh("small", small));
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx, dy, dz }, Location::default()).expect("stock"));
        (h, world)
    };
    let captured = |side: WireSide, start: [f64; 2]| {
        let mut p = wire_op(side, Some(start), None);
        if let OpParams::WireContour(w) = &mut p {
            w.capture = true;
        }
        p
    };

    // Row 1: no earlier cut, tabbed punch on 40 x 20 x 12 model.
    // H = 12 posts; H = 11, 10, 6 are refused with "the tabs do not hold it".
    let (mut h12, w12) = setup(80.0, 60.0, 12.0);
    h12.execute(&w12, CreateOperation::new(&w12, "Punch1", "EDM-W025", SrcRef::Entity("big".into()), wire_op(WireSide::Punch, Some([-23.0, 0.0]), Some([0.0, -10.0]))).expect("op"));
    h12.execute(&w12, GenerateOperation::new(&w12, "Punch1").expect("gen"));
    assert!(posting::verification_gate(&w12).is_empty(), "H=12 must pass");
    let out12 = std::env::temp_dir().join(format!("camcraft-8510-h12-{}.nc", std::process::id()));
    posting::post_script(&w12, &out12, cps).expect("H=12 must post");
    let _ = std::fs::remove_file(&out12);

    for dz in [11.0, 10.0, 6.0] {
        let (mut h, w) = setup(80.0, 60.0, dz);
        h.execute(&w, CreateOperation::new(&w, "Punch1", "EDM-W025", SrcRef::Entity("big".into()), wire_op(WireSide::Punch, Some([-23.0, 0.0]), Some([0.0, -10.0]))).expect("op"));
        h.execute(&w, GenerateOperation::new(&w, "Punch1").expect("gen"));
        let problems = posting::verification_gate(&w);
        assert!(
            problems.iter().any(|p| p.contains("the tabs do not hold it")),
            "H={dz}: expected TabsDoNotHold refusal, got: {problems:?}"
        );
        let out = std::env::temp_dir().join(format!("camcraft-8510-h{dz}-{}.nc", std::process::id()));
        let err = posting::post_script(&w, &out, cps).expect_err("taller part must not post");
        let _ = std::fs::remove_file(&out);
        assert!(err.contains("the tabs do not hold it"), "H={dz}: {err}");
    }

    // Row 2a: earlier cut elsewhere (10 x 10 captured) + taller tabbed 40 x 20 punch on 80 x 60 x 10.
    // The earlier cut did not empty stock, so Z > 10 keeps `part.union(stock)` and still refuses.
    let (mut hp, wp) = setup(80.0, 60.0, 10.0);
    hp.execute(&wp, CreateOperation::new(&wp, "Punch1", "EDM-W025", SrcRef::Entity("small".into()), captured(WireSide::Punch, [-8.0, 0.0])).expect("op1"));
    hp.execute(&wp, GenerateOperation::new(&wp, "Punch1").expect("gen1"));
    hp.execute(&wp, CreateOperation::new(&wp, "Punch2", "EDM-W025", SrcRef::Entity("big".into()), wire_op(WireSide::Punch, Some([-23.0, 0.0]), Some([0.0, -10.0]))).expect("op2"));
    hp.execute(&wp, GenerateOperation::new(&wp, "Punch2").expect("gen2"));
    let problems = posting::verification_gate(&wp);
    assert!(problems.iter().any(|p| p.contains("the tabs do not hold it")), "prior+taller: {problems:?}");
    let outp = std::env::temp_dir().join(format!("camcraft-8510-prior-taller-{}.nc", std::process::id()));
    let errp = posting::post_script(&wp, &outp, cps).expect_err("prior+taller must not post");
    let _ = std::fs::remove_file(&outp);
    assert!(errp.contains("the tabs do not hold it"), "{errp}");

    // Row 2b: earlier cut empties thin-rim 40.4 x 20.4 x 10 stock under a 12 mm part.
    // Upper empty height inside the prior cut's z_span is marked cut, so Punch2 still refuses.
    let (mut ht, wt) = setup(40.4, 20.4, 10.0);
    ht.execute(&wt, CreateOperation::new(&wt, "Punch1", "EDM-W025", SrcRef::Entity("big".into()), captured(WireSide::Punch, [-23.0, 0.0])).expect("op1"));
    ht.execute(&wt, GenerateOperation::new(&wt, "Punch1").expect("gen1"));
    ht.execute(&wt, CreateOperation::new(&wt, "Punch2", "EDM-W025", SrcRef::Entity("big".into()), captured(WireSide::Punch, [-23.0, 0.0])).expect("op2"));
    ht.execute(&wt, GenerateOperation::new(&wt, "Punch2").expect("gen2"));
    let problemst = posting::verification_gate(&wt);
    assert!(problemst.iter().any(|p| p.starts_with("Punch2: wire the cut frees no material")), "thin+taller: {problemst:?}");
    let outt = std::env::temp_dir().join(format!("camcraft-8510-thin-taller-{}.nc", std::process::id()));
    let errt = posting::post_script(&wt, &outt, cps).expect_err("thin+taller air cut must not post");
    let _ = std::fs::remove_file(&outt);
    assert!(errt.contains("the cut frees no material"), "{errt}");
}

/// Review 6509971314 BLOCKER (first row of worker-1's table): on a
/// stepped model stock (base 80 x 60 from Z0 to Z2, boss 10.4 x 10.4 up
/// to Z12 at X0) with 10 x 10 x 12 bodies at X0 and X25, a captured cut
/// at X0 removes only the boss at X0; a tabbed cut on the untouched body
/// at X25 must still refuse with `TabsDoNotHold` and not post.
#[test]
fn stepped_stock_prior_cut_at_x0_keeps_tabbed_refusal_at_x25() {
    let cps = posting::builtin_post_text("Generic ISO Wire EDM").expect("registered");
    let (mut h, world) = wire_iso_world();
    let body_x0 = camcraft_app::geometry::cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(5.0, 5.0, 12.0));
    let body_x25 = camcraft_app::geometry::cube(Point3::new(20.0, -5.0, 0.0), Point3::new(30.0, 5.0, 12.0));
    let base = camcraft_app::geometry::cube(Point3::new(-40.0, -30.0, 0.0), Point3::new(40.0, 30.0, 2.0));
    let boss = camcraft_app::geometry::cube(Point3::new(-5.2, -5.2, 2.0), Point3::new(5.2, 5.2, 12.0));
    let n_base = base.facets.len();
    let n_boss = boss.facets.len();
    let mut facets = Vec::with_capacity(n_base + n_boss);
    facets.extend_from_slice(&base.facets);
    facets.extend_from_slice(&boss.facets);
    let stepped = camcraft_app::geometry::Mesh {
        facets: facets.into(),
        solids: [0..n_base, n_base..n_base + n_boss].into(),
    };
    h.execute(&world, ImportModel::from_mesh("body_x0", body_x0));
    h.execute(&world, ImportModel::from_mesh("body_x25", body_x25));
    h.execute(&world, ImportModel::from_mesh("stepped_stock", stepped));
    h.execute(&world, SetStock::new(&world, StockShape::FromModel { source: "stepped_stock".into() }, Location::default()).expect("stock"));

    let mut op1 = wire_op(WireSide::Punch, Some([-8.0, 0.0]), None);
    if let OpParams::WireContour(w) = &mut op1 {
        w.capture = true;
    }
    h.execute(&world, CreateOperation::new(&world, "Punch1", "EDM-W025", SrcRef::Entity("body_x0".into()), op1).expect("op1"));
    h.execute(&world, GenerateOperation::new(&world, "Punch1").expect("gen1"));

    let op2 = wire_op(WireSide::Punch, Some([17.0, 0.0]), Some([25.0, -5.0]));
    h.execute(&world, CreateOperation::new(&world, "Punch2", "EDM-W025", SrcRef::Entity("body_x25".into()), op2).expect("op2"));
    h.execute(&world, GenerateOperation::new(&world, "Punch2").expect("gen2"));

    let problems = posting::verification_gate(&world);
    assert!(
        problems.iter().any(|p| p.contains("the tabs do not hold it")),
        "expected Punch2 TabsDoNotHold refusal on stepped stock, got: {problems:?}"
    );
    let out = std::env::temp_dir().join(format!("camcraft-8510-stepped-{}.nc", std::process::id()));
    let err = posting::post_script(&world, &out, cps).expect_err("stepped stock tabbed punch must not post");
    let _ = std::fs::remove_file(&out);
    assert!(err.contains("the tabs do not hold it"), "{err}");
}

fn rounded_rect_pts(x0: f64, y0: f64, x1: f64, y1: f64, r: f64) -> Vec<(f64, f64)> {
    let mut pts = Vec::new();
    for (cx, cy, a0) in [(x1 - r, y1 - r, 0.0_f64), (x0 + r, y1 - r, 90.0), (x0 + r, y0 + r, 180.0), (x1 - r, y0 + r, 270.0)] {
        for s in 0..=30 {
            let t = (a0 + 3.0 * f64::from(s)).to_radians();
            pts.push((cx + r * t.cos(), cy + r * t.sin()));
        }
    }
    pts
}

fn extrude_ccw(pts: &[(f64, f64)], z0: f64, z1: f64) -> Mesh {
    let (cx, cy) = (pts.iter().map(|p| p.0).sum::<f64>() / pts.len() as f64, pts.iter().map(|p| p.1).sum::<f64>() / pts.len() as f64);
    let p = |(x, y): (f64, f64), z: f64| Point3::new(x, y, z);
    let mut f = Vec::with_capacity(pts.len() * 4);
    for i in 0..pts.len() {
        let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
        f.push(Triangle::new(Point3::new(cx, cy, z1), p(a, z1), p(b, z1)));
        f.push(Triangle::new(Point3::new(cx, cy, z0), p(b, z0), p(a, z0)));
        f.push(Triangle::new(p(a, z0), p(b, z0), p(b, z1)));
        f.push(Triangle::new(p(a, z0), p(b, z1), p(a, z1)));
    }
    Mesh::from_facets(f)
}

fn u_mesh() -> Mesh {
    let pts = [(-20.0, -10.0), (20.0, -10.0), (20.0, 10.0), (6.0, 10.0), (6.0, -2.0), (-6.0, -2.0), (-6.0, 10.0), (-20.0, 10.0)];
    let (z0, z1) = (0.0, 12.0);
    let p = |x: f64, y: f64, z: f64| Point3::new(x, y, z);
    let mut f = Vec::new();
    for (x0, y0, x1, y1) in [(-20.0, -10.0, 20.0, -2.0), (-20.0, -2.0, -6.0, 10.0), (6.0, -2.0, 20.0, 10.0)] {
        let (cx, cy) = ((x0 + x1) * 0.5, (y0 + y1) * 0.5);
        for (a, b) in [((x0, y0), (x1, y0)), ((x1, y0), (x1, y1)), ((x1, y1), (x0, y1)), ((x0, y1), (x0, y0))] {
            f.push(Triangle::new(p(cx, cy, z1), p(a.0, a.1, z1), p(b.0, b.1, z1)));
            f.push(Triangle::new(p(cx, cy, z0), p(b.0, b.1, z0), p(a.0, a.1, z0)));
        }
    }
    for i in 0..pts.len() {
        let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
        f.push(Triangle::new(p(a.0, a.1, z0), p(b.0, b.1, z0), p(b.0, b.1, z1)));
        f.push(Triangle::new(p(a.0, a.1, z0), p(b.0, b.1, z1), p(a.0, a.1, z1)));
    }
    Mesh::from_facets(f)
}

/// Review 8096944901 BLOCKER 2: app-level pin that actually fails when the
/// tab-loss block in `slug.rs::scan` is switched off. Die of solid `H`
/// (x 15..25, y -5..5, r1) with a tab at (19.33, -5) after a captured punch
/// of `U` must refuse with `TabsDoNotHold`, while tab (22.5, -5) posts.
#[test]
fn tabbed_die_of_h_after_u_refuses_when_tab_loses_steel() {
    let cps = posting::builtin_post_text("Generic ISO Wire EDM").expect("registered");
    for (label, tab_x, expect_refused) in [("lost-19.33", 19.33, true), ("clear-22.5", 22.5, false)] {
        let (mut h, world) = wire_iso_world();
        h.execute(&world, ImportModel::from_mesh("u", u_mesh()));
        h.execute(&world, ImportModel::from_mesh("h", extrude_ccw(&rounded_rect_pts(15.0, -5.0, 25.0, 5.0, 1.0), 0.0, 12.0)));
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 100.0, dy: 60.0, dz: 12.0 }, Location::default()).expect("stock"));
        let mut op1 = wire_op(WireSide::Punch, Some([-23.0, -6.0]), None);
        if let OpParams::WireContour(w) = &mut op1 {
            w.capture = true;
            w.sharp_corners = true;
        }
        h.execute(&world, CreateOperation::new(&world, "PunchU", "EDM-W025", SrcRef::Entity("u".into()), op1).expect("op1"));
        h.execute(&world, GenerateOperation::new(&world, "PunchU").expect("gen1"));
        let mut op2 = wire_op(WireSide::Die, Some([20.0, 0.0]), Some([tab_x, -5.0]));
        if let OpParams::WireContour(w) = &mut op2 {
            w.sharp_corners = true;
        }
        h.execute(&world, CreateOperation::new(&world, "DieH", "EDM-W025", SrcRef::Entity("h".into()), op2).expect("op2"));
        h.execute(&world, GenerateOperation::new(&world, "DieH").expect("gen2"));
        let problems = posting::verification_gate(&world);
        let out = std::env::temp_dir().join(format!("camcraft-8510-dieh-{label}-{}.nc", std::process::id()));
        let res = posting::post_script(&world, &out, cps);
        let _ = std::fs::remove_file(&out);
        if expect_refused {
            assert!(problems.iter().any(|p| p.contains("the tabs do not hold it")), "{label}: {problems:?}");
            assert!(res.expect_err("lost tab must not post").contains("the tabs do not hold it"), "{label}");
        } else {
            assert!(problems.is_empty(), "{label}: {problems:?}");
            res.expect("clear tab must post");
        }
    }
}

/// Review 8096944901 BLOCKER 1 (both repros): measure loss on the tab steel
/// itself, not on `whole_kerf.difference(&main_kerf)` (which reaches one
/// kerf offset past each end of the tab steel). A tab clearing the earlier
/// cut by 0.01 mm posts; a tab losing 0.01 mm refuses with `TabsDoNotHold`.
#[test]
fn tab_clearance_and_loss_around_earlier_cut() {
    let cps = posting::builtin_post_text("Generic ISO Wire EDM").expect("registered");
    // Repro 1: two bodies 0.3 mm apart; n's cut ends at y = top + 0.33, gap's tab steel is y = 0..2.
    for (label, n_top, expect_refused) in [("repro1-clear-0.01", -0.34, false), ("repro1-lost-0.01", -0.32, true)] {
        let (mut h, world) = wire_iso_world();
        h.execute(&world, ImportModel::from_mesh("n", camcraft_app::geometry::cube(Point3::new(10.0, -12.0, 0.0), Point3::new(19.9, n_top, 12.0))));
        h.execute(&world, ImportModel::from_mesh("gap", extrude_ccw(&rounded_rect_pts(20.2, -5.0, 30.0, 5.0, 1.0), 0.0, 12.0)));
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 100.0, dy: 60.0, dz: 12.0 }, Location::default()).expect("stock"));
        let mut op1 = wire_op(WireSide::Punch, Some([8.0, -6.0]), None);
        if let OpParams::WireContour(w) = &mut op1 {
            w.capture = true;
        }
        h.execute(&world, CreateOperation::new(&world, "PunchN", "EDM-W025", SrcRef::Entity("n".into()), op1).expect("op1"));
        h.execute(&world, GenerateOperation::new(&world, "PunchN").expect("gen1"));
        let op2 = wire_op(WireSide::Punch, Some([33.0, 0.0]), Some([20.2, 1.0]));
        h.execute(&world, CreateOperation::new(&world, "PunchGap", "EDM-W025", SrcRef::Entity("gap".into()), op2).expect("op2"));
        h.execute(&world, GenerateOperation::new(&world, "PunchGap").expect("gen2"));
        let problems = posting::verification_gate(&world);
        let out = std::env::temp_dir().join(format!("camcraft-8510-{label}-{}.nc", std::process::id()));
        let res = posting::post_script(&world, &out, cps);
        let _ = std::fs::remove_file(&out);
        if expect_refused {
            assert!(problems.iter().any(|p| p.contains("the tabs do not hold it")), "{label}: {problems:?}");
            assert!(res.expect_err("0.01 mm tab loss must refuse").contains("the tabs do not hold it"), "{label}");
        } else {
            assert!(problems.is_empty(), "{label}: {problems:?}");
            res.expect("0.01 mm clearance must post");
        }
    }

    // Repro 2: punch of box x 15..25 after captured punch of 40x20 (earlier cut ends at x = 20.33).
    // Tab width 2 picked at (tab_x, -5) puts tab steel at [tab_x - 1, tab_x + 1].
    for (label, tab_x, expect_refused) in [("repro2-clear-0.01", 21.34, false), ("repro2-tangent", 21.33, false), ("repro2-lost-0.01", 21.32, true)] {
        let (mut h, world) = wire_iso_world();
        h.execute(&world, ImportModel::from_mesh("big", camcraft_app::geometry::cube(Point3::new(-20.0, -10.0, 0.0), Point3::new(20.0, 10.0, 12.0))));
        h.execute(&world, ImportModel::from_mesh("box", camcraft_app::geometry::cube(Point3::new(15.0, -5.0, 0.0), Point3::new(25.0, 5.0, 12.0))));
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 100.0, dy: 60.0, dz: 12.0 }, Location::default()).expect("stock"));
        let mut op1 = wire_op(WireSide::Punch, Some([-23.0, 0.0]), None);
        if let OpParams::WireContour(w) = &mut op1 {
            w.capture = true;
        }
        h.execute(&world, CreateOperation::new(&world, "PunchBig", "EDM-W025", SrcRef::Entity("big".into()), op1).expect("op1"));
        h.execute(&world, GenerateOperation::new(&world, "PunchBig").expect("gen1"));
        let op2 = wire_op(WireSide::Punch, Some([28.0, 0.0]), Some([tab_x, -5.0]));
        h.execute(&world, CreateOperation::new(&world, "PunchBox", "EDM-W025", SrcRef::Entity("box".into()), op2).expect("op2"));
        h.execute(&world, GenerateOperation::new(&world, "PunchBox").expect("gen2"));
        let problems = posting::verification_gate(&world);
        let out = std::env::temp_dir().join(format!("camcraft-8510-{label}-{}.nc", std::process::id()));
        let res = posting::post_script(&world, &out, cps);
        let _ = std::fs::remove_file(&out);
        if expect_refused {
            assert!(problems.iter().any(|p| p.contains("the tabs do not hold it")), "{label}: {problems:?}");
            assert!(res.expect_err("0.01 mm tab loss must refuse").contains("the tabs do not hold it"), "{label}");
        } else {
            assert!(problems.is_empty(), "{label}: {problems:?}");
            res.expect("clear/tangent tab must post");
        }
    }
}
