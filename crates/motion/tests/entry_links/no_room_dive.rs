//! #5784: a Slot or a Bore whose selected Ramp or Helix entry has no
//! certified room dives axially into the stock: a centre-cutting tool gets
//! the stand-in dive warning that names the plunge (the #5730 warning), and
//! a tool that is not centre-cutting is refused by name - never a silent or
//! note-only plunge. Provenance: our own rule (#5784) and the Prime Directive.
//! Gate map: covers camcraft_motion::machining2d (ladder_links, entry_warn, slots, bore).

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::Point2;
use camcraft_motion::links::{Approach, Links};
use camcraft_motion::machining2d::{
    BoreHole, BoreParams, PassStart, SlotParams, bore_started, entry_warnings, is_stand_in_dive, slot,
};
use camcraft_motion::plunge_law::into_solid_at;
use camcraft_motion::verify::Warning;

fn links(center_cutting: bool) -> Links {
    Links { approach: Approach { center_cutting, ..Approach::DEFAULT }, ..Links::PLANAR }
}

/// A 60 mm slot as wide as its Ø10 tool: no stadium to certify (h = 0).
fn slot_params(entry: Entry3D, cc: bool) -> SlotParams {
    SlotParams {
        links: links(cc),
        tool_diameter: 10.0,
        width: 10.0,
        stock_to_leave: 0.0,
        clearance_z: 5.0,
        retract_z: None,
        top_z: 0.0,
        bottom_z: -6.0,
        stepdown: 3.0,
        stepover: 5.0,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        entry,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
    }
}

fn run_slot(entry: Entry3D, cc: bool) -> Result<Toolpath, String> {
    slot(Point2::new(0.0, 0.0), Point2::new(60.0, 0.0), &slot_params(entry, cc)).map_err(|e| e.to_string())
}

/// A blind Ø7 hole with a Ø6 tool: almost no room for a ramp or a helix.
fn bore_params(entry: Entry3D, cc: bool) -> BoreParams {
    BoreParams {
        strategy: Default::default(),
        holes: vec![BoreHole { xy: Point2::new(5.0, 5.0), radius: 3.5, top_z: 0.0, floor_z: -4.0, through: false, stepped: false }],
        tool_diameter: 6.0,
        corner_radius: 0.0,
        stock_to_leave: 0.0,
        stepdown: 2.0,
        through_allowance: 0.0,
        clearance_z: 5.0,
        retract_z: None,
        feed: 500.0,
        plunge_feed: 250.0,
        climb: true,
        tolerance: 0.01,
        entry,
        helix_radius: 1.0,
        links: links(cc),
    }
}

fn run_bore(entry: Entry3D, cc: bool) -> Result<Toolpath, String> {
    bore_started(&bore_params(entry, cc), PassStart::Auto).map_err(|e| e.to_string())
}

/// The axial dives of `t` into stock that no earlier move cleared: each
/// straight-down cutting move below `top_z` into a column not yet cut there.
fn axial_dives(t: &Toolpath, top_z: f64, tool_r: f64) -> usize {
    (0..t.moves.len())
        .filter(|&i| {
            let m = &t.moves[i];
            m.kind != MoveKind::Rapid
                && (m.from.x - m.to.x).abs() < 1e-9
                && (m.from.y - m.to.y).abs() < 1e-9
                && m.to.z < m.from.z
                && into_solid_at(&t.moves[..i], Point2::new(m.to.x, m.to.y), m.to.z, top_z, tool_r)
        })
        .count()
}

/// The entry warnings of `t` that name a stand-in plunge.
fn plunge_warnings(t: &Toolpath) -> Vec<Warning> {
    entry_warnings(t, false)
        .into_iter()
        .filter(|w| matches!(w, Warning::StandInDive { .. } | Warning::EntryStandIn { .. }))
        .collect()
}

