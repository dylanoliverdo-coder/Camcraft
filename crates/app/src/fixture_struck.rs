//! Which fixture a warned move strikes (#339 slice 4): a `FixtureHit`
//! names the op, the move and the band, never the steel - the laws judge
//! every box at once. To tint the struck fixture, each fixture is judged
//! ALONE with the very laws the post gate runs ([`op_hits`]), and the
//! warned moves each one reproduces are its own. A warned move no single
//! fixture reproduces (the steel moved since generation, or two boxes
//! only convict together) is reported unresolved - never guessed.
//!
//! The post uses singleton replays to describe an existing live refusal.
//! The viewport uses them to attribute cached warnings.
//!
//! Provenance: our own composition of the existing workholding laws
//! (`camcraft_sim::verify`, the post gate's own call shape); no vendor
//! material consulted.

use std::slice;

use flecs_ecs::prelude::World;

use crate::cl::Toolpath as ClPath;
use crate::fixture::{self, FixtureBox, MeshedFixture, MACHINE_TABLE};
use crate::geometry::Point3;
use crate::model;
use crate::operation;
use crate::schema::Operation;
use crate::verify::Warning;

/// The workholding laws (c2)/(d2), mesh-refined (#339), for one op's
/// path against the given steel: exactly the post gate's per-op check.
/// `Err` names a tool body that no longer fits its tool; a missing tool
/// or no steel at all is no hit.
pub fn op_hits(
    world: &World,
    op: &Operation,
    path: &ClPath,
    turning: &[FixtureBox],
    fixed: &[FixtureBox],
    meshes: &[MeshedFixture],
) -> Result<Vec<Warning>, String> {
    op_hits_at(world, None, op, path, turning, fixed, meshes)
}

/// [`op_hits`] for the op at `op_entity` when the caller has it, so that
/// an op riding a turning chain is placed in program order by its own
/// entity (`fixture::turning_chain_at`). `Err` also names a chain track
/// that cannot be matched to the post: not judged, never clear.
pub fn op_hits_at(
    world: &World,
    op_entity: Option<&flecs_ecs::prelude::Entity>,
    op: &Operation,
    path: &ClPath,
    turning: &[FixtureBox],
    fixed: &[FixtureBox],
    meshes: &[MeshedFixture],
) -> Result<Vec<Warning>, String> {
    let joints = crate::pole_swing::mounted(world, op.setup.as_deref());
    op_hits_by(world, op_entity, op, path, (turning, fixed), meshes, joints)
}

/// The tool of an operation as the fixture laws read it.
struct JudgedTool {
    entity: flecs_ecs::prelude::Entity,
    tool: crate::tools::Tool,
    body: Option<camcraft_tools::holder_profile::HolderProfile>,
    neck: Vec<camcraft_tools::holder_profile::HolderBand>,
}

/// The tool of `op`. None: it has none.
fn judged_tool(world: &World, op: &Operation) -> Result<Option<JudgedTool>, String> {
    let Some((entity, tool)) = model::find_by_name(world, &op.tool)
        .and_then(|t| model::tool_of(world, &t).map(|d| (t, d)))
    else {
        return Ok(None);
    };
    // #368: the body's enclosing cylinder and band stack; a body that no
    // longer fits its tool is itself the problem, by name.
    // #852: the drawn neck, judged against the stored record.
    // #2199: and any holder band reaching down beside the shank.
    let stored = tool.geom();
    let neck = crate::tool_cutter::neck_of(world, &entity, &tool);
    let (tool, body) = crate::tool_body::judged(world, &entity, tool).map_err(|e| format!("tool {}: {e}", op.tool))?;
    let tool = operation::planned_tool(tool, &op.params); // #8826
    let neck = camcraft_tools::neck::shank_with_body(&stored, body.as_ref(), neck);
    Ok(Some(JudgedTool { entity, tool, body, neck }))
}

/// The bands of the tool of `op` in the spindle of `machine`, as the fixture
/// laws sweep them: for a move that no path has (#9993). None: no tool.
///
/// # Errors
/// A tool body that no longer fits its tool, by name.
pub(crate) fn steel_stack_of(world: &World, op: &Operation, machine: &crate::machine::Machine) -> Result<Option<Vec<crate::verify::SteelBand>>, String> {
    let Some(JudgedTool { tool, body, neck, .. }) = judged_tool(world, op)? else { return Ok(None) };
    let holder = crate::tool_body::stack(&tool.geom(), body.as_ref()).with_neck(neck);
    Ok(Some(crate::verify::steel_stack(&crate::undercut::fixture_geom(&tool), &holder, housing_of(Some(machine)))))
}

