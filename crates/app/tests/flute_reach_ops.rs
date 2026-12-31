//! #9285: a Face pass deeper than the tool's flutes must be named before
//! the post, using the #3525 flute-reach note (the same words and law as
//! 2D Contour, 2D Pocket, 2D Adaptive and 2D Offset). Each other planar
//! milling operation with a stepdown (Circular, Slot, Trochoidal Slot,
//! Trace, Engrave, Bore, 3D Pocket, 3D Finish and Multi-Axis Rough) obeys
//! the same law. A cut within the flutes - including when the typed
//! stepdown exceeds the flutes but the total depth does not - emits no
//! flute note.
//!
//! Gate map: covers app::operation (generate, flute_law), sim::verify
//! (flute_reach, flute_note).
//! Provenance: regression of issue #9285; no vendor material consulted.

mod area_support;
mod common;

use area_support::*;
use camcraft_app::drilling::Hole;
use camcraft_app::geo2d::Point2;
use camcraft_app::tools::{Tool, ToolKind};

const D3: &str = "EM-0300-SHORT";

/// A world with a 40 x 40 x `part_h` block inside a 60 x 60 x `stock_h`
/// stock (both resting on Z 0) and a D3 flat end mill whose flutes are
/// `flute_len` mm long (and a D3 ball mill for 3D Finish).
fn world_d3(part_h: f64, stock_h: f64, flute_len: f64) -> World {
    let world = new_world();
    let mut h = History::default();
    let part = cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, part_h));
    h.execute(&world, ImportModel::from_mesh("part", part));
    let loc = Location { pos: Point3::new(0.0, 0.0, 0.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: stock_h }, loc).expect("stock"));
    let base = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog tool");
    let flat = Tool {
        kind: ToolKind::EndMill,
        diameter: 3.0,
        corner_r: 0.0,
        flute_len,
        shank_d: 3.0,
        shank_len: 25.0,
        holder_d: 20.0,
        holder_len: 30.0,
        ..base.clone()
    };
    h.execute(&world, AddTool::new(&world, D3, flat.clone()).expect("flat tool"));
    let ball = Tool { kind: ToolKind::BallNose, corner_r: 1.5, ..flat };
    h.execute(&world, AddTool::new(&world, "BM-0300-SHORT", ball).expect("ball tool"));
    world
}

fn op_with(tool: &str, src: SrcRef, params: OpParams) -> Operation {
    Operation {
        tool: tool.into(),
        src,
        params,
        stamp: None,
        setup: None,
        area: AreaControls::default(),
        coolant: Default::default(),
        after: Default::default(),
        suppressed: false,
        spindle_rpm: None,
    }
}

fn generate_notes(world: &World, tool: &str, src: SrcRef, params: OpParams) -> Vec<String> {
    let o = op_with(tool, src, params);
    let (path, _warns) = operation::generate(world, &o, "").expect("operation generates");
    path.notes
}

fn expected_note(tool: &str, flute: f64, depth: f64) -> String {
    format!(
        "{tool} has a flute length of {flute:.3} mm; this operation cuts {depth:.3} mm below the stock top; \
         above the flutes, the shank or the holder goes into the cut and can rub or collide - use a tool with a flute \
         length of at least {depth:.3} mm, or cut less deep"
    )
}

fn has_flute_note(notes: &[String]) -> bool {
    notes.iter().any(|n| n.contains("has a flute length of"))
}

fn face_params(top: f64, cut: f64, step: f64) -> OpParams {
    let mut p = face(cut);
    if let OpParams::Face { stepover, clearance_z, top_z, stepdown, .. } = &mut p {
        *stepover = 2.0;
        *clearance_z = Height::fixed(top + 10.0);
        *top_z = Some(Height::fixed(top));
        *stepdown = Some(step);
    }
    p
}

/// Exact #9285 repro: D3 mill, 3 mm flutes, 6 mm stepdown over 6 mm of stock.
#[test]
fn face_pass_deeper_than_flutes_emits_flute_note() {
    let world = world_d3(0.0 + 1.0, 7.0, 3.0);
    // Stock top Z 7.0, cut Z 1.0 -> 6.0 mm below stock top, 6.0 mm stepdown, 3.0 mm flutes.
    let notes = generate_notes(&world, D3, SrcRef::Stock, face_params(7.0, 1.0, 6.0));
    assert_eq!(notes.first().cloned().unwrap_or_default(), expected_note(D3, 3.0, 6.0), "{notes:?}");
}

/// Control cases for Face: depth == flute_len, and total depth < flute_len
/// even when the typed stepdown exceeds flute_len.
#[test]
fn face_within_flute_emits_no_flute_note() {
    // Exactly at flute length (3.0 mm deep, 3.0 mm flutes, 3.0 mm stepdown).
    let w_eq = world_d3(1.0, 4.0, 3.0);
    let notes_eq = generate_notes(&w_eq, D3, SrcRef::Stock, face_params(4.0, 1.0, 3.0));
    assert!(!has_flute_note(&notes_eq), "depth == flute_len: {notes_eq:?}");

    // Total depth 2.0 mm < 3.0 mm flutes, even though typed stepdown is 6.0 mm.
    let w_shallow = world_d3(1.0, 3.0, 3.0);
    let notes_shallow = generate_notes(&w_shallow, D3, SrcRef::Stock, face_params(3.0, 1.0, 6.0));
    assert!(!has_flute_note(&notes_shallow), "total depth < flute_len: {notes_shallow:?}");
}