/// A centre-cutting tool: the op runs, and each axial dive into the stock
/// is named and counted in one advisory stand-in dive warning.
fn assert_warned(case: &str, t: &Toolpath, top_z: f64, tool_r: f64) {
    let dives = axial_dives(t, top_z, tool_r);
    let w = plunge_warnings(t);
    if dives == 0 {
        assert!(w.is_empty(), "{case}: no dive, no warning: {w:?}");
        return;
    }
    assert_eq!(w.len(), 1, "{case}: {dives} axial dive(s) into stock need one warning, not a note only: {:?}", t.notes);
    let named = t.notes.iter().filter(|n| is_stand_in_dive(n)).count();
    if let Warning::StandInDive { dives: counted, .. } = w[0] {
        assert_eq!(counted, named, "{case}: the warning counts each named dive: {:?}", t.notes);
        assert!(named >= 1, "{case}: each dive is named: {:?}", t.notes);
    }
    assert!(!w[0].blocks_post(), "{case}: advisory for a centre-cutting tool");
    let text = w[0].to_string();
    assert!(text.contains("plunge"), "{case}: the warning names the plunge: {text}");
}

/// A tool that is not centre-cutting: the op is refused by name, or it
/// posts no axial dive into the stock.
fn assert_refused(case: &str, r: Result<Toolpath, String>, top_z: f64, tool_r: f64) {
    match r {
        Err(e) => assert!(e.contains("not centre-cutting"), "{case}: refused by the centre-cut refusal: {e}"),
        Ok(t) => assert_eq!(axial_dives(&t, top_z, tool_r), 0, "{case}: a non-centre-cutting tool dives silently: {:?}", t.notes),
    }
}

#[test]
fn a_slot_with_no_room_for_its_ramp_or_helix_warns_of_the_plunge() {
    // #7114: the ramp walks the centreline, so it posts no axial dive.
    let ramp = run_slot(Entry3D::Ramp, true).unwrap_or_else(|e| panic!("slot Ramp: {e}"));
    assert_eq!(axial_dives(&ramp, 0.0, 5.0), 0, "slot Ramp: the centreline ramp does not dive: {:?}", ramp.notes);
    assert_warned("slot Ramp", &ramp, 0.0, 5.0);
    // A helix still has no orbit on a line, so the dive stands in (#5784).
    let helix = run_slot(Entry3D::Helix, true).unwrap_or_else(|e| panic!("slot Helix: {e}"));
    assert!(axial_dives(&helix, 0.0, 5.0) > 0, "slot Helix: the slot as wide as the tool dives at its starter end");
    assert_warned("slot Helix", &helix, 0.0, 5.0);
}

#[test]
fn a_slot_with_no_room_refuses_a_tool_that_is_not_centre_cutting() {
    for entry in [Entry3D::Ramp, Entry3D::Helix] {
        assert_refused(&format!("slot {entry:?}"), run_slot(entry, false), 0.0, 5.0);
    }
}

/// A Bore always certifies its cutter-centre disk, so a tight hole enters
/// by a ramp and posts no axial dive into the stock; a Bore that starts to
/// dive is visible here, and any dive it ever posts must be warned.
#[test]
fn a_tight_bore_warns_of_each_stand_in_plunge() {
    for entry in [Entry3D::Ramp, Entry3D::Helix] {
        let case = format!("bore {entry:?}");
        let t = run_bore(entry, true).unwrap_or_else(|e| panic!("{case}: {e}"));
        assert_eq!(axial_dives(&t, 0.0, 3.0), 0, "{case}: the certified disk takes the entry, no dive: {:?}", t.notes);
        assert_warned(&case, &t, 0.0, 3.0);
    }
}

#[test]
fn a_tight_bore_refuses_a_tool_that_is_not_centre_cutting() {
    for entry in [Entry3D::Ramp, Entry3D::Helix] {
        assert_refused(&format!("bore {entry:?}"), run_bore(entry, false), 0.0, 3.0);
    }
}

/// Control: the selected Plunge of a slot as wide as the tool is the asked
/// entry, not a stand-in - no warning.
#[test]
fn a_slot_with_a_selected_plunge_posts_no_stand_in_warning() {
    let t = run_slot(Entry3D::Plunge, true).unwrap_or_else(|e| panic!("plunge: {e}"));
    assert!(plunge_warnings(&t).is_empty(), "plunge: {:?}", t.notes);
}
