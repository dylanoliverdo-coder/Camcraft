//! Issue #5681: law (d4) reads the real stock where its sliced prism
//! footprint misses it - LiamJDL's skirt of #5681, a 1 mm slab 60 x 60
//! at Z 20.6..21.6 round a 30 x 30 column, which no footprint slice
//! holds. A feed plunge of a tool that is not centre-cutting into the
//! uncut skirt, and a rapid down into it, are convicted and hold the
//! post. The same plunge of a centre-cutting tool, a rapid that stops
//! over the skirt, a plunge where an earlier cut cleared it, and a
//! context that names no thin stock stay clean. A mesh turned inside
//! out still convicts, and the graze bound is pinned.
//!
//! Provenance: our own fixture, specced from the probe on #5681; no
//! vendor material.
//!
//! Gate map: covers camcraft_sim::verify (thin_stock, engine, types).

use camcraft_sim::cl::{Move, MoveKind, Toolpath};
use camcraft_sim::geo2d::{Loop, Point2, Region};
use camcraft_sim::geometry::{Point3, Triangle, cube};
use camcraft_sim::verify::{Mode, ThinStock, ToolGeom, VerifyContext, Warning, verify};

fn rect(h: f64) -> Region {
    let l = Loop::new(vec![Point2::new(-h, -h), Point2::new(h, -h), Point2::new(h, h), Point2::new(-h, h)]);
    match l.and_then(|l| Region::new(vec![l])) {
        Ok(r) => r,
        Err(e) => panic!("rect: {e:?}"),
    }
}

fn at(kind: MoveKind, a: (f64, f64, f64), b: (f64, f64, f64)) -> Move {
    Move {
        rotary: None,
        kind,
        from: Point3::new(a.0, a.1, a.2),
        to: Point3::new(b.0, b.1, b.2),
        feed: if kind == MoveKind::Rapid { None } else { Some(300.0) },
        arc: None,
        axis: None,
    }
}

/// The column and its skirt, as one stock mesh.
fn skirted() -> Vec<Triangle> {
    let mut f = cube(Point3::new(-15.0, -15.0, 0.0), Point3::new(15.0, 15.0, 26.0)).facets.to_vec();
    f.extend(cube(Point3::new(-30.0, -30.0, 20.6), Point3::new(30.0, 30.0, 21.6)).facets.iter().cloned());
    f
}

/// The (d4) convictions of `moves` with a flat D10 tool over the skirted
/// stock, its footprint the column alone; `named` says whether the
/// context names the thin stock.
fn judged(moves: Vec<Move>, center_cutting: bool, named: bool) -> Vec<Warning> {
    judged_on(moves, center_cutting, named, skirted())
}

/// [`judged`] over the stock mesh `facets`.
fn judged_on(moves: Vec<Move>, center_cutting: bool, named: bool, facets: Vec<Triangle>) -> Vec<Warning> {
    let p = Toolpath { moves, cycles: Vec::new(), notes: Vec::new(), comps: Vec::new(), threads: Vec::new(), probes: Vec::new(), breaks: Vec::new(), plasma: None, skipped: 0, lost: Vec::new() };
    let (region, footprint) = (rect(40.0), rect(15.0));
    let missed = match rect(30.0).difference(&footprint) {
        Ok(r) => r,
        Err(e) => panic!("missed: {e:?}"),
    };
    let tool = ToolGeom { radius: 5.0, nose_radius: 0.0, flute_len: 30.0, shank_radius: 5.0, shank_len: 20.0, holder_radius: 5.0, holder_len: 1.0 };
    let cx = VerifyContext {
        region: &region,
        stock: Some(&footprint),
        tool: &tool,
        mode: Mode::Area,
        stock_top_z: 26.0,
        clearance_z: 46.0,
        gouge_tol: 0.01,
        z_tol: 1e-6,
        thin_stock: named.then_some(ThinStock { facets: &facets, missed: Some(&missed), center_cutting }),
        ..Default::default()
    };
    verify(&p, &cx).into_iter().filter(|w| matches!(w, Warning::RapidInStock { .. } | Warning::CenterCutPlunge { .. })).collect()
}

