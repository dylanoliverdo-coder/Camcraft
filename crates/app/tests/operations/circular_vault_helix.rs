//! #9231: a Circular vault with Pass start Outside, a Helix entry and a center
//! that is not on the 1e-6 mm lattice (Y 10/3). The second helix of a ring was
//! fed straight down to the steep floor of the first one and cut 2.76 mm with a
//! 2 mm stepdown. The job posted with no warning. An Arc entry did the same with
//! a tool that is not centre-cutting: a helix stands in for the arc there.
//!
//! Gate map (#9231): covers app::operation (generate), app::posting,
//! motion::machining2d (circular, descent), motion::entry (helix_closed).
//!
//! Provenance: the inputs of issue #9231, our own plate
//! (`common::solid_part`) and our own height map; no vendor material.

use super::common::solid_part::{cap, circle, rect, walls};

use camcraft_app::cl::MoveKind;
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::Mesh;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{OpParams, SrcRef};
use camcraft_app::schema::{Location, Toolpath};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, catalog};
use camcraft_app::world::new_world;
use camcraft_app::{model, posting, project};
use camcraft_motion::links::Link;

const TOOL: &str = "EM-1000-4FL";
const R: f64 = 5.0;
const TOP: f64 = 20.0;
/// Half the side of the plate and its stock.
const HALF: f64 = 30.0;

/// [`vault_by`] with the Helix entry and the centre-cutting tool of the issue.
fn vault(y: f64, start: &str, helix: f64, stepdown: f64) -> Result<Toolpath, String> {
    vault_by("helix", true, y, start, helix, stepdown)
}

/// [`vault_over`] with the 4 mm stepover of the issue.
fn vault_by(entry: &str, center_cutting: bool, y: f64, start: &str, helix: f64, stepdown: f64) -> Result<Toolpath, String> {
    vault_over((4.0, 0.0), entry, center_cutting, y, start, helix, stepdown)
}

/// The cached path of the vault of the issue about (0, `y`), after the job
/// posted, or the refusal of its generation. An entry `<name>+<link>` also has
/// that transition, and `=keep` at its end the Keep down level link. `over` is the height of the stock above Top Z.
fn vault_over((stepover, over): (f64, f64), entry: &str, center_cutting: bool, y: f64, start: &str, helix: f64, stepdown: f64) -> Result<Toolpath, String> {
    let keep = entry.ends_with("=keep");
    let entry = entry.trim_end_matches("=keep");
    let (entry, link) = entry.split_once('+').map_or((entry, None), |(e, l)| {
        (e, Some(if l == "helix" { Entry3D::Helix } else { Entry3D::Plunge }))
    });
    let world = new_world();
    let mut h = History::default();
    let (o, i) = (rect(-HALF, -HALF, HALF, HALF), circle((0.0, y), 20.2, 128));
    let mut f = Vec::new();
    walls(&o, 0.0, TOP, true, &mut f);
    walls(&i, 0.0, TOP, false, &mut f);
    cap(&o, Some(&i), 0.0, false, &mut f);
    cap(&o, Some(&i), TOP, true, &mut f);
    h.execute(&world, ImportModel::from_mesh("part", Mesh::from_facets(f)));
    let shape = StockShape::Box { dx: 2.0 * HALF, dy: 2.0 * HALF, dz: TOP + over };
    h.execute(&world, SetStock::new(&world, shape, Location::default()).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog tool");
    h.execute(&world, AddTool::new(&world, TOOL, Tool { center_cutting, ..tool }).expect("tool"));
    let mut op = project::params_from_json(&serde_json::json!({ "circular": {
        "center": [0.0, y], "radius": 20.0, "vault": true, "pass_start": start,
        "stepover": stepover, "stock_to_leave": 0.0, "clearance_z": 35.0,
        "top_z": TOP, "bottom_z": 8.0, "stepdown": stepdown,
        "feed": 800.0, "plunge_feed": 200.0, "climb": true,
        "entry": entry, "helix_radius": helix,
    } }))
    .expect("Circular parameters");
    if let OpParams::Circular { links, .. } = &mut op {
        links.approach.plunge_height = 5.0;
        links.transition = link;
        if keep {
            links.level = Link::KeepDown;
        }
    }
    h.execute(&world, CreateOperation::new(&world, "C1", TOOL, SrcRef::Entity("part".into()), op).expect("create"));
    let generate = GenerateOperation::new(&world, "C1").map_err(|e| e.to_string())?;
    h.execute(&world, generate);
    posting::post_setup_unwritten(&world).expect("the job posts");
    let e = model::find_by_name(&world, "C1").expect("op");
    Ok(model::toolpath_of(&world, &e).expect("cached path"))
}

/// The deepest bite of a feed in the plain box stock, 0.05 mm inside the tool
/// radius on a 0.25 mm grid.
fn deepest(t: &Toolpath) -> f64 {
    deepest_from(t, TOP)
}

/// [`deepest`] in a box stock whose top is `stock`.
fn deepest_from(t: &Toolpath, stock: f64) -> f64 {
    let (cell, r) = (0.25, R - 0.05);
    let n = (2.0 * HALF / cell) as usize;
    let mut top = vec![stock; n * n];
    let mut worst = 0.0_f64;
    let span = |c: f64| (((c - r + HALF) / cell).floor().max(0.0) as usize)..(((c + r + HALF) / cell).ceil().max(0.0) as usize).min(n);
    for m in t.path.moves.iter().filter(|m| m.kind != MoveKind::Rapid) {
        for (a, b) in m.segments3(0.001) {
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
                        let (cx, cy) = ((i as f64 + 0.5) * cell - HALF, (j as f64 + 0.5) * cell - HALF);
                        let h = &mut top[j * n + i];
                        if (cx - px).powi(2) + (cy - py).powi(2) <= r * r && pz < *h {
                            worst = worst.max(*h - pz);
                            *h = pz;
                        }
                    }
                }
            }
        }
    }
    worst
}

