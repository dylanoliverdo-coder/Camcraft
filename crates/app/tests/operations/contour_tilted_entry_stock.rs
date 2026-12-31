//! #9114: a tilted (3+2) whole-model 2D Contour with a box stock over Top Z:
//! the entry rapids of a Plunge entry stopped at Top + the plunge height,
//! inside the uncut stock, and the post was refused (`RapidInStock`). The
//! upright path is correct; the tilted frame reads the stock's own top for
//! its rapids (#4131, #9058). The second point of the issue: the tilted
//! operation under stock carries the note of the upright case.
//!
//! The way-round pin of the blocker job lives in `contour_tilted_way_round.rs`:
//! the 400-line split of 2026-12-30, with no test content changed.
//!
//! Gate map (#9114): covers app::operation (generate, top_stock),
//! motion::machining2d (axial_entry, contour_arc_lane).
//!
//! Provenance: our own stepped fixture (`common::solid_part`) and our own
//! height map; no vendor material consulted.

use super::common::solid_part::{cap, rect, walls};

use camcraft_app::cl::{MoveKind, Toolpath};
use camcraft_app::commands::{
    AddTool, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, LoadMachine, SetSetupWcsFromPivot,
    SetStock,
};
use camcraft_app::geometry::Mesh;
use camcraft_app::links::Links;
use camcraft_app::machining2d::{Lead, Side};
use camcraft_app::machining3d::Entry3D;
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef, Tilt};
use camcraft_app::posting;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::verify::Warning;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

pub(super) const TOOL: &str = "EM-1000-4FL";
const R: f64 = 5.0;
const TOP: f64 = 25.0;
const STEP: f64 = 5.0;
/// Half the side of the box stock.
pub(super) const BOX: f64 = 45.0;

/// The issue's geometry: the path over a boss (to Top Z) on a base with its
/// step at Z 22, in a box stock to `stock`. `tilt` None is the upright
/// control of the same fixture.
fn generate(stock: f64, plunge_height: f64, tilt: Option<Tilt>) -> (camcraft_app::schema::Toolpath, World) {
    generate_at(TOP, Some(stock), plunge_height, tilt)
}

