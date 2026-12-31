//! Part-and-stock-versus-fixture interpenetration (#561, #582): the one
//! check a locate, a Model-page `MoveModel` and a Fixtures-page
//! `MoveFixture` all run before they write, and the by-name warning it
//! gives - the body, the fixture and a point near the overlap. The post
//! gate asks the same question in `fixture_in_work` (#9034).
//!
//! Provenance: the inside test and the crossing test are the fixture
//! mesh's own laws (`camcraft_sim::fixture_mesh`); sampling facet centres a
//! hair inside their own body is our own design. No vendor material.
//!
//! ## The laws here
//!
//! - **A warning, never a refusal, at the move.** The move is the user's
//!   call, and the next move can put it right. The post is not: there the
//!   gate judges every toolpath against steel that cannot stand where it
//!   is drawn, so `fixture_in_work` holds it.
//! - **Samples and crossings.** A facet sample finds a body inside the
//!   other. Two bars that cross have no such sample, so the places where
//!   the two surfaces cross are read too (#9034).
//! - **Touching is not interpenetrating.** An overlap counts only from
//!   [`PENETRATION_MM`] on, so mated faces stay quiet. A facet sample
//!   stands [`TIE_MM`] short of the depth, so a shim exactly the depth thick
//!   that only touches is quiet too (#9137).
//! - **The winding is not trusted.** A closed mesh can hold bodies that
//!   wind in different ways. A sample counts when it is proven to stand in
//!   the two bodies, or when the two sides of its facet are in the other one.
//! - **An open mesh cannot say.** It is logged and judged clear. A surface
//!   that is drawn in the two windings has no inside either: `unread` tells
//!   the post gate of the two.
//! - **The fixture's setup is the frame.** Fixtures and stock are setup
//!   furniture read at their own `Location`; a part reads the setup's
//!   alignment (#326) composed on its document placement.
//! - **No fixtures, no check.** A setup without tagged workholding costs
//!   nothing.

use camcraft_sim::fixture_mesh::FixtureMesh;
use flecs_ecs::prelude::World;

use crate::geometry::{Point3, Triangle, transform_point};
use crate::model;
use crate::schema::Location;
use crate::setup_align;

/// How deep (mm) a sample must sit inside the other body to count: the
/// mated faces touch by design, and touching is not interpenetrating.
pub const PENETRATION_MM: f64 = 0.05;
/// How far short of the depth (mm) a facet sample stands (#9137, #9324).
/// A body exactly the depth thick that only touches the other puts a sample
/// at the full depth on the face that the two share, and a point on a
/// surface reads as inside (`FixtureMesh::contains`). Standing short breaks
/// that tie. It must also cover an imported mesh: an STL keeps `f32`
/// corners, so each face of a shim is off by up to 3.1e-5 mm below 1024 mm
/// (two faces 6.1e-5), and the float pad of a mesh (1e-9 of its largest
/// coordinate) stays under it to 100 m. The margin is proven to those
/// bounds; past them the reading errs to refusing. The price: a body of
/// exactly the depth thickness sunk by less than this reads as touching,
/// and a thicker body counts from an overlap of the depth less this.
pub const TIE_MM: f64 = 1e-4;
// Far under 0.001 mm, so a shim of the depth 0.001 mm in is always seen:
// checked when the crate builds.
const _: () = assert!(TIE_MM > 0.0 && TIE_MM < 1e-3);
/// At most this many facet samples per body (a stride beyond).
const MAX_SAMPLES: usize = 20_000;

/// The hint a plain move's part warning ends with.
const MOVE_HINT: &str = "check the move";
/// The hint a plain move's stock warning ends with.
const MOVE_STOCK_HINT: &str = "check the move, or the stock's allowance";

/// `t` carried by the rigid transform `d`.
#[must_use]
pub fn place(t: Triangle, d: Location) -> Triangle {
    Triangle::new(
        transform_point(t.a, d.pos, d.rot),
        transform_point(t.b, d.pos, d.rot),
        transform_point(t.c, d.pos, d.rot),
    )
}