/// [`op_hits_at`] for a program whose post writes the joints of the solver or
/// not (`joints`, [`crate::pole_swing::JointsOf`]).
pub(crate) fn op_hits_by(
    world: &World,
    op_entity: Option<&flecs_ecs::prelude::Entity>,
    op: &Operation,
    path: &ClPath,
    steel: (&[FixtureBox], &[FixtureBox]),
    meshes: &[MeshedFixture],
    joints: bool,
) -> Result<Vec<Warning>, String> {
    hits_by_way(world, op_entity, op, path, steel, meshes, joints).map(|(hits, _)| hits)
}

/// [`op_hits_by`], and those of its hits that only the other way round of a
/// turning table has (#9841).
fn hits_by_way(
    world: &World,
    op_entity: Option<&flecs_ecs::prelude::Entity>,
    op: &Operation,
    path: &ClPath,
    (turning, fixed): (&[FixtureBox], &[FixtureBox]),
    meshes: &[MeshedFixture],
    joints: bool,
) -> Result<(Vec<Warning>, Vec<Warning>), String> {
    let Some(JudgedTool { entity: tool_entity, tool, body, neck }) = judged_tool(world, op)? else {
        return Ok((Vec::new(), Vec::new()));
    };
    // `boxes_for` already folds in the machine-derived table, so empty
    // lists mean no steel this op could strike at all.
    if turning.is_empty() && fixed.is_empty() {
        return Ok((Vec::new(), Vec::new()));
    }
    // #388: the op's own setup's machine, never the active one.
    let spindle = housing_of(crate::machine::of_setup(world, op.setup.as_deref()).1.as_ref());
    // #5773: the control may leave the path by the smoothing deviation T,
    // so steel inside that band is not proved clear. Each box grows by T,
    // and each closed mesh (its box grown the same, so that the two still
    // pair) is read with each steel band grown by T: wider, and longer at
    // each end. A move off the path by at most T in any direction stays
    // inside the grown bands, so the read is never looser than the box's.
    let swell = crate::smoothing::deviation_of(world, op);
    let (grown_turning, grown_fixed, grown_meshes);
    let (turning, fixed, meshes) = if swell > 0.0 {
        grown_turning = turning.iter().map(|b| grown(b, swell)).collect::<Vec<_>>();
        grown_fixed = fixed.iter().map(|b| grown(b, swell)).collect::<Vec<_>>();
        grown_meshes = meshes.iter().map(|m| MeshedFixture::new(m.name.clone(), grown(&m.aabb, swell), m.triangles().into())).collect::<Vec<_>>();
        (&grown_turning[..], &grown_fixed[..], &grown_meshes[..])
    } else {
        (turning, fixed, meshes)
    };
    // #1973: an op that turns the work on nested rotaries rides their chain.
    let chain = fixture::turning_chain_at(world, op_entity, op, path)?;
    let wh = crate::verify::Workholding { a_turn_short: fixture::a_turn_short_of(world, op.setup.as_deref()), turning, fixed, axis: fixture::fixed_rotary_axis_of(world, op), chain: chain.as_ref() };
    // The holder stands where the real tool puts it; the steel laws
    // sweep the head's whole envelope (#1444: a lollipop's ball runs on
    // above its neck start).
    let holder = crate::tool_body::stack(&tool.geom(), body.as_ref()).with_neck(neck);
    let geom = crate::undercut::fixture_geom(&tool);
    // #9833: a table alone that cannot give the frame of the steel that stands still.
    crate::fixture_lone_table::judged(world, op, path, (&geom, &holder), &wh, spindle, (meshes, swell))?;
    // At the table angle (#9778) on each way round (#9841), and at the B (#9840) that the post writes.
    let (mut hits, other_way) = crate::fixture_pole_b::swept_hits(world, op, path, (&geom, &holder), &wh, (spindle, meshes, swell), joints)?;
    for w in operation::picked_tool_steel_hits(world, op, path, &tool, (turning, fixed))? {
        if !hits.contains(&w) { hits.push(w); }
    }
    // #8352: the turning tool's cutting footprint on every move - the
    // nose below its centre, the steel that turns with the part revolved.
    for w in operation::lathe_footprint_steel_hits(world, op, path, &tool, (turning, fixed)).map_err(|e| format!("tool {}: {e}", op.tool))? {
        if !hits.contains(&w) { hits.push(w); }
    }
    // #1037: a lathe holder body against the same steel - the chuck
    // revolved, the tailstock standing - by generation's own law.
    if let Some(lathe) = crate::tool_body_lathe::clearance_of(world, &tool_entity) {
        for w in operation::lathe_steel_hits(world, op, path, &lathe, (turning, fixed)).map_err(|e| format!("tool {}: {e}", op.tool))? {
            if !hits.contains(&w) {
                hits.push(w);
            }
        }
    }
    Ok((hits, other_way))
}