/// The probe's move 1716: the rapid to the plunge height, then the plunge
/// at (15, -20.005) from Z 25 to Z 20.3, the whole disc over the skirt.
fn probe_plunge() -> Vec<Move> {
    vec![
        at(MoveKind::Rapid, (15.0, -20.005, 46.0), (15.0, -20.005, 25.0)),
        at(MoveKind::Plunge, (15.0, -20.005, 25.0), (15.0, -20.005, 20.3)),
    ]
}

#[test]
fn a_face_mill_plunge_into_an_uncut_skirt_holds_the_post() {
    let w = judged(probe_plunge(), false, true);
    assert_eq!(w, vec![Warning::CenterCutPlunge { at: 1 }]);
    assert!(w.iter().all(Warning::blocks_post));
}

#[test]
fn a_rapid_down_into_the_skirt_is_a_rapid_in_stock() {
    let w = judged(vec![at(MoveKind::Rapid, (25.0, 0.0, 46.0), (25.0, 0.0, 20.3))], true, true);
    assert_eq!(w, vec![Warning::RapidInStock { at: 0 }]);
}

/// A centre-cutting tool may plunge into the skirt; a rapid that stops
/// over it, and a context that names no thin stock, judge nothing.
#[test]
fn a_centre_cutting_plunge_and_an_unnamed_skirt_stay_clean() {
    assert!(judged(probe_plunge(), true, true).is_empty());
    assert!(judged(probe_plunge(), false, false).is_empty());
}

/// An earlier feed at the plunge's own depth cleared the disc: the plunge
/// goes down into air.
#[test]
fn a_plunge_where_an_earlier_cut_cleared_the_skirt_is_clean() {
    let mut m = vec![
        at(MoveKind::Rapid, (40.0, -20.005, 46.0), (40.0, -20.005, 20.3)),
        at(MoveKind::Feed, (40.0, -20.005, 20.3), (10.0, -20.005, 20.3)),
        at(MoveKind::Rapid, (10.0, -20.005, 20.3), (10.0, -20.005, 46.0)),
    ];
    m.extend(probe_plunge());
    assert!(judged(m, false, true).is_empty());
}

/// A stock mesh turned inside out (every facet reversed, a common bad
/// import) still reads its metal: the plunge is convicted, never passed.
#[test]
fn an_inside_out_stock_mesh_still_convicts_the_plunge() {
    let inverted: Vec<Triangle> = skirted().into_iter().map(|t| Triangle::new(t.a, t.c, t.b)).collect();
    assert_eq!(judged_on(probe_plunge(), false, true, inverted), vec![Warning::CenterCutPlunge { at: 1 }]);
}

/// The graze bound (0.01 mm): a tip 0.005 mm into the skirt's top is
/// clean, one 0.010 mm into it is convicted.
#[test]
fn a_plunge_that_grazes_the_skirt_top_is_clean_and_a_deeper_one_is_not() {
    let to = |z: f64| {
        vec![
            at(MoveKind::Rapid, (15.0, -20.005, 46.0), (15.0, -20.005, 25.0)),
            at(MoveKind::Plunge, (15.0, -20.005, 25.0), (15.0, -20.005, z)),
        ]
    };
    assert!(judged(to(21.6 - 0.005), false, true).is_empty());
    assert_eq!(judged(to(21.6 - 0.010), false, true), vec![Warning::CenterCutPlunge { at: 1 }]);
}

