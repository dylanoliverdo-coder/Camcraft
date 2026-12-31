//! Steel that stands inside a stock which no operation cut yet (`seat_check`). The
//! gate reads a cut stock that is taken over (`fixture_carried`, #321). An uncut
//! one is not in its chain, so it is read here.
//!
//! - **Each body at its place.** A vise is its jaws and its bed, a chuck is its
//!   jaws: never the box round the whole fixture. So a vise that is called spare
//!   has no jaw in the stock either.
//! - **A known chord is the allowance.** A mesh that was imported with a known
//!   error can be that much nearer. With an error that nobody knows, steel in the
//!   stock is a warning: it is not known, and no depth is said.
//! - **A large known error is said.** Over [`SAID_ERROR`] it hides that much steel
//!   in the stock, so "clear" is no answer then.
//!
//! Provenance: our own geometry over `held_stock`; the scan for a stock from a
//! model is that of `fixture_carried`.

use camcraft_sim::fixture_mesh::FixtureMesh;
use flecs_ecs::prelude::World;

use super::{Finding, Level, NOT_CHECKED, Scene, Steel, finding};
use crate::accessory::Accessory;
use crate::fixture::FixtureBox;
use crate::fixture_carried::{MESH_VISIT_BUDGET, mesh_penetration_within};
use crate::geometry::{Point3, Triangle};
use crate::held_stock;
use crate::stock_sim::{SCAN_WORK_BUDGET, ScanWork};
use crate::{model, model_fidelity};

pub(super) const IN_THE_STOCK: &str = "fixture_in_the_stock";
/// A known mesh error over this is said where it is the allowance, mm. The limit
/// itself is not over it: an import with exactly 0.1 stays quiet.
const SAID_ERROR: f64 = 0.1;

/// The fixtures that stand inside the uncut stock of `s`, past a touch. What has
/// a hold in `out` is not named twice.
pub(super) fn steel_inside(world: &World, s: &Scene, out: &mut Vec<Finding>) {
    if s.held.cut() {
        return;
    }
    let mut more = Vec::new();
    for t in &s.tagged {
        // A collet is drawn with flats that stand inside its bore; it is judged all
        // round by its grip.
        let collet = matches!(t.def.accessory, Some(Accessory::ColletChuck(_)));
        // At a stock of its own an imported or drawn fixture is not judged (#8378).
        let left_out = s.held.is_own() && super::is_plain(&t.def);
        if collet || left_out || out.iter().any(|f| f.level == Level::Hold && f.setup == s.setup && f.fixture == t.name) {
            continue;
        }
        let Some((level, kind, what)) = found_in(world, s, t) else { continue };
        more.push(finding(&t.name, &s.setup, &s.held.from, level, kind, what));
    }
    out.extend(more);
}

/// #10010: the stock starts before the block where the carry starts, and nothing cuts that block itself. The steel
/// in it is held as before.
///
/// Steel that a fit seats stands at the real stock, which can reach less far down, so it can be in the uncut block
/// by right. Its hold ends only where the real stock was read and is clear of it, by the judge of the gate
/// ([`crate::fixture_carried::clear_of_the_real_stock`]). That it can have a seat is not enough.
/// While a cut before it has no path the seat is not known: the note says so, alone, as it does for a cut in the
/// setup before, and no program is written until that path is there. A hold never goes without that note.
pub(super) fn before_the_cuts(world: &World, name: &str, from: &str, out: &mut Vec<Finding>) {
    let tagged = super::steel_of(world, Some(name));
    if tagged.is_empty() {
        return;
    }
    let seated: Vec<String> = tagged.iter().filter(|s| super::has_seat(&s.def)).map(|s| s.name.clone()).collect();
    let read = held_stock::block_before_the_cuts(world, name).and_then(|h| h.map(|h| h.whole().map(|all| (h, all))).transpose());
    let mut held_by_it = Vec::new();
    match read {
        Ok(None) => return,
        Ok(Some((held, all))) => steel_inside(world, &Scene { world, held, all, tagged, setup: name.to_owned(), word: None }, &mut held_by_it),
        Err(why) => held_by_it.extend(tagged.iter().map(|t| {
            let what = format!("whether it stands inside the stock that '{from}' leaves is not known: {why}");
            finding(&t.name, name, from, Level::Hold, IN_THE_STOCK, what)
        })),
    }
    let waits = held_stock::waits(world, name).is_some();
    for f in held_by_it {
        if !seated.contains(&f.fixture) || !waits && !crate::fixture_carried::clear_of_the_real_stock(world, name, &f.fixture) {
            out.push(f);
        } else if !waits && let Some(op) = held_stock::waits_from_the_start(world, name) {
            // Clear of the picked block, and the simulation has no body yet that says the same.
            out.push(waits_for(&f.fixture, name, from, &op));
        }
    }
}