/// The rows of the issue that post. Radius 2.5 was 2.779 mm deep.
#[test]
fn a_vault_helix_about_a_center_off_the_lattice_cuts_one_stepdown() {
    let off = 10.0 / 3.0;
    for (y, start, helix, stepdown) in
        [(off, "outside", 2.5, 2.0), (off, "outside", 3.0, 2.0), (off, "outside", 3.0, 3.0), (off, "inside", 3.0, 2.0), (0.0, "outside", 3.0, 2.0)]
    {
        let label = format!("center Y {y:.3}, {start}, helix {helix}, stepdown {stepdown}");
        let t = vault(y, start, helix, stepdown).unwrap_or_else(|e| panic!("{label}: {e}"));
        let d = deepest(&t);
        assert!(d > 1.0, "{label}: the path cuts the stock");
        assert!(d <= stepdown + 1e-3, "{label}: {d:.3} mm deep; notes {:?}", t.path.notes);
    }
}

/// An Arc entry does not fit on a vault ring. A tool that is not centre-cutting
/// flies the helix in its place, and it was 2.770 and 2.764 mm deep.
#[test]
fn the_helix_in_the_place_of_an_arc_entry_cuts_one_stepdown() {
    for helix in [2.0, 3.0] {
        let t = vault_by("arc", false, 10.0 / 3.0, "outside", helix, 2.0).unwrap_or_else(|e| panic!("helix {helix}: {e}"));
        assert!(t.path.notes.iter().any(|n| n.contains("helix entry instead")), "helix {helix}: {:?}", t.path.notes);
        let d = deepest(&t);
        assert!(d > 1.0, "helix {helix}: the path cuts the stock");
        assert!(d <= 2.0 + 1e-3, "helix {helix}: {d:.3} mm deep; notes {:?}", t.path.notes);
    }
}

/// Radius 4 at a 3 mm stepdown: the innermost ring has no helix that fits, and
/// the ramp in its place crosses the helix of the ring around it.
#[test]
fn the_vault_whose_inner_ring_stands_down_to_a_ramp_is_refused_by_name() {
    let why = vault(10.0 / 3.0, "outside", 4.0, 3.0).map(|t| deepest(&t)).expect_err("refused");
    assert!(why.contains("crosses the descent of an earlier ring"), "{why}");
}

/// How far the rim of the tool goes below the bowl on a feed: the paraboloid
/// from (0, Z8) to (20, Z20) about (0, `y`).
fn below_bowl(t: &Toolpath, y: f64) -> f64 {
    let mut worst = 0.0_f64;
    for m in t.path.moves.iter().filter(|m| m.kind != MoveKind::Rapid) {
        for (a, b) in m.segments3(0.001) {
            for s in 0..=20 {
                let u = f64::from(s) / 20.0;
                let (px, py, pz) = (a.x + u * (b.x - a.x), a.y + u * (b.y - a.y), a.z + u * (b.z - a.z));
                let rim = ((px.hypot(py - y) + R) / 20.0).min(1.0);
                worst = worst.max(8.0 + 12.0 * rim * rim - pz);
            }
        }
    }
    worst
}