/// A point where `body` and `steel` interpenetrate deeper than
/// [`PENETRATION_MM`], if any.
#[must_use]
pub fn clash(body: &[Triangle], steel: &[Triangle]) -> Option<[f64; 3]> {
    Solid::new(body).clash(&Solid::new(steel), PENETRATION_MM)
}

/// Do two solids share a space? One that has no inside is judged by its box.
pub(crate) fn meet(a: &Solid, b: &Solid) -> bool {
    a.unread(b, PENETRATION_MM) || a.clash(b, PENETRATION_MM).is_some()
}

/// One body under judgement. Its mesh is indexed on first use, and once,
/// however many bodies it is held against.
pub(crate) struct Solid<'a> {
    tris: &'a [Triangle],
    bounds: Option<([f64; 3], [f64; 3])>,
    mesh: std::cell::OnceCell<Option<FixtureMesh>>,
    /// Can the mesh say what is inside it?
    sure: std::cell::OnceCell<bool>,
}

impl<'a> Solid<'a> {
    pub(crate) fn new(tris: &'a [Triangle]) -> Self {
        Self { tris, bounds: bounds(tris), mesh: std::cell::OnceCell::new(), sure: std::cell::OnceCell::new() }
    }

    /// The closed solid; `None` for a mesh that cannot say, which is logged.
    fn mesh(&self) -> Option<&FixtureMesh> {
        let build = || {
            FixtureMesh::build(self.tris)
                .inspect_err(|why| tracing::info!("fixture interpenetration not judged: {why}"))
                .ok()
        };
        self.mesh.get_or_init(build).as_ref()
    }

    /// Is this a closed solid with an inside? A surface that is drawn in the
    /// two windings pairs its edges, but nothing is inside it.
    fn sure(&self) -> bool {
        *self.sure.get_or_init(|| self.mesh().is_some_and(|m| !m.has_sheet()))
    }

    /// Are the boxes of the two apart? Then the bodies are.
    pub(crate) fn apart(&self, other: &Self) -> bool {
        let (Some(a), Some(b)) = (self.bounds, other.bounds) else { return false };
        (0..3).any(|i| a.0[i] > b.1[i] || b.0[i] > a.1[i])
    }

    /// Can nobody say whether the two overlap? Their boxes do, by more than
    /// `depth` on each axis, and one of the two is not a closed solid.
    pub(crate) fn unread(&self, other: &Self, depth: f64) -> bool {
        let near = match (self.bounds, other.bounds) {
            (Some(a), Some(b)) => (0..3).all(|i| a.0[i] + depth < b.1[i] && b.0[i] + depth < a.1[i]),
            _ => !(self.tris.is_empty() || other.tris.is_empty()),
        };
        near && !(self.sure() && other.sure())
    }

    /// A point where the two interpenetrate deeper than `depth`, if any: a
    /// facet sample of either sunk inside the other, or a place where the
    /// two surfaces cross (#9034: bars that cross have no such sample).
    pub(crate) fn clash(&self, other: &Self, depth: f64) -> Option<[f64; 3]> {
        if self.apart(other) {
            return None;
        }
        let (a, b) = (self.mesh(), other.mesh());
        b.and_then(|b| sunk(self.tris, a, b, depth))
            .or_else(|| a.and_then(|a| sunk(other.tris, b, a, depth)))
            .or_else(|| a.zip(b).and_then(|(a, b)| a.overlap(b, depth)).map(|p| [p.x, p.y, p.z]))
    }
}

/// The part warning, by name, with the caller's hint.
#[must_use]
pub fn part_message(part: &str, fixture: &str, hit: [f64; 3], hint: &str) -> String {
    format!(
        "'{part}' would sit inside the fixture '{fixture}' (near {:.2}, {:.2}, {:.2}) - {hint}",
        hit[0], hit[1], hit[2]
    )
}

/// The stock warning, by name, with the caller's hint.
#[must_use]
pub fn stock_message(stock: &str, fixture: &str, hit: [f64; 3], hint: &str) -> String {
    format!(
        "the stock '{stock}' would sink into the fixture '{fixture}' (near {:.2}, {:.2}, {:.2}) - {hint}",
        hit[0], hit[1], hit[2]
    )
}