/// #7469: the stock is a prism - a box, no missed zone. The law still
/// reads every feed descent of a tool that is not centre-cutting against
/// the whole footprint: a plunge into the middle of the stock convicts,
/// a centre-cutting tool's plunge stays clean, and a plunge where an
/// earlier cut cleared the disc stays clean. A rapid is law (d)'s word
/// over the prism footprint, never this law's.
#[test]
fn a_feed_plunge_into_prism_stock_is_read_against_the_whole_stock() {
    let prism = |center_cutting: bool, moves: Vec<Move>| -> Vec<Warning> {
        let facets = skirted();
        let p = Toolpath { moves, cycles: Vec::new(), notes: Vec::new(), comps: Vec::new(), threads: Vec::new(), probes: Vec::new(), breaks: Vec::new(), plasma: None, skipped: 0, lost: Vec::new() };
        let (region, footprint) = (rect(40.0), rect(15.0));
        let tool = ToolGeom { radius: 5.0, nose_radius: 0.0, flute_len: 30.0, shank_radius: 5.0, shank_len: 20.0, holder_radius: 5.0, holder_len: 1.0 };
        let cx = VerifyContext {
            region: &region,
            stock: Some(&footprint),
            tool: &tool,
            mode: Mode::Area,
            stock_top_z: 26.0,
            clearance_z: 46.0,
            gouge_tol: 0.01,
            z_tol: 1e-6,
            thin_stock: Some(ThinStock { facets: &facets, missed: None, center_cutting }),
            ..Default::default()
        };
        verify(&p, &cx).into_iter().filter(|w| matches!(w, Warning::RapidInStock { .. } | Warning::CenterCutPlunge { .. })).collect()
    };
    let dive = || vec![at(MoveKind::Plunge, (0.0, 0.0, 25.0), (0.0, 0.0, 10.0))];
    assert_eq!(prism(false, dive()), vec![Warning::CenterCutPlunge { at: 0 }], "the #7469 dive: a feed down into the middle of a prism stock");
    assert!(prism(true, dive()).is_empty(), "a centre-cutting tool may plunge into the prism stock");
    let cleared = vec![
        at(MoveKind::Feed, (-20.0, 0.0, 10.0), (20.0, 0.0, 10.0)),
        at(MoveKind::Plunge, (0.0, 0.0, 25.0), (0.0, 0.0, 10.0)),
    ];
    assert!(prism(false, cleared).is_empty(), "a plunge where an earlier cut cleared the disc is clean");
}

/// #7469 permission: a plunge into air. A descent that stops above the
/// stock, and one where no facet of the stock stands under its disc,
/// are clean for a tool that is not centre-cutting alike.
#[test]
fn a_face_mill_plunge_into_air_is_clean() {
    let above = vec![at(MoveKind::Plunge, (0.0, 0.0, 46.0), (0.0, 0.0, 30.0))];
    assert!(judged(above, false, true).is_empty(), "a descent that stops above the stock cuts air");
    let beside = vec![at(MoveKind::Plunge, (35.0, 35.0, 25.0), (35.0, 35.0, 10.0))];
    assert!(judged(beside, false, true).is_empty(), "no stock stands under the disc at (35, 35)");
}

/// #7469 pre-check (comment 8084526389): the planner's wall
/// hand-off leaves a sliver at the rim of the wall pass's dive disc, and
/// the feed descent's rim margin (`FEED_RIM_MARGIN`, 0.02 mm) keeps it
/// clear. A D4 (R2) mill, gouge_tol 0.01: the rapid read reaches
/// R - 0.01 = 1.99, the feed read R - 0.02 = 1.98. A thin wall band at
/// radii 1.985..1.999 stands only in the rim annulus outside the margin:
/// the dive posts. The same band reaching in to 1.975 stands under the
/// feed disc's own samples: it convicts. The two rows together pin the
/// margin: removing it (a 1.99 feed read) reddens the first row, and a
/// margin past 0.025 reddens the second.
#[test]
fn a_feed_dive_over_a_rim_sliver_is_clean_and_metal_inside_the_margin_still_convicts() {
    let judged_band = |lo: f64, hi: f64| -> Vec<Warning> {
        let facets = cube(Point3::new(lo, -0.2, 0.0), Point3::new(hi, 0.2, 20.0)).facets.to_vec();
        let p = Toolpath { moves: vec![at(MoveKind::Plunge, (0.0, 0.0, 25.0), (0.0, 0.0, 5.0))], cycles: Vec::new(), notes: Vec::new(), comps: Vec::new(), threads: Vec::new(), probes: Vec::new(), breaks: Vec::new(), plasma: None, skipped: 0, lost: Vec::new() };
        let (region, footprint) = (rect(40.0), rect(8.0));
        let tool = ToolGeom { radius: 2.0, nose_radius: 0.0, flute_len: 30.0, shank_radius: 2.0, shank_len: 20.0, holder_radius: 2.0, holder_len: 1.0 };
        let cx = VerifyContext {
            region: &region,
            stock: Some(&footprint),
            tool: &tool,
            mode: Mode::Area,
            stock_top_z: 20.0,
            clearance_z: 46.0,
            gouge_tol: 0.01,
            z_tol: 1e-6,
            thin_stock: Some(ThinStock { facets: &facets, missed: None, center_cutting: false }),
            ..Default::default()
        };
        verify(&p, &cx).into_iter().filter(|w| matches!(w, Warning::RapidInStock { .. } | Warning::CenterCutPlunge { .. })).collect()
    };
    assert!(judged_band(1.985, 1.999).is_empty(), "the planner's wall-hand-off sliver is not the plunge's fault");
    assert_eq!(judged_band(1.975, 1.999), vec![Warning::CenterCutPlunge { at: 0 }], "real metal inside the rim margin still convicts");
}