/// The box with each face moved out by `d` (#5773).
pub(crate) fn grown(b: &FixtureBox, d: f64) -> FixtureBox {
    let out = |p: Point3, k: f64| Point3::new(p.x + k, p.y + k, p.z + k);
    FixtureBox { min: out(b.min, -d), max: out(b.max, d) }
}

// #7251: the housing and its coverage lines live in `fixture_housing`;
// the old paths stay for their callers.
pub use crate::fixture_housing::{housing_gaps, housing_not_judged, housing_of, spindle_turns, HOUSING_NOT_JUDGED};

fn single_fixture_hits(
    world: &World,
    op_entity: Option<&flecs_ecs::prelude::Entity>,
    op: &Operation,
    path: &ClPath,
    (b, fixed): (&FixtureBox, bool),
    mesh: Option<&MeshedFixture>,
    joints: bool,
) -> Result<Vec<Warning>, String> {
    let one = slice::from_ref(b);
    let steel = if fixed { (&[][..], one) } else { (one, &[][..]) };
    op_hits_by(world, op_entity, op, path, steel, mesh.map_or(&[][..], slice::from_ref), joints)
}

// The text of a refusal, one line for each hit.
#[path = "fixture_struck_text.rs"]
mod text;
pub(crate) use text::live_messages;

/// The per-op workholding laws themselves, world-free: the post gate's
/// verdict ([`op_hits`]) and the generator's - its warnings and the
/// link planner's re-judge (#339 slice 5) - all call this one law over
/// the same inputs, so a routed link is judged exactly as it posts.
#[must_use]
pub fn path_hits(
    path: &ClPath,
    tool: (&crate::tools::ToolGeom, &camcraft_tools::holder_profile::HolderStack),
    wh: &crate::verify::Workholding<'_>,
    spindle: Option<(f64, f64)>,
    meshes: &[MeshedFixture],
) -> Vec<Warning> {
    path_hits_at(path, tool, wh, spindle, meshes, operation::GOUGE_TOL)
}

/// [`path_hits`] with the chord tolerance of an arc stated: the NC
/// simulation (#7191) judges a program at its caller's tolerance.
#[must_use]
pub fn path_hits_at(
    path: &ClPath,
    (geom, holder): (&crate::tools::ToolGeom, &camcraft_tools::holder_profile::HolderStack),
    wh: &crate::verify::Workholding<'_>,
    spindle: Option<(f64, f64)>,
    meshes: &[MeshedFixture],
    chord_tol: f64,
) -> Vec<Warning> {
    padded_hits(path, (geom, holder), wh, spindle, meshes, (chord_tol, 0.0))
}

/// [`path_hits`] where the control may leave the path by `swell` (#5773): the
/// read of the post gate with smoothing on, for a path before it is posted.
pub(crate) fn swollen_hits(
    path: &ClPath,
    tool: (&crate::tools::ToolGeom, &camcraft_tools::holder_profile::HolderStack),
    wh: &crate::verify::Workholding<'_>,
    spindle: Option<(f64, f64)>,
    meshes: &[MeshedFixture],
    swell: f64,
) -> Vec<Warning> {
    let all = |boxes: &[FixtureBox]| boxes.iter().map(|b| grown(b, swell)).collect::<Vec<_>>();
    let (turning, fixed) = (all(wh.turning), all(wh.fixed));
    let meshes: Vec<_> = meshes.iter().map(|m| MeshedFixture::new(m.name.clone(), grown(&m.aabb, swell), m.triangles().into())).collect();
    let wh = crate::verify::Workholding { turning: &turning, fixed: &fixed, ..*wh };
    padded_hits(path, tool, &wh, spindle, &meshes, (operation::GOUGE_TOL, swell))
}

