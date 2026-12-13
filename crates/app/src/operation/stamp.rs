

use super::*;

/// Inputs an operation depends on: tool (name and numerics), parameters,
/// and the source's placement and shape. `None` when a referenced entity
/// is gone - an unresolvable digest is never equal to a stored one, which
/// is exactly the "Stale" reading a deleted tool should give.
/// The digest of an operation's inputs as they stand right now.
/// `op_name` is the operation's own name: re-machining digests the
/// program AHEAD of it (M3.1 D), and its position can be edited, so
/// the name is part of the question. Callers that build a stamp for an
/// operation that has no entity yet (or none that matters) pass `""`,
/// which reads as "no predecessors" and writes no rest term.
/// The generator-output version (#3704): the second rule at the salt. A
/// change of generator output that fixes a defect bumps this number in the
/// same PR, and every cache a project saved under the old number reads
/// Stale once and clears on regenerate. A refactor whose output stays
/// byte-identical does not bump it.
/// 2 (#2443): Auto chose a drill cycle from the depth below the R plane,
/// not the depth in material, so a shallow hole under a tall R plane got
/// a peck cycle; a cache with the old cycle reads Stale.
/// 3 (#4798): the drill kernels changed an entered peck below 0.25 d, and
/// a radial through hole stopped without the drill point; a cache with the
/// old pecks or the old depth reads Stale.
/// 4 (#5781): under a WCS yaw a 2D Pocket plunged down a typed pre-drilled
/// entry point at the turned place; a cache with the old plunge reads Stale.
/// 5 (#5640): a pocket-family include that adds no area refuses by name
/// (`INCLUDE_ADDS_NOTHING`) instead of cutting the whole area; a cache from
/// the 4 law (#5781 only) reads Stale and the post refuses it.
/// 6 (#6048): a 2D Pocket step below the 1 um posting lattice is refused
/// by name; a cache with the old zero-word moves reads Stale.
/// 7 (#6138): a lower level's entry rapid of a 2D Contour, Bore, Circular,
/// Pocket or Adaptive stops at the plunge height over the floor above; a
/// cache with the old low entry rapid reads Stale.
pub const GENERATOR_OUTPUT_VERSION: u64 = 7;

#[must_use]
/// `setup` is the operation's declared setup (M3.2 A): the stock entity,
/// the resolved heights and the re-machining mask all read it, so an
/// operation that switches setups stamps like the world it would
/// machine. `None` is the first setup - bit-for-bit the old stamp in a
/// document without setups (the implicit-setup law).
pub fn current_stamp(
    world: &World,
    tool_name: &str,
    src: &SrcRef,
    params: &OpParams,
    op_name: &str,
    setup: Option<&str>,
) -> Option<GenStamp> {
    stamp_at(world, tool_name, src, params, op_name, setup, GENERATOR_OUTPUT_VERSION)
}