/// Warnings joined into one status line (duplicates dropped).
#[must_use]
pub fn join(mut all: Vec<String>) -> Option<String> {
    let mut seen = std::collections::HashSet::new();
    all.retain(|w| seen.insert(w.clone()));
    (!all.is_empty()).then(|| all.join("; "))
}

/// Every setup context of the document: each setup, or the implicit one.
fn contexts(world: &World) -> Vec<Option<String>> {
    let names = crate::setup::names(world);
    if names.is_empty() { vec![None] } else { names.into_iter().map(Some).collect() }
}

/// After a Model-page move (#582): the part `part` placed at `at` (its
/// document `Location`) and the following stock bodies `stocks` where the
/// move leaves them, judged against every fixture of every setup. `None`
/// when clear or when no setup has a fixture.
#[must_use]
pub fn after_part_move(world: &World, part: &str, at: Location, stocks: &[(String, Vec<Triangle>)]) -> Option<String> {
    let entity = model::find_by_name(world, part)?;
    if !setup_align::is_part(world, &entity) {
        return None;
    }
    let mut warnings = Vec::new();
    let mut tris: Option<std::sync::Arc<[Triangle]>> = None;
    for ctx in contexts(world) {
        let steel_list = crate::fixture::tagged(world, ctx.as_deref());
        if steel_list.is_empty() {
            continue;
        }
        if tris.is_none() {
            tris = model::facets_of(world, &entity);
        }
        // A part without facets has no body to judge; its stock still is,
        // and warnings from earlier setups stand.
        let pose = setup_align::alignment(world, ctx.as_deref()).map_or(at, |a| setup_align::compose(a, at));
        let body: Option<Vec<Triangle>> = tris.as_ref().map(|raw| raw.iter().map(|t| place(*t, pose)).collect());
        let own = crate::setup::stock_entity_name(world, ctx.as_deref());
        for (fname, fe) in steel_list {
            let Some(steel) = model::world_facets(world, &fe) else { continue };
            if let Some(hit) = body.as_deref().and_then(|b| clash(b, &steel)) {
                warnings.push(part_message(part, &fname, hit, MOVE_HINT));
            }
            for (sname, sbody) in stocks.iter().filter(|(n, _)| *n == own) {
                if let Some(hit) = clash(sbody, &steel) {
                    warnings.push(stock_message(sname, &fname, hit, MOVE_STOCK_HINT));
                }
            }
        }
    }
    join(warnings)
}

/// After a Fixtures-page move (#582): the fixture `fixture` placed at
/// `at`, judged against every part and the stock of its setup.
#[must_use]
pub fn after_fixture_move(world: &World, fixture: &str, at: Location) -> Option<String> {
    let fe = model::find_by_name(world, fixture)?;
    let own = model::facets_of(world, &fe)?;
    after_fixture_shape(world, fixture, &own, at)
}

/// The same check for fixture `fixture` with the mesh `facets` (its own
/// frame - a plate edit judges the plate's NEW slab before it lands).
#[must_use]
pub fn after_fixture_shape(world: &World, fixture: &str, facets: &[Triangle], at: Location) -> Option<String> {
    let fe = model::find_by_name(world, fixture)?;
    let ctx = crate::fixture::def_of(world, &fe).and_then(|d| d.setup);
    let steel: Vec<Triangle> = facets.iter().map(|t| place(*t, at)).collect();
    let mut warnings = Vec::new();
    for (pname, pe) in model::model_entities(world) {
        if !setup_align::is_part(world, &pe) {
            continue;
        }
        let Some(body) = setup_align::facets_in(world, &pe, ctx.as_deref()) else { continue };
        if let Some(hit) = clash(&body, &steel) {
            warnings.push(part_message(&pname, fixture, hit, "check the fixture's place"));
        }
    }
    let own = crate::setup::stock_entity_name(world, ctx.as_deref());
    if let Some(body) = model::find_by_name(world, &own).and_then(|e| model::world_facets(world, &e))
        && let Some(hit) = clash(&body, &steel)
    {
        warnings.push(stock_message(&own, fixture, hit, "check the fixture's place, or the stock's allowance"));
    }
    join(warnings)
}

