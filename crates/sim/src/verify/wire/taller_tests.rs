//! #8510 follow-up: untouched stock sections that are empty (a part taller
//! than its stock, or no earlier cut at that region) keep `part.union(stock)`
//! so `judge` preserves `main`'s findings; `cut_sections` subtracts each
//! earlier cut from `part.union(stock)` per region, so an earlier cut at
//! one location never removes material from an untouched body elsewhere.
//! Provenance: our own fixtures matching PR #8585 review probes.

use super::*;
use crate::cl::{MoveKind, PathBuilder};
use crate::geo2d::Loop;
use crate::geometry::Point3;

const K: f64 = 0.2;
const ZS: [f64; 3] = [0.001, 6.0, 11.999];

fn rect_loop(x0: f64, y0: f64, x1: f64, y1: f64) -> Loop {
    Loop::new(vec![Point2::new(x0, y0), Point2::new(x1, y0), Point2::new(x1, y1), Point2::new(x0, y1)]).expect("loop")
}

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Region {
    Region::new(vec![rect_loop(x0, y0, x1, y1)]).expect("region")
}

fn square_loop(h: f64) -> Loop {
    rect_loop(-h, -h, h, h)
}

fn square(h: f64) -> Region {
    rect(-h, -h, h, h)
}

fn path_at(cx: f64, h: f64, start: Point2) -> Toolpath {
    let p = |x: f64, y: f64| Point3::new(x, y, 0.0);
    let mut b = PathBuilder::new(p(start.x, start.y));
    for (x, y) in [(cx - h, 0.0), (cx - h, -h), (cx + h, -h), (cx + h, h), (cx - h, h), (cx - h, 0.0), (start.x, start.y)] {
        b.push(MoveKind::Feed, p(x, y), None);
    }
    b.finish()
}

fn path(h: f64, start: Point2) -> Toolpath {
    path_at(0.0, h, start)
}

fn stock_rows(part: &Region, stocks: [Region; 3]) -> Vec<WireSection> {
    ZS.into_iter().zip(stocks).map(|(z, s)| WireSection { z, part: part.clone(), stock: Some(s), material: None, removed: None }).collect()
}

fn job(side: CutSide, tp: &Toolpath, start: Point2, sections: Vec<WireSection>, cutoff_from: Option<usize>) -> WireVerdict {
    judge(&WireJob {
        path: tp,
        kerf_offset: K,
        skim_offsets: Vec::new(),
        side,
        start: Some(start),
        sections,
        burnout: false,
        cutoff_from,
        capture: true,
        taper: false,
        verify_tol: 0.0,
        taper_chord: false,
    })
}

/// Captured untabbed die plate with untouched empty stock at upper/lower
/// heights (`SSE`, `SEE`, `ESS`) matches `main` and reports `NothingFreed`.
#[test]
fn untouched_partial_stock_keeps_die_plate_nothing_freed() {
    let plate = Region::new(vec![square_loop(15.0), square_loop(5.0)]).expect("plate");
    let s = square(15.0);
    let e = Region::empty();
    let start = Point2::new(0.0, 0.0);
    let tp = path(5.0 - K, start);
    for (label, stocks, expect_z) in [
        ("SSE", [s.clone(), s.clone(), e.clone()], 11.999),
        ("SEE", [s.clone(), e.clone(), e.clone()], 6.0),
        ("ESS", [e.clone(), s.clone(), s.clone()], 0.001),
    ] {
        let v = job(CutSide::Die, &tp, start, stock_rows(&plate, stocks), None);
        assert_eq!(v.findings, vec![WireFinding::NothingFreed { z: expect_z }], "{label}: {v:?}");
    }
}