/// The note of a seat that is not known until `op` has its path.
pub(super) fn waits_for(fixture: &str, name: &str, from: &str, op: &str) -> Finding {
    finding(fixture, name, from, Level::Note, "fixture_seat_waits", format!("its seat is not known yet: {op} has no current toolpath"))
}

fn found_in(world: &World, s: &Scene, t: &Steel) -> Option<(Level, &'static str, String)> {
    let (a, b, tol) = (t.solid?, s.all, s.held.tol);
    let shared = |p: f64, q: f64, r: f64, v: f64| q.min(v) - p.max(r) > tol;
    // Most fixtures only touch the box of the stock.
    let near = shared(a.min.x, a.max.x, b.min.x, b.max.x) && shared(a.min.y, a.max.y, b.min.y, b.max.y) && shared(a.min.z, a.max.z, b.min.z, b.max.z);
    let e = near.then(|| model::find_by_name(world, &t.name)).flatten()?;
    let stock = s.held.words();
    let unchecked = |why: &str| Some((Level::Unchecked, NOT_CHECKED, format!("whether it stands inside {stock} is not checked: {why}")));
    let chord = model_fidelity::chord_of(world, &e).unwrap_or(0.0);
    if model_fidelity::is_unknown(chord) {
        return unchecked("nobody knows how exact its mesh is");
    }
    let Some(facets) = model::world_facets(world, &e) else { return unchecked("its mesh cannot be read") };
    match met(s, &facets, tol + chord) {
        Met::Clear if chord > SAID_ERROR + 1e-9 => unchecked(&format!("its mesh is known to {chord:.3} mm only")),
        Met::Clear => None,
        Met::Inside => Some((Level::Hold, IN_THE_STOCK, format!("a part of it stands inside {stock}: move it, or change the stock"))),
        // Nothing was measured: at an own stock that is said only (#8378).
        Met::Spent if s.held.is_own() => unchecked("the check spent its work budget"),
        Met::Spent => Some((Level::Hold, IN_THE_STOCK, format!("whether it stands inside {stock} is not known: the check spent its work budget. Simplify its mesh"))),
        Met::Open => unchecked("its mesh is not closed"),
    }
}

/// What is known of steel in the stock.
enum Met {
    Clear,
    Inside,
    Spent,
    Open,
}

/// Is a body of `facets` in the stock, deeper than `allow`?
fn met(s: &Scene, facets: &[Triangle], allow: f64) -> Met {
    match s.held.entered_by(facets, allow) {
        Some(true) => return Met::Inside,
        Some(false) => return Met::Clear,
        None => {}
    }
    // A stock from a model against steel that is no plain block: the scan.
    let Ok(mesh) = FixtureMesh::build(facets) else { return Met::Open };
    let mut all = facets.iter().flat_map(|t| [t.a, t.b, t.c]);
    let Some(first) = all.next() else { return Met::Open };
    let b = all.fold(FixtureBox { min: first, max: first }, |b, p| FixtureBox {
        min: Point3::new(b.min.x.min(p.x), b.min.y.min(p.y), b.min.z.min(p.z)),
        max: Point3::new(b.max.x.max(p.x), b.max.y.max(p.y), b.max.z.max(p.z)),
    });
    let (mut budget, mut work) = (MESH_VISIT_BUDGET, ScanWork::new(SCAN_WORK_BUDGET));
    let depth = mesh_penetration_within(s.held.body(), &b, &mesh, &mut budget, &mut work);
    // What a spent scan says is the box round the fixture, and no answer.
    if work.spent() || budget == 0 {
        return Met::Spent;
    }
    if depth.is_some_and(|d| d > allow) { Met::Inside } else { Met::Clear }
}