/// How near (mm) a body's box must come to a fixture's box to count as
/// held by it (#2174): mated faces touch, float dust must not part them.
pub const HELD_MM: f64 = 0.1;

/// The parts and the setup's stock that the fixture `fixture`, standing
/// at `at`, holds or carries (#2174): each body whose box meets the
/// fixture's box within [`HELD_MM`]. Box contact is the conservative
/// reading - a body near the steel is named even when the steel only
/// stands beside it, never missed when it rests on it. Name-sorted, the
/// stock last.
#[must_use]
pub fn held_by(world: &World, fixture: &str, at: Location) -> Vec<String> {
    let Some(fe) = model::find_by_name(world, fixture) else { return Vec::new() };
    let Some(own) = model::facets_of(world, &fe) else { return Vec::new() };
    let steel: Vec<Triangle> = own.iter().map(|t| place(*t, at)).collect();
    let Some(sb) = bounds(&steel) else { return Vec::new() };
    let ctx = crate::fixture::def_of(world, &fe).and_then(|d| d.setup);
    let meets = |body: &[Triangle]| {
        bounds(body).is_some_and(|(lo, hi)| (0..3).all(|i| lo[i] <= sb.1[i] + HELD_MM && sb.0[i] <= hi[i] + HELD_MM))
    };
    let mut out: Vec<String> = model::model_entities(world)
        .into_iter()
        .filter(|(n, pe)| n != fixture && setup_align::is_part(world, pe))
        .filter(|(_, pe)| setup_align::facets_in(world, pe, ctx.as_deref()).is_some_and(|b| meets(&b)))
        .map(|(n, _)| n)
        .collect();
    out.sort();
    let stock = crate::setup::stock_entity_name(world, ctx.as_deref());
    if model::find_by_name(world, &stock).and_then(|e| model::world_facets(world, &e)).is_some_and(|b| meets(&b)) {
        out.push(stock);
    }
    out
}

/// The axis-aligned bounds of `tris` as (min, max), `None` when empty or
/// not finite.
fn bounds(tris: &[Triangle]) -> Option<([f64; 3], [f64; 3])> {
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for p in tris.iter().flat_map(|t| [t.a, t.b, t.c]) {
        for (i, v) in [p.x, p.y, p.z].into_iter().enumerate() {
            lo[i] = lo[i].min(v);
            hi[i] = hi[i].max(v);
        }
    }
    (lo.iter().chain(hi.iter()).all(|v| v.is_finite())).then_some((lo, hi))
}

/// A sample of `body` inside the closed `mesh`, if any: a point `depth` off
/// a facet centre (less [`TIE_MM`]) that stands in the mesh and in the body
/// itself (`own`, its closed solid, if it has one), or a facet with its two
/// sides in the mesh.
fn sunk(body: &[Triangle], own: Option<&FixtureMesh>, mesh: &FixtureMesh, depth: f64) -> Option<[f64; 3]> {
    let stride = body.len().div_ceil(MAX_SAMPLES).max(1);
    let reach = depth - TIE_MM;
    body.iter().step_by(stride).find_map(|t| {
        let n = (t.b - t.a).cross(t.c - t.a);
        let l = n.dot(n).sqrt();
        if !(l.is_finite() && l > 1e-12) {
            return None;
        }
        // The two sides of the facet: against its winding, and along it.
        let [back, front] = [-reach, reach].map(|d| {
            let s = d / l;
            Point3::new(
                (t.a.x + t.b.x + t.c.x) / 3.0 + n.x * s,
                (t.a.y + t.b.y + t.c.y) / 3.0 + n.y * s,
                (t.a.z + t.b.z + t.c.z) / 3.0 + n.z * s,
            )
        });
        let of_body = |q: Point3| own.is_some_and(|o| o.contains(q));
        let hit = match (mesh.contains(back), mesh.contains(front)) {
            (true, true) => back,
            (true, false) if of_body(back) => back,
            (false, true) if of_body(front) => front,
            _ => return None,
        };
        Some([hit.x, hit.y, hit.z])
    })
}