/// Untouched empty stock (`EEE`, `material: None`) keeps `main`'s
/// `TabsDoNotHold` for a tabbed square punch, while `cut_sections`
/// subtracts earlier cuts from `part.union(stock)` per section.
#[test]
fn untouched_empty_stock_keeps_tabs_finding_and_cut_sections_tracks_removals() {
    let part = square(5.0);
    let e = Region::empty();
    let start = Point2::new(-10.0, 0.0);
    let tp = path(5.0 + K, start);
    // cutoff_from = 6 puts the closing move in the main cut.
    let v_eee = job(CutSide::Punch, &tp, start, stock_rows(&part, [e.clone(), e.clone(), e.clone()]), Some(6));
    assert!(matches!(v_eee.findings.as_slice(), [WireFinding::TabsDoNotHold { z, .. }] if (*z - 0.001).abs() < 1e-9), "{v_eee:?}");

    // Partial prior removal on wide stock: upper empty height keeps the part
    // minus the prior cut (empty only inside the prior cut).
    let prior = PriorCut { name: "P1", path: &tp, kerf_offset: K, skim_offsets: &[], side: CutSide::Punch, taper: false, z_span: (0.0, 12.0) };
    let wide = square(15.0);
    let mut wide_secs = stock_rows(&part, [wide.clone(), wide, e.clone()]);
    cut_sections(&mut wide_secs, &[prior], true).expect("cut_sections wide");
    assert!(wide_secs[0].material.as_ref().is_some_and(|m| !m.is_empty()));
    assert!(wide_secs[2].material.as_ref().is_some_and(Region::is_empty));

    // Prior removal that empties thin-rim stock: upper empty height inside z_span is empty too.
    let thin = square(5.2);
    let mut thin_secs = stock_rows(&part, [thin.clone(), thin, e]);
    let prior_thin = PriorCut { name: "P1", path: &tp, kerf_offset: K, skim_offsets: &[], side: CutSide::Punch, taper: false, z_span: (0.0, 12.0) };
    cut_sections(&mut thin_secs, &[prior_thin], true).expect("cut_sections thin");
    assert!(thin_secs.iter().all(|s| s.material.as_ref().is_some_and(Region::is_empty)));
    let v_thin = job(CutSide::Punch, &tp, start, thin_secs, None);
    assert_eq!(v_thin.findings, vec![WireFinding::NothingFreed { z: 0.001 }], "{v_thin:?}");
}

/// Review 6509971314 BLOCKER: on a stepped stock (base at `Z0..Z2`, boss
/// at `X0` up to `Z12`), an earlier cut at `X0` removes only the boss at
/// `X0` and leaves an untouched body at `X25` intact so a tabbed punch at
/// `X25` still refuses with `TabsDoNotHold`.
#[test]
fn stepped_stock_prior_cut_at_x0_keeps_tabs_refusal_at_x25() {
    let base = rect(-40.0, -30.0, 40.0, 30.0);
    let boss_x0 = square(5.2);
    let body_x25 = rect(20.0, -5.0, 30.0, 5.0);
    let start_x0 = Point2::new(-8.0, 0.0);
    let tp_x0 = path_at(0.0, 5.0 + K, start_x0);
    let prior = PriorCut { name: "Punch1", path: &tp_x0, kerf_offset: K, skim_offsets: &[], side: CutSide::Punch, taper: false, z_span: (0.0, 12.0) };
    let mut secs = vec![
        WireSection { z: 0.001, part: body_x25.clone(), stock: Some(base), material: None, removed: None },
        WireSection { z: 2.001, part: body_x25.clone(), stock: Some(boss_x0.clone()), material: None, removed: None },
        WireSection { z: 11.999, part: body_x25.clone(), stock: Some(boss_x0), material: None, removed: None },
    ];
    cut_sections(&mut secs, &[prior], true).expect("cut_sections stepped");
    assert!(secs[1].stock.as_ref().is_some_and(Region::is_empty));
    assert!(secs[1].material.as_ref().is_some_and(|m| !m.is_empty()));
    let start_x25 = Point2::new(17.0, 0.0);
    // Main cut leaves a tab on the left edge (move 5 jumps across Y-1..1),
    // so the base plate at Z0.001 holds it and only Z2.001 frees the piece.
    let p = |x: f64, y: f64| Point3::new(x, y, 0.0);
    let mut b = PathBuilder::new(p(start_x25.x, start_x25.y));
    let (l, r, bot, top) = (25.0 - (5.0 + K), 25.0 + (5.0 + K), -(5.0 + K), 5.0 + K);
    for (x, y) in [(l, 1.0), (l, top), (r, top), (r, bot), (l, bot), (l, -1.0), (l, 1.0), (start_x25.x, start_x25.y)] {
        b.push(MoveKind::Feed, p(x, y), None);
    }
    let tp_x25 = b.finish();
    let v = job(CutSide::Punch, &tp_x25, start_x25, secs, Some(6));
    assert!(
        matches!(v.findings.as_slice(), [WireFinding::TabsDoNotHold { z, at, .. }] if (*z - 2.001).abs() < 1e-9 && (at.x - 25.0).abs() < 1e-3),
        "{v:?}"
    );
}