#[test]
fn circular_deeper_than_flutes_emits_flute_note_and_shallow_does_not() {
    let make = |top: f64, bot: f64, step: f64| {
        let mut p = operation::retype_params(&pocket(top, bot), OpType::Circular.ordinal());
        if let OpParams::Circular { center, radius, stepover, clearance_z, top_z, bottom_z, stepdown, .. } = &mut p {
            *center = Point2::new(0.0, 0.0);
            *radius = 6.0;
            *stepover = 1.5;
            *clearance_z = Height::fixed(top + 10.0);
            *top_z = Height::fixed(top);
            *bottom_z = Height::fixed(bot);
            *stepdown = step;
        }
        p
    };
    let w_deep = world_d3(10.0, 10.0, 3.0);
    let notes = generate_notes(&w_deep, D3, SrcRef::Stock, make(10.0, 4.0, 6.0));
    assert_eq!(notes.first().cloned().unwrap_or_default(), expected_note(D3, 3.0, 6.0), "{notes:?}");

    let notes_ok = generate_notes(&w_deep, D3, SrcRef::Stock, make(10.0, 8.0, 6.0));
    assert!(!has_flute_note(&notes_ok), "{notes_ok:?}");
}

#[test]
fn slot_deeper_than_flutes_emits_flute_note_and_shallow_does_not() {
    let make = |top: f64, bot: f64, step: f64| {
        let mut p = operation::retype_params(&pocket(top, bot), OpType::Slot.ordinal());
        if let OpParams::Slot { a, b, width, stepover, clearance_z, top_z, bottom_z, stepdown, .. } = &mut p {
            *a = Point2::new(-8.0, 0.0);
            *b = Point2::new(8.0, 0.0);
            *width = 4.0;
            *stepover = 1.5;
            *clearance_z = Height::fixed(top + 10.0);
            *top_z = Height::fixed(top);
            *bottom_z = Height::fixed(bot);
            *stepdown = step;
        }
        p
    };
    let w = world_d3(10.0, 10.0, 3.0);
    let notes = generate_notes(&w, D3, SrcRef::Stock, make(10.0, 4.0, 6.0));
    assert_eq!(notes.first().cloned().unwrap_or_default(), expected_note(D3, 3.0, 6.0), "{notes:?}");

    let notes_ok = generate_notes(&w, D3, SrcRef::Stock, make(10.0, 8.0, 6.0));
    assert!(!has_flute_note(&notes_ok), "{notes_ok:?}");
}

#[test]
fn trochoidal_slot_deeper_than_flutes_emits_flute_note_and_shallow_does_not() {
    let make = |top: f64, bot: f64, step: f64| {
        let mut p = operation::retype_params(&pocket(top, bot), OpType::TrochoidalSlot.ordinal());
        if let OpParams::TrochoidalSlot { a, b, width, clearance_z, top_z, bottom_z, stepdown, .. } = &mut p {
            *a = Point2::new(-10.0, 0.0);
            *b = Point2::new(10.0, 0.0);
            *width = 6.0;
            *clearance_z = Height::fixed(top + 10.0);
            *top_z = Height::fixed(top);
            *bottom_z = Height::fixed(bot);
            *stepdown = step;
        }
        p
    };
    let w = world_d3(10.0, 10.0, 3.0);
    let notes = generate_notes(&w, D3, SrcRef::Stock, make(10.0, 4.0, 6.0));
    assert_eq!(notes.first().cloned().unwrap_or_default(), expected_note(D3, 3.0, 6.0), "{notes:?}");

    let notes_ok = generate_notes(&w, D3, SrcRef::Stock, make(10.0, 8.0, 6.0));
    assert!(!has_flute_note(&notes_ok), "{notes_ok:?}");
}

#[test]
fn trace_and_engrave_deeper_than_flutes_emit_flute_note_and_shallow_do_not() {
    let w = world_d3(10.0, 10.0, 3.0);
    let src = sel("part", top_face(&w, "part", 10.0));
    for ty in [OpType::Trace, OpType::Engrave] {
        let make = |bot: f64, step: f64| {
            let mut p = operation::retype_params(&pocket(10.0, bot), ty.ordinal());
            match &mut p {
                OpParams::Trace { clearance_z, top_z, bottom_z, stepdown, .. }
                | OpParams::Engrave { clearance_z, top_z, bottom_z, stepdown, .. } => {
                    *clearance_z = Height::fixed(20.0);
                    *top_z = Height::fixed(10.0);
                    *bottom_z = Height::fixed(bot);
                    *stepdown = step;
                }
                _ => unreachable!(),
            }
            p
        };
        let notes = generate_notes(&w, D3, src.clone(), make(4.0, 6.0));
        assert_eq!(notes.first().cloned().unwrap_or_default(), expected_note(D3, 3.0, 6.0), "{ty:?}: {notes:?}");

        let notes_ok = generate_notes(&w, D3, src.clone(), make(8.0, 6.0));
        assert!(!has_flute_note(&notes_ok), "{ty:?} shallow: {notes_ok:?}");
    }
}