/// #9237: with Pass start Auto the helix of an inner ring left its ring on the
/// outer side. It cut 1.193 mm (radius 1) and 2.695 mm (radius 2) below the bowl.
/// A Helix transition with no pitch cap was 2.565 mm deep (Plunge, radius 2).
#[test]
fn the_helix_of_an_auto_vault_stays_in_its_ring() {
    let off = 10.0 / 3.0;
    for (y, entry, helix) in
        [(0.0, "helix", 1.0), (0.0, "helix", 2.0), (off, "helix", 1.0), (0.0, "arc", 1.0), (0.0, "plunge+helix", 2.0)]
    {
        let label = format!("center Y {y:.3}, {entry}, helix {helix}");
        let t = vault_by(entry, true, y, "auto", helix, 2.0).unwrap_or_else(|e| panic!("{label}: {e}"));
        let (d, g) = (deepest(&t), below_bowl(&t, y));
        assert!(d > 1.0, "{label}: the path cuts the stock");
        assert!(d <= 2.0 + 1e-3, "{label}: {d:.3} mm deep; notes {:?}", t.path.notes);
        assert!(g <= 2e-3, "{label}: {g:.3} mm below the bowl; notes {:?}", t.path.notes);
    }
}

/// #9237: the innermost ring (radius 0.03) is too short to ramp on. A tool that
/// is not centre-cutting flew a helix of radius 4 there, 2.967 mm deep and
/// 3.114 mm below the bowl. No helix fits in that ring, so the job is refused.
#[test]
fn an_auto_vault_ring_with_no_room_for_the_stand_in_helix_is_refused_by_name() {
    let why = vault_over((4.99, 0.0), "ramp", false, 0.0, "auto", 4.0, 2.0).map(|t| deepest(&t)).expect_err("refused");
    assert!(why.contains("not centre-cutting"), "{why}");
    assert!(why.contains("no helix or ramp fits"), "{why}");
}

/// #9237: stock above Top Z also stands on the core inside the outer ring. Each
/// inner ring met it whole: 5.000 mm deep with 3 mm of extra stock. The Arc jobs
/// did not post before the inner rings had steps. The rim took the extra stock
/// in one cut. In the last row a helix stands in for the Arc, and with no cap of
/// its pitch it was 4.775 mm deep.
#[test]
fn an_auto_vault_steps_each_ring_down_through_stock_above_top_z() {
    for (entry, center_cutting, so, over, helix, stepdown) in [
        ("arc", true, 4.0, 1.0, 1.0, 2.0),
        ("arc", true, 4.0, 3.0, 1.0, 2.0),
        ("helix", true, 4.0, 3.0, 1.0, 2.0),
        ("plunge", true, 4.0, 3.0, 1.0, 2.0),
        ("ramp", true, 4.0, 3.0, 1.0, 2.0),
        ("ramp", true, 4.99, 0.5, 1.0, 3.0),
        ("arc", true, 4.0, 6.0, 1.0, 2.0),
        ("arc", false, 4.5, 3.0, 4.0, 3.0),
    ] {
        let label = format!("{entry}, stepover {so}, {over} mm over Top Z, helix {helix}, stepdown {stepdown}");
        let t = vault_over((so, over), entry, center_cutting, 0.0, "auto", helix, stepdown)
            .unwrap_or_else(|e| panic!("{label}: {e}"));
        let (d, g) = (deepest_from(&t, TOP + over), below_bowl(&t, 0.0));
        assert!(d > 0.9, "{label}: the path cuts the stock");
        assert!(d <= stepdown + 1e-3, "{label}: {d:.3} mm deep; notes {:?}", t.path.notes);
        assert!(g <= 2e-3, "{label}: {g:.3} mm below the bowl; notes {:?}", t.path.notes);
        let first = format!("the first level engages {:.3} mm", over.min(stepdown));
        assert!(t.path.notes.iter().any(|n| n.contains(&first)), "{label}: {:?}", t.path.notes);
        // The ramp starts over that stock too. From Top Z it had no height to
        // ramp down, and an axial dive stood in for it on each ring.
        let dives = t.path.notes.iter().any(|n| n.contains("too short to ramp"));
        assert!(entry != "ramp" || so > 4.0 || !dives, "{label}: {:?}", t.path.notes);
    }
}