fn u_shaped_region() -> Region {
    // 40 x 20 outer box (-20..20, -10..10) with a notch slot x -6..6, y -2..10.
    Region::new(vec![Loop::new(vec![
        Point2::new(-20.0, -10.0),
        Point2::new(20.0, -10.0),
        Point2::new(20.0, 10.0),
        Point2::new(6.0, 10.0),
        Point2::new(6.0, -2.0),
        Point2::new(-6.0, -2.0),
        Point2::new(-6.0, 10.0),
        Point2::new(-20.0, 10.0),
    ])
    .expect("u loop")])
    .expect("u region")
}

fn u_shaped_path() -> Toolpath {
    let p = |x: f64, y: f64| Point3::new(x, y, 0.0);
    let mut b = PathBuilder::new(p(-23.0, -6.0));
    for (x, y) in [
        (-20.0 - K, -6.0),
        (-20.0 - K, -10.0 - K),
        (20.0 + K, -10.0 - K),
        (20.0 + K, 10.0 + K),
        (6.0 - K, 10.0 + K),
        (6.0 - K, -2.0 - K),
        (-6.0 + K, -2.0 - K),
        (-6.0 + K, 10.0 + K),
        (-20.0 - K, 10.0 + K),
        (-20.0 - K, -6.0),
        (-23.0, -6.0),
    ] {
        b.push(MoveKind::Feed, p(x, y), None);
    }
    b.finish()
}

/// Review 8087889881 BLOCKER 1 & 2: a concave (U-shaped) earlier cut removes
/// only what its kerf takes and what its closed outline encloses. An island
/// or separate block in the notch (inside the convex hull, outside the
/// outline) stays in `s.material`.
#[test]
fn concave_prior_cut_keeps_island_and_separate_block_in_its_notch() {
    let tp_u = u_shaped_path();
    let island = rect(-4.0, 1.0, 4.0, 8.0); // 8 x 7 = 56 mm^2
    let prior = PriorCut { name: "U", path: &tp_u, kerf_offset: K, skim_offsets: &[], side: CutSide::Punch, taper: false, z_span: (0.0, 12.0) };

    // BLOCKER 1: uniform shorter stock (empty at Z11.999); island stays in material.
    let wide = rect(-50.0, -30.0, 50.0, 30.0);
    let mut secs = stock_rows(&island, [wide.clone(), wide, Region::empty()]);
    cut_sections(&mut secs, &[prior], true).expect("cut_sections u notch");
    let mat_top = secs[2].material.as_ref().expect("material");
    assert!((mat_top.area() - 56.0).abs() < 1e-2, "expected 56 mm^2 island kept, got {}", mat_top.area());
    // Tabbed punch of the island with cutoff_from still refuses TabsDoNotHold at Z11.999.
    let start_n = Point2::new(-7.0, 4.5);
    let p = |x: f64, y: f64| Point3::new(x, y, 0.0);
    let mut b = PathBuilder::new(p(start_n.x, start_n.y));
    let (l, r, bot, top) = (-4.0 - K, 4.0 + K, 1.0 - K, 8.0 + K);
    for (x, y) in [(l, 4.5), (l, top), (r, top), (r, bot), (l, bot), (l, 3.5), (l, 4.5), (start_n.x, start_n.y)] {
        b.push(MoveKind::Feed, p(x, y), None);
    }
    let tp_n = b.finish();
    let v = job(CutSide::Punch, &tp_n, start_n, secs, Some(6));
    assert!(matches!(v.findings.as_slice(), [WireFinding::TabsDoNotHold { z, .. }] if (*z - 11.999).abs() < 1e-9), "{v:?}");

    // BLOCKER 2: two separate stock blocks; prior U cut never touches the block in the notch.
    let block_n = rect(-4.5, 0.5, 4.5, 8.5);
    let block_far = rect(30.0, -5.0, 45.0, 5.0);
    let two_blocks = block_n.union(&block_far).expect("two blocks");
    let prior2 = PriorCut { name: "U", path: &tp_u, kerf_offset: K, skim_offsets: &[], side: CutSide::Punch, taper: false, z_span: (0.0, 12.0) };
    let mut secs2 = stock_rows(&island, [two_blocks.clone(), two_blocks.clone(), two_blocks]);
    cut_sections(&mut secs2, &[prior2], true).expect("cut_sections two blocks");
    let u_part = u_shaped_region();
    assert!(u_part.area() > 0.0);
    let mat0 = secs2[0].material.as_ref().expect("material");
    let notch_area = mat0.intersect(&block_n).expect("notch intersect").area();
    assert!(notch_area >= 72.0 - 1e-2, "expected untouched notch block (>= 72 mm^2), got {notch_area}");
}