/// The same fixture with the stock optional: `None` declares no stock at
/// all (the round-4 M4a row reads the part's own corners at the
/// fixture's Top Z). The heights read the declared stock; the stock-less
/// row states the same planes at a nominal Z 30.
fn generate_at(top: f64, stock: Option<f64>, plunge_height: f64, tilt: Option<Tilt>) -> (camcraft_app::schema::Toolpath, World) {
    let world = new_world();
    let mut h = History::default();
    // The post reads the mounted machine: with no machine it sees the
    // default VMC, which states no tilting rotary, and the Fanuc dialect
    // refuses every tilted move before it reaches the rapids (#9114). The
    // mounted machine states A and B rotaries and tool-tip control, and it
    // names the Fanuc post itself (#6542).
    h.execute(
        &world,
        LoadMachine::builtin(&world, "Horizontal 5-axis A/B (G550-style, MMS2)").expect("machine"),
    );
    let (o, b) = (rect(-20.0, -20.0, 20.0, 20.0), rect(-10.0, -10.0, 10.0, 10.0));
    let mut f = Vec::new();
    walls(&o, 0.0, 22.0, true, &mut f);
    cap(&o, None, 0.0, false, &mut f);
    cap(&o, Some(&b), 22.0, true, &mut f);
    walls(&b, 22.0, TOP, true, &mut f);
    cap(&b, None, TOP, true, &mut f);
    h.execute(&world, ImportModel::from_mesh("part", Mesh::from_facets(f)));
    // The stock box, or none at all (the M4a row). The heights below read
    // a number either way: the stock-less row states the same planes.
    let hs = stock.unwrap_or(30.0);
    if let Some(s) = stock {
        let shape = StockShape::Box { dx: 2.0 * BOX, dy: 2.0 * BOX, dz: s };
        h.execute(&world, SetStock::new(&world, shape, Location::default()).expect("stock"));
    }
    // #5455/#6522: the mounted machine turns the work on a level rotary
    // line, so the setup states where its WCS origin is from the pivot:
    // the part is centred on the origin, and [0, 0, 0] puts the origin
    // on the pivot. The index-swing clause then measures the sweep about
    // it, and the post is not refused for a pivot it cannot read.
    h.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
    h.execute(&world, SetSetupWcsFromPivot::new(&world, "Setup1", Some([0.0; 3])).expect("pivot"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog tool");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    let mut links = Links { transition: None, ..Links::PLANAR };
    links.approach.plunge_height = plunge_height;
    let op = OpParams::Contour {
        stock_to_leave: 0.0,
        // The first X/Y traverse of the mounted machine runs at this
        // clearance while its work-turning rotaries stand at any pose
        // (#3084, #3100): the posed law reads the stock through every
        // pose, and the far stock corner stands on the sphere of radius
        // sqrt(2 * 45^2 + stock^2) about the pivot (70.36 at Z30, 72.63
        // at Z35), so the traverse must ride over it. stock + 10 stood
        // under the sphere, and the post was then refused for the
        // traverse - a machine-law reading, not the issue's rapids.
        clearance_z: Height::fixed(hs + 45.0),
        retract_z: Height::fixed(hs + 5.0),
        top_z: Height::fixed(top),
        bottom_z: Height::fixed(0.0),
        stepdown: STEP,
        feed: 1000.0,
        plunge_feed: 300.0,
        climb: true,
        side: Side::Outside,
        lead: Lead::Linear { length: 6.0 },
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 5.0,
        tab_height: 1.0,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        tilt,
        links,
        chain_overrides: Vec::new(),
        finish: None,
        finish_feed: None,
        picks: Default::default(),
        floor_stock: 0.0,
    };
    h.execute(&world, CreateOperation::new(&world, "C1", TOOL, SrcRef::Entity("part".into()), op).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "C1").expect("generate"));
    let e = model::find_by_name(&world, "C1").expect("op");
    let tp = model::toolpath_of(&world, &e).expect("cached path");
    (tp, world)
}

/// The tilted frame of this pin's own rows: B 10 degrees. The issue
/// measured A tilts (its A 10 row) and records a tilt about B as not
/// measured, so this frame is the pin's own.
fn tilt() -> Tilt {
    Tilt { basis_version: 1, a_deg: 0.0, b_deg: 10.0, origin: [0.0; 3] }
}

/// The deepest bite of a feed in the box stock, and the deepest point
/// below the stock at which a rapid ENDS. The feed is read on a 0.4 mm
/// grid 0.05 mm inside the tool radius (the probe of #9058's test). The
/// rapid pin is the issue's own law - a rapid ends at or over the stock:
/// an ascending retraction that ends over the stock travels through the
/// kerf its earlier cuts cleared, and the cut-aware verify law acquits it
/// (the warnings and post asserts below pin that), so a pass-through of
/// one is not this pin's subject. Each reading carries the move that
/// produced it: its index and its endpoints, so a refusal names the move
/// instead of only its depth.
fn bites(t: &Toolpath, stock: f64) -> [(f64, String); 2] {
    let (cell, r, n) = (0.4, R - 0.05, (2.0 * BOX / 0.4) as usize);
    let mut top = vec![stock; n * n];
    let mut worst = [(0.0_f64, String::new()), (0.0_f64, String::new())];
    let span = |c: f64| (((c - r + BOX) / cell).floor().max(0.0) as usize)..((((c + r + BOX) / cell).ceil().max(0.0) as usize).min(n));
    for (mi, m) in t.moves.iter().enumerate() {
        if m.kind == MoveKind::Rapid {
            // The issue's symptom is a rapid that ENDS in stock; its depth
            // is how far the end stands below the stock top.
            if m.to.z < stock {
                let bite = stock - m.to.z;
                if bite > worst[1].0 {
                    worst[1] = (
                        bite,
                        format!(
                            "Rapid ends at Z{:.2} under the stock - move #{mi} ({:.2},{:.2},{:.2})->({:.2},{:.2},{:.2})",
                            m.to.z,
                            m.from.x,
                            m.from.y,
                            m.from.z,
                            m.to.x,
                            m.to.y,
                            m.to.z
                        ),
                    );
                }
            }
            continue;
        }
        for (a, b) in m.segments3(0.0002) {
            let len = (b.x - a.x).hypot(b.y - a.y).hypot(b.z - a.z);
            let steps = (len / (cell * 0.5)).ceil().max(1.0) as usize;
            for s in 0..=steps {
                let u = s as f64 / steps as f64;
                let (px, py, pz) = (a.x + u * (b.x - a.x), a.y + u * (b.y - a.y), a.z + u * (b.z - a.z));
                if pz >= stock {
                    continue;
                }
                for j in span(py) {
                    for i in span(px) {
                        let (cx, cy) = ((i as f64 + 0.5) * cell - BOX, (j as f64 + 0.5) * cell - BOX);
                        let h = &mut top[j * n + i];
                        if (cx - px).powi(2) + (cy - py).powi(2) <= r * r && pz < *h {
                            let bite = *h - pz;
                            if bite > worst[0].0 {
                                worst[0] = (
                                    bite,
                                    format!(
                                        "{:?} at ({px:.2}, {py:.2}, {pz:.2}) - move #{mi} ({:.2},{:.2},{:.2})->({:.2},{:.2},{:.2})",
                                        m.kind,
                                        m.from.x,
                                        m.from.y,
                                        m.from.z,
                                        m.to.x,
                                        m.to.y,
                                        m.to.z
                                    ),
                                );
                            }
                            *h = pz;
                        }
                    }
                }
            }
        }
    }
    worst
}

/// The words of the note of the upright case (#104, #1559).
fn noted(tp: &camcraft_app::schema::Toolpath) -> bool {
    tp.path.notes.iter().any(|n| n.starts_with("Top below stock") || n.starts_with("Carried stock"))
}

/// The frame note's own words (#9114 review): the engagement depth it names
/// after "can engage up to", and whether it names the stepdown.
fn frame_note(tp: &camcraft_app::schema::Toolpath) -> String {
    tp.path
        .notes
        .iter()
        .find(|n| n.starts_with("Top below stock"))
        .cloned()
        .unwrap_or_default()
}

fn named_engagement(note: &str) -> Option<f64> {
    let rest = note.split("can engage up to ").nth(1)?;
    let num: String = rest.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
    num.parse().ok()
}

/// #9114, the refused Plunge rows: the entry rapid ends at or over the
/// stock, no rapid is convicted, and the post is not refused. On main the
/// rapid stopped at Top + the plunge height along the tool axis instead of
/// reading the stock over Top Z; the baseline reading of this pin is a
/// rapid that ends 7.637 mm in stock, at world Z 22.36 (move #745), and
/// the issue reports the post refuses it. The engagement of the first cut is
/// not pinned by the world-Z probe of this file, which also reads the bottom
/// level of a tilted ring under the box's bottom face; the motion-level row
/// of `contour_band_arc_lane.rs` counts only feeds under Top Z, so it does
/// not see the carried stock over Top either. The note pin below names the
/// engagement depth against the stepdown, as the upright path does.
/// The rapid pin is the issue's own law - a rapid ENDS at or over the stock:
/// the band-start retraction that lifts a tilted ring back to clearance ends
/// over the stock and travels through the kerf its earlier cuts cleared, which
/// the cut-aware verify law acquits (the warnings and post asserts pin that),
/// so a pass-through of that ascending retraction is not a conviction here.
#[test]
fn the_tilted_entry_rapid_ends_over_the_stock_and_the_post_is_not_held() {
    for stock in [30.0, 35.0] {
        let (tp, world) = generate(stock, 2.0, Some(tilt()));
        let t = &tp.path;
        let [(feed, feed_at), (rapid, rapid_at)] = bites(t, stock);
        let label = format!("stock Z{stock}");
        // Sanity: the operation still cuts its stock (the fix must not turn
        // the path into no-cut). The engagement of the first cut is not
        // pinned here: the world-Z probe also reads the bottom level of the
        // tilted ring, which leaves the box under its bottom face. The note
        // pin names the engagement against the stepdown.
        assert!(feed > 1.0, "{label}: the path cuts the stock; {feed_at}; notes {:?}", t.notes);
        assert!(
            rapid <= 1e-3,
            "{label}: a rapid ends {rapid:.3} mm in stock; {rapid_at}; notes {:?}",
            t.notes
        );
        assert!(
            !tp.warnings.iter().any(|w| matches!(w, Warning::RapidInStock { .. })),
            "{label}: a rapid in stock is convicted: {:?}",
            tp.warnings
        );
        posting::post_setup_unwritten(&world).expect("the post must not be refused");
    }
}

/// #9114, the second point: the tilted operation with Top Z under the stock
/// carries the note of the upright case. The upright run of the same
/// fixture is the control.
#[test]
fn the_tilted_operation_under_stock_carries_the_note_of_the_upright_case() {
    for stock in [30.0, 35.0] {
        let (up, _) = generate(stock, 2.0, None);
        assert!(noted(&up), "upright stock Z{stock}: the control carries no note; notes {:?}", up.path.notes);
        let (tp, _) = generate(stock, 2.0, Some(tilt()));
        assert!(noted(&tp), "stock Z{stock}: no note of the stock over Top; notes {:?}", tp.path.notes);
    }
}

/// #9114 review, the BLOCKER: a tilted first cut that takes more than the
/// stepdown says so with the depth, as the upright path does. The upright
/// Plunge row of this fixture posts with `PlungeTooDeep { mm: 10.0,
/// limit_mm: 5.0 }` and the carried note; B 10 on the same head posted with
/// no finding at all before this pin. The frame note names the engagement
/// depth of the first level against the stepdown, and the box corner of
/// stock and part it reads along the tool axis. The round-4 review's N1:
/// the over-stepdown row pins the word "above" itself, so a note that
/// never claims the relation over the stepdown goes red here.
#[test]
fn the_tilted_first_level_names_its_engagement_over_the_stepdown() {
    for stock in [30.0, 35.0] {
        let (tp, _) = generate(stock, 2.0, Some(tilt()));
        let note = frame_note(&tp);
        assert!(!note.is_empty(), "stock Z{stock}: no frame note; notes {:?}", tp.path.notes);
        let named = named_engagement(&note).unwrap_or_else(|| panic!("stock Z{stock}: the note names no engagement: {note}"));
        assert!(named > STEP, "stock Z{stock}: the first level engages {named:.3} mm over a stepdown of {STEP:.3} and the note does not say so: {note}");
        assert!(note.contains(&format!("stepdown of {STEP:.3}")), "stock Z{stock}: the note does not name the stepdown: {note}");
        // N1 (round-4 review): the true relation over the stepdown is the
        // word "above" - a note that drops it (the mutation) still passes
        // the numbers above, so the phrase itself is pinned.
        assert!(note.contains("above the stepdown"), "stock Z{stock}: the note does not claim the relation over the stepdown: {note}");
        assert!(note.contains("up to the box corner of stock and part"), "stock Z{stock}: the note does not say what is measured: {note}");
        // The upright control names its own finding instead: the engagement
        // row above is the tilted frame's answer.
        let (up, _) = generate(stock, 2.0, None);
        assert!(!up.path.notes.iter().any(|n| n.starts_with("Top below stock") && n.contains("along the tool axis")), "upright stock Z{stock}: the frame note leaked into the upright run: {:?}", up.path.notes);
    }
}

/// The pre-read of round 3 (its finding 2a): a stock box whose top stands
/// under Top by one stepdown - this pin's own row, box stock Z 20 under
/// Top Z 25 (the issue's own first row stands over Top, at Z 27, and posts);
/// the frame's engagement is then at or below the stepdown. The note names
/// the true relation, and never claims the engagement stands above the
/// stepdown.
#[test]
fn the_note_names_the_true_relation_when_the_engagement_is_under_the_stepdown() {
    // The box stock to Z 20 stands under the part's Top Z 25; the tilted
    // frame's cap reads over the box top along the tool axis, and the
    // engagement it names stays under the 5 mm stepdown.
    let (tp, _) = generate(20.0, 2.0, Some(tilt()));
    let note = frame_note(&tp);
    assert!(!note.is_empty(), "no frame note; notes {:?}", tp.path.notes);
    let named = named_engagement(&note).unwrap_or_else(|| panic!("the note names no engagement: {note}"));
    assert!(named <= STEP, "the premise broke: the engagement {named:.3} is over the stepdown of {STEP:.3}; {note}");
    assert!(!note.contains("above the stepdown"), "the note claims a relation the numbers do not have: {note}");
    assert!(note.contains(&format!("at or below the stepdown of {STEP:.3}")), "the note does not name the true relation: {note}");
    assert!(note.contains("up to the box corner of stock and part"), "the note does not say what is measured: {note}");
    // The round-3 pre-read (finding 2b): the note claims no rapid behaviour,
    // because emitters that do not read the cap travel at the entry top.
    assert!(!note.contains("rapids stop over"), "the note claims a rapid behaviour it cannot know: {note}");
    assert!(note.contains("the move-level rapid law judges each entry"), "the note does not point at the law that judges the entries: {note}");
}

/// #9114 review round 4, SF-D (M4a): the frame note reads the box corner
/// of stock and part, and it stands only where a stock box is declared.
/// This row declares no stock at all. The tilted frame then reads the
/// part's own corners over Top (Z 28.093 at B 10, the part stands to
/// Z 25), and a note whose guard lost the stock-box condition would
/// name that corner as the stock's - this row goes red there. The
/// upright control of the same stock-less job carries no note either.
#[test]
fn the_tilted_frame_with_no_stock_carries_no_frame_note() {
    let (tp, _) = generate_at(TOP, None, 2.0, Some(tilt()));
    assert!(!noted(&tp), "no stock declared, yet a stock note stands; notes {:?}", tp.path.notes);
    let (up, _) = generate_at(TOP, None, 2.0, None);
    assert!(!noted(&up), "the upright stock-less control carries a note; notes {:?}", up.path.notes);
}

/// #9114 review round 4, SF-D (M4b): the frame note is the tilted
/// frame's note. A zero-angle Tilt states a frame that stands upright
/// (the axis is the world Z, the code-verified reading of
/// `TiltedFrame::from_angles_versioned`): the rapid law keeps the
/// entry's top (`rapid_at_stock_cap` false), and no frame note stands
/// even though the stock box (Z 30) stands over Top (Z 25). A guard
/// that lost the tilted condition would run the note on this upright
/// frame and name the box top - this row goes red there. The control
/// is the same fixture with no stated frame at all.
#[test]
fn a_zero_angle_tilt_carries_no_frame_note() {
    let upright = Tilt { basis_version: 1, a_deg: 0.0, b_deg: 0.0, origin: [0.0; 3] };
    let (tp, _) = generate(30.0, 2.0, Some(upright));
    assert!(!noted(&tp), "an upright stated frame carries a stock note; notes {:?}", tp.path.notes);
    let (up, _) = generate(30.0, 2.0, None);
    assert!(noted(&up), "the upright control lost its note; notes {:?}", up.path.notes);
}

// SF-D M5 (the note filter loses `*z > top + Z_TOL`) is recorded, not
// killed: the filter's skip branch is unreachable. Generation refuses a
// Top above the source's world span (the measured refusal at Top Z 30:
// "the source spans Z-3.473 to Z26.357"), and the note's corner reading
// stands at or above the part's own frame corner (Z 28.093 at B 10, the
// measured reading on the stock-Z-20 row) - above every Top that
// generates. No reachable row has a corner under Top, so the mutant and
// the real code write the same notes. The decision file
// (docs/decisions/9114-tilted-entry-stock.md, round-4 review section)
// carries the record.