/// A rectangular region from its bounds, for the missed-zone pins.
fn strip_region(x0: f64, x1: f64, y0: f64, y1: f64) -> Region {
    let l = Loop::new(vec![Point2::new(x0, y0), Point2::new(x1, y0), Point2::new(x1, y1), Point2::new(x0, y1)]);
    match l.and_then(|l| Region::new(vec![l])) {
        Ok(r) => r,
        Err(e) => panic!("strip: {e:?}"),
    }
}

/// #7469 review: the zone split. The missed zone is read with the
/// rapid's own disc (no rim margin) - main's verdict - and the prism
/// footprint with the margin disc. The rim sliver band (radii
/// 1.985..1.999) that the prism read's margin clears is convicted where
/// the missed zone reaches the disc's rim (the ring-8 sample at
/// (1.99, 0)); a zone the disc never reaches convicts nothing. The
/// same band with `missed: None` stays clean (the pin above).
#[test]
fn the_missed_zone_keeps_main_s_disc_and_a_disc_away_from_it_stays_clean() {
    let facets = cube(Point3::new(1.985, -0.2, 0.0), Point3::new(1.999, 0.2, 20.0)).facets.to_vec();
    let p = Toolpath { moves: vec![at(MoveKind::Plunge, (0.0, 0.0, 25.0), (0.0, 0.0, 5.0))], cycles: Vec::new(), notes: Vec::new(), comps: Vec::new(), threads: Vec::new(), probes: Vec::new(), breaks: Vec::new(), plasma: None, skipped: 0, lost: Vec::new() };
    let (region, footprint) = (rect(40.0), rect(8.0));
    let tool = ToolGeom { radius: 2.0, nose_radius: 0.0, flute_len: 30.0, shank_radius: 2.0, shank_len: 20.0, holder_radius: 2.0, holder_len: 1.0 };
    let judged_with = |missed: &Region| -> Vec<Warning> {
        let cx = VerifyContext {
            region: &region,
            stock: Some(&footprint),
            tool: &tool,
            mode: Mode::Area,
            stock_top_z: 20.0,
            clearance_z: 46.0,
            gouge_tol: 0.01,
            z_tol: 1e-6,
            thin_stock: Some(ThinStock { facets: &facets, missed: Some(missed), center_cutting: false }),
            ..Default::default()
        };
        verify(&p, &cx).into_iter().filter(|w| matches!(w, Warning::RapidInStock { .. } | Warning::CenterCutPlunge { .. })).collect()
    };
    // The strip covers the disc's rim sample at (1.99, 0): main's disc,
    // read without the margin, meets the sliver and convicts.
    let strip = strip_region(1.4, 3.1, -1.0, 1.0);
    assert_eq!(judged_with(&strip), vec![Warning::CenterCutPlunge { at: 0 }], "the missed zone keeps main's disc: the sliver there convicts");
    // A zone the disc never reaches convicts nothing.
    let far = strip_region(10.0, 30.0, -1.0, 1.0);
    assert!(judged_with(&far).is_empty(), "a missed zone the disc stays clear of convicts nothing");
}

