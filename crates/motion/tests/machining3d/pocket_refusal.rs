//! Provenance: original diagnostic regressions from issue #1709 and simple box geometry.
//! Gate map (M4.4): covers camcraft_motion::machining3d.

use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::machining2d::{GenError, PocketStrategy};
use camcraft_motion::machining3d::{Entry3D, Pocket3DParams, pocket3d, pocket3d_offset};

fn boundary() -> Region {
    Region::new(vec![Loop::new(vec![
        Point2::new(-10.0, -10.0),
        Point2::new(10.0, -10.0),
        Point2::new(10.0, 10.0),
        Point2::new(-10.0, 10.0),
    ])
    .unwrap()])
    .unwrap()
}

fn box_facets(min: [f64; 3], max: [f64; 3]) -> Vec<Triangle> {
    let v = |i: usize| {
        Point3::new(
            [min[0], max[0]][i & 1],
            [min[1], max[1]][(i >> 1) & 1],
            [min[2], max[2]][(i >> 2) & 1],
        )
    };
    let quad = |a, b, c, d| [Triangle::new(v(a), v(b), v(c)), Triangle::new(v(a), v(c), v(d))];
    let mut facets = Vec::new();
    facets.extend(quad(4, 5, 7, 6));
    facets.extend(quad(0, 2, 3, 1));
    facets.extend(quad(0, 1, 5, 4));
    facets.extend(quad(2, 6, 7, 3));
    facets.extend(quad(1, 3, 7, 5));
    facets.extend(quad(0, 4, 6, 2));
    facets
}

fn params() -> Pocket3DParams {
    Pocket3DParams {
        pass_start: Default::default(),
        links: camcraft_motion::links::Links::ROUGH3D,
        tool_diameter: 8.0,
        stepover: 3.0,
        stock_to_leave: 0.0,
        clearance_z: 5.0,
        top_z: 0.0,
        bottom_z: -10.0,
        stepdown: 5.0,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        strategy: PocketStrategy::Zigzag,
        retract_z: None,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        optimal_load: camcraft_motion::load::DEFAULT_OPTIMAL_LOAD,
    }
}

fn assert_refusal(facets: &[Triangle], p: &Pocket3DParams, expected: &str) {
    let region = boundary();
    for result in [pocket3d(facets, &region, p), pocket3d_offset(facets, &region, p)] {
        match result {
            Err(GenError::Empty(message)) => assert_eq!(message, expected),
            other => panic!("expected an empty-pocket refusal, got {other:?}"),
        }
    }
}

#[test]
fn filled_pocket_names_the_model() {
    let facets = box_facets([-20.0, -20.0, -20.0], [20.0, 20.0, 5.0]);
    assert_refusal(&facets, &params(), "nothing to cut: the model fills the pocket at every level");
}

#[test]
fn narrow_pocket_names_the_tool() {
    // The model leaves a 6 mm strip within the boundary at every plane.
    let facets = box_facets([-20.0, -20.0, -20.0], [4.0, 20.0, 5.0]);
    assert_refusal(
        &facets,
        &params(),
        "nothing to cut: the open area is too narrow for the 8 mm tool and 0 mm stock to leave at every level",
    );
}

/// #4738: behind a mask, the ladder's "too narrow" reason stays and the
/// "model fills" reason becomes the program's. The first assert reads the
/// ladder's real words, so the two cannot drift apart.
#[test]
fn a_mask_keeps_the_too_narrow_reason() {
    use camcraft_motion::machining3d::{MACHINED_AHEAD, masked_empty};
    let region = boundary();
    let reason = |facets: &[Triangle], masked: bool| match pocket3d(facets, &region, &params()) {
        Err(e) => match masked_empty(e, masked) {
            GenError::Empty(message) => message,
            other => panic!("expected an empty-pocket refusal, got {other:?}"),
        },
        Ok(_) => panic!("expected a refusal"),
    };
    let narrow = box_facets([-20.0, -20.0, -20.0], [4.0, 20.0, 5.0]);
    let filled = box_facets([-20.0, -20.0, -20.0], [20.0, 20.0, 5.0]);
    assert_eq!(reason(&narrow, true), reason(&narrow, false));
    assert!(reason(&narrow, true).contains("too narrow for the 8 mm tool"));
    assert_eq!(reason(&filled, true), MACHINED_AHEAD);
    assert!(reason(&filled, false).contains("the model fills the pocket"));
    // An error of a different kind passes unchanged.
    let other = masked_empty(GenError::Invalid("x".into()), true);
    assert!(matches!(&other, GenError::Invalid(m) if m == "x"), "{other:?}");
}