/// [`path_hits_at`] with each steel band of the mesh read grown by `pad`
/// (#5773: the smoothing deviation).
pub(crate) fn padded_hits(
    path: &ClPath,
    (geom, holder): (&crate::tools::ToolGeom, &camcraft_tools::holder_profile::HolderStack),
    wh: &crate::verify::Workholding<'_>,
    spindle: Option<(f64, f64)>,
    meshes: &[MeshedFixture],
    (chord_tol, pad): (f64, f64),
) -> Vec<Warning> {
    // #339: each law's hits on a meshed fixture re-read against its
    // closed mesh - the mesh only ever acquits.
    let grow = |b: crate::verify::SteelBand| crate::verify::SteelBand { lo: b.lo - pad, hi: b.hi + pad, r: b.r + pad, ..b };
    let stack: Vec<_> = crate::verify::steel_stack(geom, holder, spindle).into_iter().map(grow).collect();
    let steel = crate::verify::MeshSteel { fixtures: meshes, stack: &stack, chord_tol };
    let mut hits = crate::verify::mesh_refined(path, wh, &steel, false, |w| {
        crate::verify::bands_vs_workholding_held(path, geom, holder, w, spindle, chord_tol)
    });
    // The spindle housing rides posed rapids too (M13.8 (1)).
    hits.extend(crate::verify::mesh_refined(path, wh, &steel, true, |w| {
        crate::verify::rapids_vs_workholding_held(path, geom, holder, w, spindle)
    }));
    hits
}

/// The moves an op's cached warnings say strike a fixture, ascending.
#[must_use]
pub fn warned_moves(warnings: &[Warning]) -> Vec<usize> {
    let mut at: Vec<usize> = warnings
        .iter()
        .filter_map(|w| match w {
            Warning::FixtureHit { at, .. } => Some(*at),
            _ => None,
        })
        .collect();
    at.sort_unstable();
    at.dedup();
    at
}

/// Who an op's fixture warnings point at.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Struck {
    /// The fixtures (tagged model names, and [`MACHINE_TABLE`] for the
    /// derived table) that reproduce at least one warned move alone,
    /// name order, table last.
    pub fixtures: Vec<String>,
    /// Warned moves no single fixture reproduces today.
    pub unresolved: Vec<usize>,
    /// Every warned move, ascending.
    pub warned: Vec<usize>,
}

impl Struck {
    /// Whether `name` is one of the struck fixtures.
    #[must_use]
    pub fn names(&self, name: &str) -> bool {
        self.fixtures.iter().any(|f| f == name)
    }
}

/// Resolve the op `op_name`'s cached `FixtureHit` warnings to the
/// fixtures that cause them. `None`: no such op, no cached path, or no
/// fixture warning to resolve.
#[must_use]
pub fn struck_by(world: &World, op_name: &str) -> Option<Struck> {
    let e = model::find_by_name(world, op_name)?;
    let op = model::operation_of(world, &e)?;
    let cache = model::toolpath_of(world, &e)?;
    let warned = warned_moves(&cache.warnings);
    if warned.is_empty() {
        return None;
    }
    let ctx = op.setup.as_deref();
    let joints = crate::pole_swing::mounted(world, ctx);
    let mut fixtures = Vec::new();
    let mut covered: Vec<usize> = Vec::new();
    let mut judge = |name: String, b: FixtureBox, fixed: bool, mesh: Option<&MeshedFixture>| {
        // A tool body that no longer fits is the post gate's refusal, not
        // a fixture's: nothing is resolved through it.
        let Ok(hits) = single_fixture_hits(world, Some(&e), &op, &cache.path, (&b, fixed), mesh, joints) else {
            return;
        };
        let mine: Vec<usize> = warned_moves(&hits).into_iter().filter(|a| warned.binary_search(a).is_ok()).collect();
        if !mine.is_empty() {
            fixtures.push(name);
            covered.extend(mine);
        }
    };
    for (name, entity) in fixture::tagged(world, ctx) {
        let Some(b) = model::entity_world_aabb(world, &entity) else { continue };
        let b = FixtureBox { min: b.min, max: b.max };
        let mesh = model::world_facets(world, &entity).map(|tris| MeshedFixture::new(name.clone(), b, tris.into()));
        let fixed = fixture::def_of(world, &entity).is_some_and(|d| d.fixed);
        judge(name, b, fixed, mesh.as_ref());
    }
    if let Some(t) = fixture::table_box(world, ctx) {
        judge(MACHINE_TABLE.to_string(), t, true, None);
    }
    let unresolved = warned.iter().copied().filter(|a| !covered.contains(a)).collect();
    Some(Struck { fixtures, unresolved, warned })
}