/// #9441: the part's own block with a through hole - the issue's
/// fixture at the law's scale. The block X[-15, 15] x Y[-11, 11] x
/// Z[10, 25] with a 7 x 8 hole through it at the centre: four cubes
/// around the gap, one mesh. A vertical line inside the hole crosses
/// no facet (air); a line on a cube crosses its top and its bottom
/// (one metal span). The vertical walls are never crossed by a
/// vertical line, and the JITTER keeps the lines off the cube edges.
fn holed_block() -> Vec<Triangle> {
    let mut f = cube(Point3::new(-15.0, -11.0, 10.0), Point3::new(-3.5, 11.0, 25.0)).facets.to_vec();
    f.extend(cube(Point3::new(3.5, -11.0, 10.0), Point3::new(15.0, 11.0, 25.0)).facets.iter().cloned());
    f.extend(cube(Point3::new(-3.5, -11.0, 10.0), Point3::new(3.5, -4.0, 25.0)).facets.iter().cloned());
    f.extend(cube(Point3::new(-3.5, 4.0, 10.0), Point3::new(3.5, 11.0, 25.0)).facets.iter().cloned());
    f
}

/// The (d4) convictions of `moves` with the issue's D6 tool over the
/// holed block and no missed zone - the #9441 no-stock reading: the
/// part's own facets are the metal the law reads.
fn judged_hole(moves: Vec<Move>, center_cutting: bool) -> Vec<Warning> {
    let p = Toolpath { moves, cycles: Vec::new(), notes: Vec::new(), comps: Vec::new(), threads: Vec::new(), probes: Vec::new(), breaks: Vec::new(), plasma: None, skipped: 0, lost: Vec::new() };
    let (region, footprint) = (rect(40.0), rect(15.0));
    let tool = ToolGeom { radius: 3.0, nose_radius: 0.0, flute_len: 15.0, shank_radius: 4.0, shank_len: 40.0, holder_radius: 22.0, holder_len: 35.0 };
    let facets = holed_block();
    let cx = VerifyContext {
        region: &region,
        stock: Some(&footprint),
        tool: &tool,
        mode: Mode::Area,
        stock_top_z: 25.0,
        clearance_z: 46.0,
        gouge_tol: 0.01,
        z_tol: 1e-6,
        thin_stock: Some(ThinStock { facets: &facets, missed: None, center_cutting }),
        ..Default::default()
    };
    verify(&p, &cx).into_iter().filter(|w| matches!(w, Warning::RapidInStock { .. } | Warning::CenterCutPlunge { .. })).collect()
}

/// #9441: with no declared stock the part's own facets are the metal
/// the law reads (missed: None). A feed plunge over the hole's open
/// centre cuts air and stays clean; the same plunge on the block's
/// metal, 1 mm under Top of Part, convicts and holds the post; a
/// centre-cutting tool's plunge over the metal stays clean.
#[test]
fn a_feed_plunge_over_a_hole_reads_air_and_over_metal_convicts() {
    // The issue's feed: from 2 mm above Top of Part (26) down to Top
    // of Part (24), 1 mm of metal standing above it.
    let over_hole = vec![at(MoveKind::Plunge, (0.0, 0.0, 26.0), (0.0, 0.0, 24.0))];
    assert!(judged_hole(over_hole, false).is_empty(), "the hole is open: a plunge over its centre cuts air");
    let on_metal = || vec![at(MoveKind::Plunge, (10.0, 0.0, 26.0), (10.0, 0.0, 24.0))];
    let v = judged_hole(on_metal(), false);
    assert_eq!(v, vec![Warning::CenterCutPlunge { at: 0 }], "the part metal 1 mm above Top of Part convicts the feed plunge");
    assert!(v[0].blocks_post(), "the named refusal holds the post");
    assert!(judged_hole(on_metal(), true).is_empty(), "a centre-cutting tool has an edge at its centre and may plunge into the part metal");
}