#[cfg(test)]
thread_local! {
    /// Test seam (#5766): digest as a document saved before the salt did.
    static SKIP_R_PLANE_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Test seam (#5617): digest as a document saved before the hidden-rest salt did.
    static SKIP_HIDDEN_REST_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_r_plane_salt() -> bool {
    SKIP_R_PLANE_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_r_plane_salt() -> bool {
    false
}

#[cfg(test)]
fn skip_hidden_rest_salt() -> bool {
    SKIP_HIDDEN_REST_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_hidden_rest_salt() -> bool {
    false
}

/// The digest at an explicit generator-output version - the test seam for
/// the #3704 rule: version - 1 is the stamp a document saved before a bump
/// carries.
pub(super) fn stamp_at(
    world: &World,
    tool_name: &str,
    src: &SrcRef,
    params: &OpParams,
    op_name: &str,
    setup: Option<&str>,
    generator_version: u64,
) -> Option<GenStamp> {
    stamp_salted(world, tool_name, src, params, op_name, setup, generator_version, true)
}

/// [`stamp_at`] with the #5681 thin-stock salt on or off - the test seam
/// for that salt: `false` is the stamp a document saved before #5681
/// carries.
#[allow(clippy::too_many_arguments)] // stamp_at's inputs and the one salt seam
fn stamp_salted(
    world: &World,
    tool_name: &str,
    src: &SrcRef,
    params: &OpParams,
    op_name: &str,
    setup: Option<&str>,
    generator_version: u64,
    thin_stock_5681: bool,
) -> Option<GenStamp> {
    stamp_full(world, tool_name, src, params, op_name, setup, generator_version, thin_stock_5681, SKIN_SALT)
}

/// The skin-law salt: #5680, moved by #6190 (a rapid's corner band no
/// longer reads cleared, so a 5680-era cache reads Stale once).
const SKIN_SALT: &[u8] = b"pocket3d-skin-lift-6190";

/// The stamp a project saved under an older skin law carries: `salt` is
/// that law's salt, empty before #5680 (the test seam of that salt).
#[cfg(test)]
fn stamp_skin_era(world: &World, tool_name: &str, src: &SrcRef, params: &OpParams, op_name: &str, setup: Option<&str>, salt: &[u8]) -> Option<GenStamp> {
    stamp_full(world, tool_name, src, params, op_name, setup, GENERATOR_OUTPUT_VERSION, true, salt)
}

// One slot per input the digest reads, plus the #5681 and skin-law seams.
#[allow(clippy::too_many_arguments)]
fn stamp_full(
    world: &World,
    tool_name: &str,
    src: &SrcRef,
    params: &OpParams,
    op_name: &str,
    setup: Option<&str>,
    generator_version: u64,
    thin_stock_5681: bool,
    skin_salt: &[u8],
) -> Option<GenStamp> {
    let mut h = std::hash::DefaultHasher::new();
    // v2: heights became From+Offset expressions and their resolved
    // sources feed the digest - every op cached under v1 reads Stale
    // once and clears on regenerate (same one-time churn as the
    // b3eaebc stamp move, the mechanism working, not broken).
    // (M4.3: the salt says camcraft - a one-time Stale read for
    // documents saved under the old salt, the same churn the version
    // bumps produce, working as designed.)
    // v3 (#2152): the rapid law began to judge a traverse AT the
    // clearance plane (#2121). The post gate trusts the verdicts a cache
    // carries, so a cache judged under the old law must not read fresh:
    // it reads Stale once and the post refuses it until a regenerate.
    // v4 (#2901): the opening rapid of a clearance-seeded path starts
    // over its own entry, not over the WCS origin (#2382). A v3 cache
    // holds the invented rapid from the origin, and its fixture and
    // rapid verdicts judged it: it reads Stale once and regenerates.
    // Bump this salt again whenever a verify law a cache records changes.
    h.write(b"camcraft-op-stamp-v4");
    // (#3704) The second rule at this salt: a change of generator output
    // that fixes a defect makes old caches stale. The PR that changes what
    // a generator emits - a moved start, dive, lead, level or entry, any
    // emitted move - bumps GENERATOR_OUTPUT_VERSION above in the same PR.
    // Every cache stamped under the lower number reads Stale once and
    // clears on regenerate (the one-time churn the salt bumps above
    // produce; one knob for the output itself, beside the verify-law
    // knobs). A refactor whose output is byte-identical does not bump it.
    // PR #3684 changed where the levels above a tabbed contour start and
    // would have bumped it, so the project saved before it reads Stale
    // instead of posting the old 18 mm plunge at the first tab window.
    h.write_u64(generator_version);
    // #4062: cached milling envelopes have no finished-part verdict
    // for vertical rapids until the operation is generated again.
    let kind = params.kind().info();
    if kind.mode == crate::verify::Mode::Envelope && kind.section != Section::Turning {
        h.write(b"vertical-rapid-part-4062");
    }
    // #5617: milling Envelope and Rotary hidden-rest now reads the setup stock
    // solid; pre-fix saved caches can hold a stale blocking Envelope warning
    // until regenerated. Turning envelopes use `envelope_scan_turned`.
    if matches!(kind.mode, crate::verify::Mode::Envelope | crate::verify::Mode::Rotary)
        && kind.section != Section::Turning
        && !skip_hidden_rest_salt()
    {
        h.write(b"finish-envelope-hidden-rest-stock-5617");
    }
    // Closed model chamfers now verify the arcs that will post (#6382: Auto on picked rings is salted too).
    if super::contour_auto_pick::chamfer_stamp_salt(src, params, &mut h) {
        h.write(b"closed-model-chamfer-arcs-4411");
    }
    // #4649: published sketch chamfers could cache overlapping rides before
    // selection validation. Regenerate those caches without churning models.
    let sketch_chamfer = super::is_sketch_chamfer(world, src, params);
    if sketch_chamfer {
        h.write(b"closed-sketch-chamfer-selection-4649-v2");
    }
    // #5609: a pocket on a picked layer could cache a path made without a
    // loop that the chainer rejected. Those caches read Stale; a layer that
    // chains whole keeps its stamp.
    if super::area_sketch::lost_picked_geometry(world, src, params) {
        h.write(b"picked-layer-lost-loop-5609");
    }
    // #5680: a 3D Pocket that keeps less stock than an operation ahead of
    // it feeds its links through the skin that operation left, and verify
    // judges its rapids against that skin. Only those caches read Stale
    // once; a 3D Pocket with no thicker leave ahead keeps its stamp.
    if !skin_salt.is_empty() && crate::rest::thicker_leave_ahead(world, op_name, params) {
        h.write(skin_salt);
    }
    // #5821: the 2D start-side air entry reads a model stock's whole
    // silhouette; only those caches read Stale once.
    super::stamp_air_stock::write(world, setup, params, &mut h);
    traverse::write(world, setup, params, &mut h); // the traverse-law salts (#2965 to #3100, #6021), in their old order
    super::stamp_6124::write(src, params, &mut h); // #6124: whole-model 3D roughs
    let w = |h: &mut std::hash::DefaultHasher, v: f64| h.write(&v.to_bits().to_le_bytes());
    // #3406: turning the part changes generation and verification,
    // including the axial Drill law. A mode edit invalidates the cache.
    if crate::part_in_spindle::of(world, setup).is_some() {
        h.write(crate::part_in_spindle::work_kind(world, setup).word().as_bytes());
    }
    super::stamp_tool::write(world, tool_name, params, &mut h)?;
    if let OpParams::WireContour(op) = params {
        super::wire_op::stamp_condition(world, setup, tool_name, op, &mut h);
    }
    // #541: the sinker burn places its tip one spark gap above the floor,
    // read from the setup machine's condition - a re-stated gap (or a
    // condition gone) is a different burn, marked Stale through here.
    // (The electrode itself - kind and face width - is `stamp_tool`'s.)
    // #544: so is a re-stated orbit list or maximum orbit radius.
    if let OpParams::SinkerBurn(p) = params {
        h.write(b"sinker-gap");
        match super::sinker_op::burn_gap(world, setup, p) {
            Ok(g) => w(&mut h, g),
            Err(e) => h.write(e.as_bytes()),
        }
        // #543: a rough or finish reads its condition's undersize, and a
        // finish the rough it follows - a re-stated undersize, or a
        // rough added, removed or re-sized, is a different judgement.
        if let Some(read) = super::sinker_pass::read_pass(world, op_name, setup, p) {
            h.write(b"sinker-pass");
            match read {
                Ok(r) => {
                    w(&mut h, r.undersize);
                    if let Some((name, u)) = r.rough {
                        h.write(name.as_bytes());
                        w(&mut h, u);
                    }
                }
                Err(e) => h.write(e.as_bytes()),
            }
        }
        // #546: and the condition's stated wear rate - a re-stated rate
        // is a different (compensated) burn. Nothing when unstated.
        if let Some(r) = super::sinker_wear_op::condition_wear(world, setup, p) {
            h.write(b"sinker-wear");
            w(&mut h, r);
        }
    }
    // #545: the side burn's gap too, behind its allowance law.
    if let OpParams::SinkerSideBurn(p) = params {
        h.write(b"sinker-side-gap");
        match super::sinker_side_op::side_gap(world, setup, p) {
            Ok(g) => w(&mut h, g),
            Err(e) => h.write(e.as_bytes()),
        }
    }
    params.stamp_with(world, setup, Some(src), &mut h);
    super::contour_sketch_pick::stamp_authored_direction(world, src, params, &mut h);
    if let OpParams::Deburr { exclude_edges, .. } | OpParams::MultiAxisDeburr { exclude_edges, .. } = params {
        super::deburr_picks::stamp_inputs(world, setup, src, exclude_edges, &mut h)?;
    }
    // #5637 (holder's own outline): a Multi-Axis Deburr cache saved before the holder
    // sweep can hold an old path or a false gouge under `OpStatus::Ok`: Stale once.
    super::stamp_deburr_holder::salt(world, tool_name, params, &mut h);
    super::stamp_deburr::write(params, &mut h);
    // #2848: a rotary op's picks named the whole model before. A path
    // cached under that reading is stale until the op is generated again.
    if matches!(src, SrcRef::Selection(_))
        && matches!(params, OpParams::RotaryContour { .. } | OpParams::RotaryParallel { .. } | OpParams::RotaryOffset { .. })
    {
        h.write(b"rotary-picked-faces-v1");
    }
    // #5681: a 3D Pocket on a stock read from a model proves its air
    // entry against the stock's whole silhouette now, and its post gate
    // reads law (d4) there. A cache made before can hold a plunge through
    // a thin flange with no verdict on it: it reads Stale once. A box or
    // cylinder stock keeps its stamp.
    if thin_stock_5681 && matches!(params, OpParams::Pocket3D { .. }) && super::stamp_stock::stock_from_model(world, setup) {
        h.write(b"thin-stock-air-5681");
    }
    // #3452: a part-off cached before the kerf moved to the chuck side of
    // the end face cut half a blade into the part. Such a path is stale
    // until the op is generated again (and judged by the kerf law).
    if matches!(params, OpParams::Part { .. }) {
        h.write(b"part-off-kerf-side-v1");
    }
    // #326: the setup's part alignment is a moved input for every op of
    // the setup (the parts it machines, verifies against or measures
    // heights from). Written only when one is set, so no stamp of an
    // as-modelled setup changes.
    if let Some(a) = crate::setup_align::alignment(world, setup) {
        h.write(b"part-alignment");
        for v in [a.pos.x, a.pos.y, a.pos.z, a.rot[0], a.rot[1], a.rot[2], a.rot[3]] {
            w(&mut h, v);
        }
    }
    // #320: a picked stock source is a moved input for every op of the
    // setup (the material it machines). Written only once picked, so no
    // stamp of an untouched setup changes.
    if let Some(src) = crate::setup::effective(world, setup).and_then(|s| crate::setup_stock::stored(world, &s)) {
        h.write(b"stock-source");
        h.write(src.word().as_bytes());
    }
    // Issue #62: a kind that turns about the spindle measures every
    // diameter from its work offset's origin, so moving that origin is
    // a moved input - the op goes Stale. Written only off the world
    // origin, so no digest of an op on an untouched offset changes.
    if super::spindle_law::turns(world, setup, params) {
        let (_, o) = crate::posting::wcs_context(world, setup);
        if o != [0.0; 3] {
            h.write(b"spindle-origin");
            for v in o {
                w(&mut h, v);
            }
        }
    }
    if super::wcs_yaw::op_applies(crate::machine::kind_of_setup(world, setup), params)
        && let Some(deg) = crate::posting::wcs_yaw(world, setup)
    {
        let (_, o) = crate::posting::wcs_context(world, setup);
        h.write(b"wcs-yaw");
        w(&mut h, deg);
        w(&mut h, o[0]);
        w(&mut h, o[1]);
    }
    // #2772 parts 1-2: a stated rotation axis is a moved input of the
    // rotary kinds. The machine's stated lines (and the work offset's
    // origin each is anchored through) move the axis the path turns
    // about, so a change stales the cache. Written only when a line
    // is stated: no stamp of an op on a machine that states none (or
    // with no machine at all) moves. A garbled or leaning stated line
    // rides as its own refusal text - the digest of a refused op is
    // the refusal, never a silent axis.
    if matches!(
        params,
        OpParams::RotaryContour { .. } | OpParams::RotaryParallel { .. } | OpParams::RotaryOffset { .. }
            | OpParams::RotaryFlow { .. }
            | OpParams::RotaryGuided { .. }
    ) {
        match crate::rotary_stated::axis_lines(world, setup, params) {
            Some(Ok(lines)) => {
                h.write(b"rotary-stated-axis");
                for (_, l) in &lines {
                    for v in [l.origin.x, l.origin.y, l.origin.z, l.dir.x, l.dir.y, l.dir.z] {
                        w(&mut h, v);
                    }
                }
                // The anchor itself: a moved work offset moves every
                // stated line with it.
                let (_, o) = crate::posting::wcs_context(world, setup);
                for v in o {
                    w(&mut h, v);
                }
            }
            Some(Err(e)) => {
                h.write(b"rotary-stated-axis");
                h.write(e.to_string().as_bytes());
            }
            None => {}
        }
    }
    match src {
        SrcRef::Stock => {
            h.write_u8(b'S');
            let stock_name = crate::setup::stock_entity_name(world, setup);
            let entity = model::find_by_name(world, &stock_name)?;
            super::stamp_stock::write_stock_source(world, &entity, &mut h)?;
        }
        SrcRef::Entity(name) => {
            h.write_u8(b'E');
            h.write(name.as_bytes());
            let entity = model::find_by_name(world, name)?;
            if let Some(sketch) = crate::sketch::sketch_of(world, &entity) {
                let pose = crate::sketch::world_pose(world, &entity)?;
                for v in [pose.pos.x, pose.pos.y, pose.pos.z, pose.rot[0], pose.rot[1], pose.rot[2], pose.rot[3]] {
                    w(&mut h, v);
                }
                write_sketch_digest(&sketch, &mut h);
                if sketch_chamfer {
                    h.write_u64(sketch.data.primitive_signature());
                }
            } else {
                // #326: the pose in the setup's frame (as modelled: the
                // document `Location`, the bytes every older stamp read).
                let loc = crate::setup_align::pose_in(world, &entity, setup).unwrap_or_default();
                for v in [loc.pos.x, loc.pos.y, loc.pos.z, loc.rot[0], loc.rot[1], loc.rot[2], loc.rot[3]] {
                    w(&mut h, v);
                }
                // M3.1 A: the revision signature, not count + bounds. Facet
                // count and AABB are coincidences waiting to happen - a solid
                // that keeps both while moving material (the diamond where the
                // cube was) must read Stale, and a re-tessellation of the same
                // faces must not. Face ids are local-frame content hashes, so
                // the transform hashed above carries all the placement.
                h.write_u64(model::geometry_signature(world, &entity)?);
                crate::model_fidelity::write_stamp(world, &entity, &mut h);
            }
        }
        SrcRef::Selection(items) => {
            // b'L', not b'S': the Stock arm already owns that byte, and a
            // digest that collides across source kinds is a staleness bug.
            h.write_u8(b'L');
            h.write_usize(items.len());
            let mut digested: Vec<&str> = Vec::new();
            for g in items {
                h.write_u8(match &g.feature {
                    FeatureSel::Face(_) => 0,
                    FeatureSel::Chain(_) => 1,
                    FeatureSel::Patch(_) => 2,
                    FeatureSel::Vertex(_) => 3,
                    FeatureSel::SketchChain(_) => 4,
                    FeatureSel::SketchLayer(_) => 5,
                });
                h.write_usize(g.entity.len());
                h.write(g.entity.as_bytes());
                match &g.feature {
                    FeatureSel::SketchChain(id) => h.write(&id.0.to_le_bytes()),
                    FeatureSel::SketchLayer(layer) => {
                        h.write_usize(layer.len());
                        h.write(layer.as_bytes());
                    }
                    _ => h.write_u64(g.feature.id()),
                }
                let entity = model::find_by_name(world, &g.entity)?;
                if !digested.contains(&g.entity.as_str()) {
                    digested.push(g.entity.as_str());
                    if let Some(sketch) = crate::sketch::sketch_of(world, &entity) {
                        let pose = crate::sketch::world_pose(world, &entity)?;
                        for v in [
                            pose.pos.x,
                            pose.pos.y,
                            pose.pos.z,
                            pose.rot[0],
                            pose.rot[1],
                            pose.rot[2],
                            pose.rot[3],
                        ] {
                            w(&mut h, v);
                        }
                        if super::wire_sketch::selected(src, params) {
                            super::wire_sketch::stamp(world, setup, op_name, &sketch, &mut h);
                        } else {
                            write_sketch_digest(&sketch, &mut h);
                        }
                        if sketch_chamfer {
                            // This source traversal already digests each
                            // drawing once, including nonadjacent picks.
                            h.write_u64(sketch.data.primitive_signature());
                        }
                    } else {
                        let loc = crate::setup_align::pose_in(world, &entity, setup).unwrap_or_default();
                        for v in [
                            loc.pos.x,
                            loc.pos.y,
                            loc.pos.z,
                            loc.rot[0],
                            loc.rot[1],
                            loc.rot[2],
                            loc.rot[3],
                        ] {
                            w(&mut h, v);
                        }
                        h.write_u64(model::geometry_signature(world, &entity)?);
                        crate::model_fidelity::write_stamp(world, &entity, &mut h);
                    }
                }
            }
        }
    }
    // Issue #156 (generalising #77/#91's Drill term): every op whose verdict reads
    // the setup's stock beside its source - the rapid-in-stock laws, the prior
    // acquittal, the reach, R-plane and meridian laws - digests that stock, so a
    // stock edit after generation reads Stale and the post refuses until it is
    // regenerated. The set is `stamp_stock::reads_setup_stock`'s.
    if super::stamp_stock::reads_setup_stock(src) {
        super::stamp_stock::write_setup_stock(world, setup, &mut h)?;
    }
    // M3.1 D re-machining: the program AHEAD is an input too - a 3D
    // pocket consumes what earlier operations leave standing, so when
    // their recorded PATHS or their order move, its cached path no
    // longer describes the same cut. With nothing ahead of it nothing
    // is written: first operations' and other kinds' stamps are
    // bit-for-bit what they were before stage D (the inert-data law).
    // Issue #89: an axial Drill's reach, R-plane and holder laws read
    // what the program ahead removed. Issue #109: so does every
    // unposed op's rapid law (prior acquittal, pilot and facing
    // credits) - each carries the digest (one-time Stale, by design).
    // #319: a posed op in a setup entered with a carried body judges the
    // stock that body spans, so it digests the same chain - only then.
    let digest = if super::drill_prior::reads_prior(params) {
        crate::rest::prior_digest(world, op_name, setup)
    } else {
        crate::rest::carried_digest(world, op_name, setup)
    };
    if let Some(digest) = digest {
        h.write_u8(b'R');
        h.write_u64(digest);
    }
    super::tap_pair::stamp_into(&mut h, world, op_name, tool_name, params, setup); // #6125
    // M3.2 B what-the-program-clamps-to is deliberately NOT here.
    // Workholding - user fixtures and the machine-derived table and
    // spindle bands - rides the post's LIVE verification gate, exactly
    // like the M2.3 machine limits: "load the roomy one and the same
    // program still posts" is the user-facing law, and the gate
    // re-checks the steel here and now, so a moved vise can never post
    // silently without churning a single stamp. Generation still
    // reports fixture warnings early (the verify call below reads the
    // boxes live); staleness from workholding is the failure mode this
    // keeps out (see RECOMMENDED.md, the M2.3-law extension).
    Some(GenStamp(h.finish()))
}

/// Derived status of one entity: never stored, always recomputed from the
/// cache, the stamp and the live world (AGENTS.md: commands own fields).
#[must_use]
pub fn status_of(world: &World, entity: &flecs_ecs::prelude::Entity) -> OpStatus {
    let Some(op) = model::operation_of(world, entity) else {
        return OpStatus::Never;
    };
    let name = model::name_of(world, entity).unwrap_or_default();
    // #4480: a failure record for the inputs as they are now comes first.
    // A record about the program ahead applies while it is still not ready.
    if super::failure_of(world, entity).is_some_and(|f| {
        Some(f.stamp) == op_stamp(world, &op, &name)
            && (!f.ahead || super::rest_op::ahead_not_ready(world, &name, &op))
    }) {
        return OpStatus::Failed;
    }
    if !model::toolpath_nonempty(world, entity) {
        return OpStatus::Never; // no cache or a cache with no moves is no cache
    }
    match (op.stamp, op_stamp(world, &op, &name)) {
        (Some(stored), Some(now)) if stored == now => OpStatus::Ok,
        _ => OpStatus::Stale,
    }
}

/// Why an operation reads Stale, phrased for a user who can act on it
/// (M3.1 C). The stamp is a single digest, so it cannot itself say what
/// moved; this asks the world the cheap live questions instead - the
/// ones whose answer is true independent of history: is the tool still
/// there, does each referenced entity still exist, does each picked
/// feature id still exist in its entity's live geometry, can every
/// height still resolve. When none of them fires, the honest answer is
/// the general one: something the generation read has changed. None
/// when the operation is not Stale.
#[must_use]
pub fn stale_reason(
    world: &flecs_ecs::prelude::World,
    entity: &flecs_ecs::prelude::Entity,
) -> Option<String> {
    if status_of(world, entity) != OpStatus::Stale {
        return None;
    }
    let op = model::operation_of(world, entity)?;
    match model::find_by_name(world, &op.tool) {
        None => return Some(format!("its tool '{}' no longer exists", op.tool)),
        Some(t) if !model::is_tool(world, &t) => {
            return Some(format!("'{}' is no longer a tool", op.tool));
        }
        _ => {}
    }
    if let OpParams::WireContour(w) = &op.params
        && let Err(why) = super::wire_op::condition_of(world, op.setup.as_deref(), &op.tool, w)
    {
        return Some(why);
    }
    match &op.src {
        SrcRef::Stock => {
            let stock_name = crate::setup::stock_entity_name(world, op.setup.as_deref());
            if model::find_by_name(world, &stock_name).is_none() {
                return Some("the stock no longer exists - set it up again".into());
            }
        }
        SrcRef::Entity(name) => {
            if model::find_by_name(world, name).is_none() {
                return Some(format!("its geometry source '{name}' was deleted"));
            }
        }
        SrcRef::Selection(items) => {
            for g in items {
                let Some(e) = model::find_by_name(world, &g.entity) else {
                    return Some(format!("'{}' was deleted", g.entity));
                };
                if let Some(sketch) = crate::sketch::sketch_of(world, &e) {
                    let ok = match &g.feature {
                        FeatureSel::SketchChain(id) => sketch.data.chains().find(*id).is_some(),
                        FeatureSel::SketchLayer(layer) => sketch.data.layers().iter().any(|l| l == layer),
                        _ => false,
                    };
                    if !ok {
                        return Some(format!(
                            "the picked feature of '{}' no longer exists in the DXF profile",
                            g.entity
                        ));
                    }
                    continue;
                }
                let Some(tris) = model::facets_of(world, &e) else {
                    return Some(format!("'{}' no longer carries geometry", g.entity));
                };
                let features = model::features_of_local(&tris);
                let (present, what) = match g.feature {
                    FeatureSel::Face(id) => (
                        revision::face_ids(&features).binary_search(&id).is_ok(),
                        "face",
                    ),
                    FeatureSel::Patch(id) => (
                        revision::patch_ids(&features).binary_search(&id).is_ok(),
                        "welded face",
                    ),
                    FeatureSel::Chain(id) => (
                        revision::chain_ids(&features).binary_search(&id).is_ok(),
                        "edge chain",
                    ),
                    FeatureSel::Vertex(id) => (
                        crate::geometry::feature::vertex_ids(&features).binary_search(&id).is_ok(),
                        "vertex",
                    ),
                    FeatureSel::SketchChain(_) | FeatureSel::SketchLayer(_) => (false, "sketch feature"),
                };
                if !present {
                    return Some(format!(
                        "the picked {what} of '{}' no longer exists - the geometry moved",
                        g.entity
                    ));
                }
            }
        }
    }
    for h in collect_heights(&op.params) {
        if let Some(missing) =
            missing_source(world, op.setup.as_deref(), Some(&op.src), h.reference)
        {
            return Some(format!("a height is measured from {missing}"));
        }
    }
    if let Some(why) = area_stale_reason(world, &op) {
        return Some(why);
    }
    // M3.1 D: the program ahead is the LAST question, and reaching it
    // forces the answer: every own-input question above came back
    // clean while the stamp still mismatches, so a cutting
    // predecessor's recorded path is what moved - whatever its own
    // status reads.
    if super::drill_prior::reads_prior(&op.params)
        && let Some(name) = model::name_of(world, entity)
        && let Some(why) = crate::rest::prior_stale(world, &name, op.setup.as_deref())
    {
        return Some(why);
    }
    Some("the geometry or tool inputs changed since it was generated".into())
}

pub(super) fn write_sketch_digest(sketch: &crate::schema::Sketch, h: &mut std::hash::DefaultHasher) {
    h.write(b"sketch-data");
    if let Some(s) = &sketch.setup {
        h.write_u8(1);
        h.write_usize(s.len());
        h.write(s.as_bytes());
    } else {
        h.write_u8(0);
    }
    h.write(&sketch.data.join_tolerance().to_bits().to_le_bytes());
    let layers = sketch.data.layers();
    h.write_usize(layers.len());
    for l in layers {
        h.write_usize(l.len());
        h.write(l.as_bytes());
    }
    let chains = sketch.data.chains();
    h.write_usize(chains.closed.len());
    for c in &chains.closed {
        h.write(&c.id.0.to_le_bytes());
    }
    h.write_usize(chains.open.len());
    for c in &chains.open {
        h.write(&c.id.0.to_le_bytes());
    }
    h.write_usize(chains.rejected.len());
}

#[path = "stamp_swarf.rs"]
mod swarf;

#[path = "stamp_traverse.rs"]
mod traverse;

#[cfg(test)]
#[path = "stamp_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "stamp_skin_tests.rs"]
mod skin_tests;

#[cfg(test)]
#[path = "stamp_5681_tests.rs"]
mod thin_stock_tests;
#[cfg(test)]
#[path = "stamp_5617_tests.rs"]
mod hidden_rest_5617_tests;