/// Review 8087889881 SHOULD-FIX: with no stock stated (`stock: None`),
/// `cut_sections` still subtracts earlier cuts from `s.part` into
/// `s.material` so a captured second cut in the same opening refuses.
#[test]
fn no_stock_prior_cut_subtracts_from_part_and_refuses_nothing_freed() {
    let part = square(5.0);
    let start = Point2::new(-8.0, 0.0);
    let tp = path(5.0 + K, start);
    let prior = PriorCut { name: "P1", path: &tp, kerf_offset: K, skim_offsets: &[], side: CutSide::Punch, taper: false, z_span: (0.0, 12.0) };
    let mut secs: Vec<WireSection> = ZS.into_iter().map(|z| WireSection { z, part: part.clone(), stock: None, material: None, removed: None }).collect();
    cut_sections(&mut secs, &[prior], true).expect("cut_sections no stock");
    assert!(secs.iter().all(|s| s.material.as_ref().is_some_and(Region::is_empty)));
    let v = job(CutSide::Punch, &tp, start, secs, None);
    assert_eq!(v.findings, vec![WireFinding::NothingFreed { z: 0.001 }], "{v:?}");
}

/// Review 8087889881 NIT: an earlier cut that splits the part above the
/// stock (where `s.stock` is empty) does not trigger the split-plate refusal.
#[test]
fn prior_cut_splitting_part_above_stock_does_not_refuse() {
    let wide_part = rect(-20.0, -10.0, 20.0, 10.0);
    let start = Point2::new(-2.0, -15.0);
    let p = |x: f64, y: f64| Point3::new(x, y, 0.0);
    let mut b = PathBuilder::new(p(start.x, start.y));
    for (x, y) in [(-2.0, -12.0), (2.0, -12.0), (2.0, 12.0), (-2.0, 12.0), (-2.0, -12.0), (start.x, start.y)] {
        b.push(MoveKind::Feed, p(x, y), None);
    }
    let tp_split = b.finish();
    let prior = PriorCut { name: "Split", path: &tp_split, kerf_offset: K, skim_offsets: &[], side: CutSide::Punch, taper: false, z_span: (0.0, 12.0) };
    let mut secs = stock_rows(&wide_part, [rect(-20.0, -10.0, 20.0, 10.0), Region::empty(), Region::empty()]);
    // Only Z11.999 is above stock; run with Z11.999 alone so `closed_follower` only sees the part split.
    let mut top_only = vec![secs.pop().expect("top")];
    cut_sections(&mut top_only, &[prior], true).expect("part split above stock must not refuse");
    assert_eq!(super::slug::components(top_only[0].material.as_ref().expect("mat")).expect("comps").len(), 2);
}