#[test]
fn bore_deeper_than_flutes_emits_flute_note_and_shallow_does_not() {
    let make = |floor: f64, step: f64| {
        let mut p = operation::retype_params(&pocket(10.0, floor), OpType::Bore.ordinal());
        if let OpParams::Bore { clearance_z, top_z, bottom_z, stepdown, holes, .. } = &mut p {
            *clearance_z = Height::fixed(20.0);
            *top_z = Height::fixed(10.0);
            *bottom_z = Some(Height::fixed(floor));
            *stepdown = step;
            *holes = vec![Hole { xy: Point2::new(0.0, 0.0), radius: 3.0, entry_z: 10.0, floor_z: floor, through: false, stepped: false }];
        }
        p
    };
    let w = world_d3(10.0, 10.0, 3.0);
    let notes = generate_notes(&w, D3, SrcRef::Stock, make(4.0, 6.0));
    assert_eq!(notes.first().cloned().unwrap_or_default(), expected_note(D3, 3.0, 6.0), "{notes:?}");

    let notes_ok = generate_notes(&w, D3, SrcRef::Stock, make(8.0, 6.0));
    assert!(!has_flute_note(&notes_ok), "{notes_ok:?}");
}

#[test]
fn pocket3d_deeper_than_flutes_emits_flute_note_and_shallow_does_not() {
    let make = |bot: f64, step: f64| {
        let mut p = operation::retype_params(&pocket(10.0, bot), OpType::Pocket3D.ordinal());
        if let OpParams::Pocket3D { stepover, clearance_z, top_z, bottom_z, stepdown, .. } = &mut p {
            *stepover = 2.0;
            *clearance_z = Height::fixed(20.0);
            *top_z = Height::fixed(10.0);
            *bottom_z = Height::fixed(bot);
            *stepdown = step;
        }
        p
    };
    let w = world_d3(4.0, 10.0, 3.0);
    let notes = generate_notes(&w, D3, SrcRef::Entity("part".into()), make(4.0, 6.0));
    assert_eq!(notes.first().cloned().unwrap_or_default(), expected_note(D3, 3.0, 6.0), "{notes:?}");

    let w_shallow = world_d3(8.0, 10.0, 3.0);
    let notes_ok = generate_notes(&w_shallow, D3, SrcRef::Entity("part".into()), make(8.0, 6.0));
    assert!(!has_flute_note(&notes_ok), "{notes_ok:?}");
}

#[test]
fn finish3d_deeper_than_flutes_emits_flute_note_and_shallow_does_not() {
    let make = |bot: f64| {
        let mut p = operation::retype_params(&pocket(10.0, bot), OpType::Finish3D.ordinal());
        if let OpParams::Finish3D { clearance_z, top_z, bottom_z, tolerance, .. } = &mut p {
            *clearance_z = Height::fixed(20.0);
            *top_z = Height::fixed(10.0);
            *bottom_z = Height::fixed(bot);
            *tolerance = 0.25;
        }
        p
    };
    let w = world_d3(10.0, 10.0, 3.0);
    let notes = generate_notes(&w, "BM-0300-SHORT", SrcRef::Entity("part".into()), make(4.0));
    assert!(notes.first().is_some_and(|n| n.starts_with("BM-0300-SHORT has a flute length of 3.000 mm;")), "{notes:?}");

    let notes_ok = generate_notes(&w, "BM-0300-SHORT", SrcRef::Entity("part".into()), make(8.0));
    assert!(!has_flute_note(&notes_ok), "{notes_ok:?}");
}

#[test]
fn multiaxis_rough_deeper_than_flutes_emits_flute_note_and_shallow_does_not() {
    let make = |bot: f64, step: f64| {
        let mut p = operation::retype_params(&pocket(10.0, bot), OpType::MultiAxisRough.ordinal());
        if let OpParams::MultiAxisRough { stepover, clearance_z, top_z, bottom_z, stepdown, .. } = &mut p {
            *stepover = 1.5;
            *clearance_z = Height::fixed(20.0);
            *top_z = Height::fixed(10.0);
            *bottom_z = Height::fixed(bot);
            *stepdown = step;
        }
        p
    };
    let w = world_d3(4.0, 10.0, 3.0);
    let notes = generate_notes(&w, "BM-0300-SHORT", SrcRef::Entity("part".into()), make(4.0, 6.0));
    assert_eq!(notes.first().cloned().unwrap_or_default(), expected_note("BM-0300-SHORT", 3.0, 6.0), "{notes:?}");

    let w_shallow = world_d3(8.0, 10.0, 3.0);
    let notes_ok = generate_notes(&w_shallow, "BM-0300-SHORT", SrcRef::Entity("part".into()), make(8.0, 6.0));
    assert!(!has_flute_note(&notes_ok), "{notes_ok:?}");
}