#[test]
fn stock_allowance_names_the_clearance_needed() {
    // A 10 mm strip fits the tool alone, but not its 2 mm allowance on each side.
    let facets = box_facets([-20.0, -20.0, -20.0], [0.0, 20.0, 5.0]);
    let mut p = params();
    p.stock_to_leave = 2.0;
    assert_refusal(
        &facets,
        &p,
        "nothing to cut: the open area is too narrow for the 8 mm tool and 2 mm stock to leave at every level",
    );
}

/// #6124: the levels above the model cut the whole boundary, and every
/// level that meets the model is too narrow for the tool: the path names
/// that in its own note (the app refuses on it where stock stands beside
/// the model), so it never reads as a clean result.
#[test]
fn only_air_above_the_model_cut_is_named() {
    use camcraft_motion::machining3d::{NO_LEVEL_ON_MODEL, SKIPPED_LEVELS};
    // The 6 mm strip beside the model, under an 8 mm tool, below Z -5.
    let facets = box_facets([-20.0, -20.0, -20.0], [4.0, 20.0, -5.0]);
    let p = Pocket3DParams { stepdown: 2.0, ..params() };
    let region = boundary();
    for result in [pocket3d(&facets, &region, &p), pocket3d_offset(&facets, &region, &p)] {
        let path = result.unwrap_or_else(|e| panic!("the levels above the model cut: {e}"));
        let note = path.notes.iter().find(|n| n.starts_with(NO_LEVEL_ON_MODEL)).unwrap_or_else(|| panic!("named: {:?}", path.notes));
        assert!(note.contains("too narrow for the 8 mm tool"), "{note}");
        assert!(path.notes.iter().any(|n| n.starts_with(SKIPPED_LEVELS)), "{:?}", path.notes);
    }
    // A strip wide enough beside the model cuts there: no such note.
    let wide = box_facets([-20.0, -20.0, -20.0], [-4.0, 20.0, -5.0]);
    for result in [pocket3d(&wide, &region, &p), pocket3d_offset(&wide, &region, &p)] {
        let path = result.unwrap_or_else(|e| panic!("a 14 mm strip cuts: {e}"));
        assert!(path.moves.iter().any(|m| m.to.z < -5.0 - 1e-6), "the levels beside the model cut");
        assert!(!path.notes.iter().any(|n| n.starts_with(NO_LEVEL_ON_MODEL)), "{:?}", path.notes);
    }
}

/// #6124: a level the program ahead already cleared (the mask leaves no
/// centre) counts as cut beside the model, so one deeper level too narrow
/// for the tool keeps only the skipped-level note, never the "cut no level
/// beside the model" note the app refuses on.
#[test]
fn a_level_the_program_ahead_cleared_counts_as_cut_beside_the_model() {
    use camcraft_motion::machining3d::{NO_LEVEL_ON_MODEL, SKIPPED_LEVELS, pocket3d_prev};
    use camcraft_motion::stock_sim::{Columns, Dexel};
    // The model below Z -5 left of X -4 (a 14 mm strip beside it at Z -6
    // and -8), and a step to Z -9 left of X 4 (a 6 mm strip at Z -10).
    let mut facets = box_facets([-20.0, -20.0, -20.0], [-4.0, 20.0, -5.0]);
    facets.extend(box_facets([-4.0, -20.0, -20.0], [4.0, 20.0, -9.0]));
    let p = Pocket3DParams { stepdown: 2.0, ..params() };
    // The op ahead cleared every column right of X -4 down to Z -9.
    let Ok(mut grid) = Dexel::block(-12.0, -12.0, 12.0, 12.0, 1.0, 0.5) else { panic!("dexel") };
    for iy in 0..grid.ny {
        for ix in 0..grid.nx {
            if grid.x0 + (ix as f64 + 0.5) * grid.cell > -4.0 {
                grid.set(iy * grid.nx + ix, -9.0);
            }
        }
    }
    let cols = Columns::of_grid(&grid);
    let path = pocket3d_prev(&facets, &boundary(), &p, Some(&cols)).unwrap_or_else(|e| panic!("the levels above the model cut: {e}"));
    assert!(path.notes.iter().any(|n| n.starts_with(SKIPPED_LEVELS)), "Z -10 is named skipped: {:?}", path.notes);
    assert!(!path.notes.iter().any(|n| n.starts_with(NO_LEVEL_ON_MODEL)), "{:?}", path.notes);
}