/// Review 8094150156 BLOCKER: a tabbed die cut on `H` (x 15..25, y -5..5)
/// after captured punch `U` must refuse when the tab at (19.33, -5) (width 2)
/// loses steel to `U`, while a tab placed clear of `U` at (22.5, -5) passes.
#[test]
fn tabbed_die_losing_tab_steel_to_prior_cut_is_refused() {
    let tp_u = u_shaped_path();
    let plate = rect(-50.0, -30.0, 50.0, 30.0).difference(&rect(15.0, -5.0, 25.0, 5.0)).expect("plate");
    let stock = rect(-50.0, -30.0, 50.0, 30.0);
    let prior = PriorCut { name: "U", path: &tp_u, kerf_offset: K, skim_offsets: &[], side: CutSide::Punch, taper: false, z_span: (0.0, 12.0) };
    let mut secs = stock_rows(&plate, [stock.clone(), stock.clone(), stock]);
    cut_sections(&mut secs, &[prior], true).expect("cut_sections tabbed die");

    // Tab centred at (19.33, -5) with width 2 (x 18.33..20.33): overlaps U's removed region.
    let p = |x: f64, y: f64| Point3::new(x, y, 0.0);
    let make_die = |tx: f64| {
        let start = Point2::new(tx + 1.0, 0.0);
        let mut b = PathBuilder::new(p(start.x, start.y));
        for (x, y) in [(tx + 1.0, -4.8), (24.8, -4.8), (24.8, 4.8), (15.2, 4.8), (15.2, -4.8), (tx - 1.0, -4.8), (tx + 1.0, -4.8), (start.x, start.y)] {
            b.push(MoveKind::Feed, p(x, y), None);
        }
        (start, b.finish())
    };
    let (s_bad, tp_bad) = make_die(19.33);
    let v_bad = job(CutSide::Die, &tp_bad, s_bad, secs.clone(), Some(6));
    assert!(
        matches!(v_bad.findings.as_slice(), [WireFinding::TabsDoNotHold { z, .. }] if (*z - 0.001).abs() < 1e-9),
        "expected TabsDoNotHold (lost tab steel) at 19.33, got: {v_bad:?}"
    );
    let (s_ok, tp_ok) = make_die(22.5);
    let v_ok = job(CutSide::Die, &tp_ok, s_ok, secs, Some(6));
    assert!(v_ok.findings.is_empty(), "tab clear of U at 22.5 must pass, got: {v_ok:?}");
}

/// Review 8094150156 NIT: an open earlier cut removes only its kerf (not its
/// enclosed interior), and `z_span` leaves sections outside the span untouched.
#[test]
fn open_prior_cut_keeps_enclosed_interior_and_z_span_guard_holds() {
    let stock = square(15.0);
    let part = square(10.0);
    let start = Point2::new(-12.0, 0.0);
    let tp = path(5.0 + K, start);

    // Open cut crossing around the 5 mm square keeps the interior intact.
    let prior_open = PriorCut { name: "OpenLoop", path: &tp, kerf_offset: K, skim_offsets: &[], side: CutSide::Open, taper: false, z_span: (0.0, 12.0) };
    let mut secs_open = stock_rows(&part, [stock.clone(), stock.clone(), stock.clone()]);
    cut_sections(&mut secs_open, &[prior_open], false).expect("cut_sections open");
    assert!(secs_open[0].material.as_ref().expect("mat").contains(Point2::new(0.0, 0.0)), "open cut must keep enclosed interior");

    // Prior cut restricted to z_span (10..12) leaves z=0.001 and z=6.0 intact.
    let prior_hi = PriorCut { name: "HighOnly", path: &tp, kerf_offset: K, skim_offsets: &[], side: CutSide::Punch, taper: false, z_span: (10.0, 12.0) };
    let mut secs_hi = stock_rows(&part, [stock.clone(), stock.clone(), stock]);
    cut_sections(&mut secs_hi, &[prior_hi], false).expect("cut_sections z_span");
    assert!(secs_hi[0].material.as_ref().expect("mat0").contains(Point2::new(0.0, 0.0)), "z=0.001 outside z_span must stay intact");
    assert!(!secs_hi[2].material.as_ref().expect("mat2").contains(Point2::new(0.0, 0.0)), "z=11.999 inside z_span must be cut");
}