/// #9237: a helix that opens a new column under the first level of a ring also
/// cuts the core inside that ring. After a Ramp entry it started 0.1 mm over the
/// ring's own floor and cut that core at once: 3.7 mm (Helix transition,
/// stepdown 3). A tool that is not centre-cutting flies the same helix in the
/// place of a Plunge transition.
#[test]
fn a_helix_under_the_first_level_of_an_auto_vault_ring_starts_over_the_core() {
    for (entry, center_cutting, so, over, helix, stepdown) in [
        ("ramp+helix", true, 4.0, 0.0, 1.0, 2.0),
        ("ramp+helix", true, 4.99, 0.0, 1.0, 3.0),
        ("ramp+helix", true, 4.99, 3.0, 2.0, 2.0),
        ("ramp+plunge", false, 4.0, 0.0, 1.0, 3.0),
        ("ramp+plunge", false, 5.0, 0.0, 4.0, 2.0),
    ] {
        let label = format!("{entry}, stepover {so}, {over} mm over Top Z, helix {helix}, stepdown {stepdown}");
        let t = vault_over((so, over), entry, center_cutting, 0.0, "auto", helix, stepdown)
            .unwrap_or_else(|e| panic!("{label}: {e}"));
        let d = deepest_from(&t, TOP + over);
        assert!(d > 1.0, "{label}: the path cuts the stock");
        assert!(d <= stepdown + 1e-3, "{label}: {d:.3} mm deep; notes {:?}", t.path.notes);
    }
}

/// #9237: with the Keep down level link the same helix started on the floor of
/// the level above, so its first turn was already in the core: 4.2 mm at a 3 mm
/// stepdown. It lifts now, and the path says so. A Ramp transition walks along
/// the ring and stays down.
#[test]
fn a_keep_down_link_of_an_auto_vault_lifts_for_a_helix_transition() {
    for (entry, center_cutting, so, helix, stepdown, lifts) in [
        ("arc+helix=keep", true, 4.0, 1.0, 3.0, true),
        ("arc+helix=keep", true, 4.99, 1.0, 3.0, true),
        ("plunge+helix=keep", true, 4.0, 1.0, 2.0, true),
        ("ramp+helix=keep", true, 4.99, 1.0, 3.0, true),
        ("ramp+plunge=keep", false, 4.0, 1.0, 3.0, true),
        ("ramp=keep", true, 4.0, 1.0, 2.0, false),
    ] {
        let label = format!("{entry}, stepover {so}, helix {helix}, stepdown {stepdown}");
        let t = vault_over((so, 0.0), entry, center_cutting, 0.0, "auto", helix, stepdown)
            .unwrap_or_else(|e| panic!("{label}: {e}"));
        let d = deepest(&t);
        assert!(d > 1.0, "{label}: the path cuts the stock");
        assert!(d <= stepdown + 1e-3, "{label}: {d:.3} mm deep; notes {:?}", t.path.notes);
        let said = t.path.notes.iter().any(|n| n.contains("Keep down level link of this vault lifts"));
        assert_eq!(said, lifts, "{label}: {:?}", t.path.notes);
    }
}

/// #9237: the crossing check of the rings' helices reads an Auto vault too. The
/// wide transition helix of an inner ring crosses the one of its neighbor. With
/// an Arc entry and the Keep down link that job posted 3.8 mm deep. Since #9269
/// one turn more can pass the neighbor, so a job here is refused by name or cuts
/// at most one stepdown. Every row is read before one fails.
#[test]
fn an_auto_vault_whose_transition_helices_cross_is_refused_by_name_or_cuts_one_stepdown() {
    let (stepdown, mut refused, mut wrong) = (3.0, 0, Vec::new());
    for so in [4.0, 3.0, 2.0] {
        for entry in ["ramp+helix", "arc+helix=keep"] {
            let label = format!("{entry}, stepover {so}");
            match vault_over((so, 0.0), entry, true, 0.0, "auto", 4.0, stepdown).map(|t| deepest(&t)) {
                Ok(d) => {
                    println!("{label}: {d:.3} mm deep");
                    if d <= 1.0 || d > stepdown + 1e-3 {
                        wrong.push(format!("{label}: {d:.3} mm deep"));
                    }
                }
                Err(why) => {
                    println!("{label}: refused");
                    refused += 1;
                    if !why.contains("crosses the descent of an earlier ring") {
                        wrong.push(format!("{label}: {why:.300}"));
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert!(refused > 0, "one of the jobs is refused by name");
}