/// #6124: a level beside the model whose cuts the "Do not touch" items
/// blocked cut nothing, so it does not count as covered: with one deeper
/// level too narrow for the tool the run still names that no level beside
/// the model was cut (next to its own "Do not touch" note).
#[test]
fn a_level_do_not_touch_blocked_does_not_count_as_covered() {
    use camcraft_motion::machining3d::{NO_LEVEL_ON_MODEL, SKIPPED_LEVELS, pocket3d_avoid};
    use camcraft_motion::tools::ToolGeom;
    use camcraft_motion::verify::{AvoidItem, AvoidSpec, Cutter};
    // As in the masked case: room beside the model at Z -6 and -8, a 6 mm
    // strip at Z -10; a protected block fills Z -20 .. -5.5 across the area.
    let mut facets = box_facets([-20.0, -20.0, -20.0], [-4.0, 20.0, -5.0]);
    facets.extend(box_facets([-4.0, -20.0, -20.0], [4.0, 20.0, -9.0]));
    let p = Pocket3DParams { stepdown: 2.0, ..params() };
    let cutter = Cutter::flat(&ToolGeom {
        radius: 4.0,
        nose_radius: 0.0,
        flute_len: 20.0,
        shank_radius: 4.0,
        shank_len: 20.0,
        holder_radius: 12.0,
        holder_len: 20.0,
    });
    let item = AvoidItem { label: "shield".into(), tris: box_facets([-12.0, -12.0, -20.0], [12.0, 12.0, -5.5]), edges: vec![] };
    let spec = AvoidSpec { items: vec![item], cutter, clearance: 0.5 };
    let path = pocket3d_avoid(&facets, &boundary(), &p, false, false, None, &spec).unwrap_or_else(|e| panic!("the levels above cut: {e}"));
    assert!(path.notes.iter().any(|n| n.starts_with("Do not touch")), "Z -6 and -8 are blocked: {:?}", path.notes);
    assert!(path.notes.iter().any(|n| n.starts_with(SKIPPED_LEVELS)), "Z -10 is named skipped: {:?}", path.notes);
    assert!(path.notes.iter().any(|n| n.starts_with(NO_LEVEL_ON_MODEL)), "{:?}", path.notes);
}

/// #6124: a level the model fills cut nothing, so it does not count as
/// covered: levels too narrow beside the model above it still name that no
/// level beside the model was cut.
#[test]
fn a_level_the_model_fills_does_not_count_as_covered() {
    use camcraft_motion::machining3d::NO_LEVEL_ON_MODEL;
    // The 6 mm strip beside the model at Z -6 and -8, and a slab under the
    // whole boundary up to Z -9 (it fills Z -10).
    let mut facets = box_facets([-20.0, -20.0, -20.0], [4.0, 20.0, -5.0]);
    facets.extend(box_facets([4.0, -20.0, -20.0], [20.0, 20.0, -9.0]));
    let p = Pocket3DParams { stepdown: 2.0, ..params() };
    for result in [pocket3d(&facets, &boundary(), &p), pocket3d_offset(&facets, &boundary(), &p)] {
        let path = result.unwrap_or_else(|e| panic!("the levels above the model cut: {e}"));
        assert!(path.notes.iter().any(|n| n.starts_with(NO_LEVEL_ON_MODEL)), "{:?}", path.notes);
    }
}

/// #6124: levels beside the model that a pass cut count as covered, so
/// one deeper level too narrow for the tool keeps only the skipped-level
/// note, never the "cut no level beside the model" note.
#[test]
fn a_level_a_pass_cut_beside_the_model_counts_as_covered() {
    use camcraft_motion::machining3d::{NO_LEVEL_ON_MODEL, SKIPPED_LEVELS};
    // A 14 mm strip beside the model at Z -6 and -8, a 6 mm strip at Z -10.
    let mut facets = box_facets([-20.0, -20.0, -20.0], [-4.0, 20.0, -5.0]);
    facets.extend(box_facets([-4.0, -20.0, -20.0], [4.0, 20.0, -9.0]));
    let p = Pocket3DParams { stepdown: 2.0, ..params() };
    for result in [pocket3d(&facets, &boundary(), &p), pocket3d_offset(&facets, &boundary(), &p)] {
        let path = result.unwrap_or_else(|e| panic!("the levels beside the model cut: {e}"));
        assert!(path.moves.iter().any(|m| (m.to.z + 8.0).abs() < 1e-6), "Z -8 cuts beside the model");
        assert!(path.notes.iter().any(|n| n.starts_with(SKIPPED_LEVELS)), "Z -10 is named skipped: {:?}", path.notes);
        assert!(!path.notes.iter().any(|n| n.starts_with(NO_LEVEL_ON_MODEL)), "{:?}", path.notes);
    }
}
