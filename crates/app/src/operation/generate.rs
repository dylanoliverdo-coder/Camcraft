use super::*;

/// Generate the path for an operation as the world stands now, and verify
/// it. Reads only; the caller stores whatever comes back. The error class
/// is `GenError` for both setup problems (missing tool/stock, unusable
/// geometry) and generator refusals - commands surface them at
/// construction, so nothing half-generated reaches the world.
/// `op_name` is the operation's own name, needed by re-machining to find
/// the program ahead of it (M3.1 D); callers generating a params preview
/// for an operation that has no entity (or none that matters) pass `""`,
/// which reads as "nothing ahead" and generates against the bare stock.
pub fn generate(
    world: &World,
    op: &Operation,
    op_name: &str,
) -> Result<(Toolpath, Vec<Warning>), GenError> {
    let job = collect_job(world, op, op_name).inspect_err(|e| {
        tracing::warn!(op = op_name, kind = %op.params.kind(), "generation refused before it ran: {e}");
    })?;
    run_job(job)
}

mod run_job;
pub use run_job::run_job;
// #6509 review: the depth law of each kind, and the edge-follow Trace's
// door, live in their own files (the 400-line law).
mod depth_law;
pub(super) use depth_law::{depth_law_of, DepthLaw};
#[cfg(test)]
pub(super) use depth_law::authored_law;
mod edge_trace_op;

/// #3035: the areas the Offset rings cut in place of the planned order -
/// a warning, not only a note; advisory (the rings are verified). #3542:
/// the cause comes from the notes, not from the op kind - a Pocket, an
/// Offset or a 3D pocket reaches the pass-start guard too, and an
/// Adaptive op on its ring fallback can write both notes; any Adaptive
/// note keeps the Adaptive text.
#[must_use]
pub fn strategy_fallback(path: &Toolpath) -> Option<Warning> {
    let areas = crate::machining2d::rings_fallbacks(&path.notes);
    if areas == 0 {
        return None;
    }
    let at = path.moves.iter().position(|m| m.kind != crate::cl::MoveKind::Rapid).unwrap_or(0);
    let cause = if crate::machining2d::pass_start_fallbacks(&path.notes) == areas {
        crate::verify::FallbackCause::PassStart
    } else {
        crate::verify::FallbackCause::Adaptive
    };
    Some(Warning::StrategyFallback { at, areas, cause })
}

/// #3748: the start-side pass whose user selected a Helix, Ramp or Plunge
/// lead-in where the Arc entry from the air applies - one advisory
/// warning that names the selected type, the recommended Arc and the
/// reason. The ladder writes the advice note on each Inside or Outside
/// ring pass (`machining2d::entry_advice`, #3884: not gated on the air
/// room); the entry runs as selected.
#[must_use]
pub fn entry_not_recommended(path: &Toolpath) -> Option<Warning> {
    use crate::machining2d::{PassStart, advised, entry_advice};
    use crate::machining3d::Entry3D;
    let starts = [PassStart::Inside, PassStart::Outside];
    let kinds = [Entry3D::Helix, Entry3D::Ramp, Entry3D::Plunge];
    let (entry, inside) = starts.iter().flat_map(|&s| kinds.iter().map(move |&k| (s, k))).find_map(|(s, k)| {
        let note = entry_advice(s, k)?;
        path.notes.iter().any(|n| n.contains(note)).then(|| advised(s, k)).flatten()
    })?;
    let at = path.moves.iter().position(|m| m.kind != crate::cl::MoveKind::Rapid).unwrap_or(0);
    Some(Warning::EntryNotRecommended { at, entry, inside })
}

/// #3849: a trochoidal clean-up pass whose radial engagement remained
/// above `limit_deg` after peel step-down - one advisory warning on the
/// operation and status line so an overloaded clean-up cut never passes
/// silently. `at` is the clean-up feed through the measured peak, not
/// the path's first cut.
#[must_use]
pub fn cleanup_engagement_warning(path: &Toolpath) -> Option<Warning> {
    let (at, measured_deg, limit_deg) = crate::machining2d::cleanup_engagement_move(path)?;
    Some(Warning::EngagementExceeded { at, measured_deg, limit_deg })
}

/// [`run_job`]'s body: every arm, unchanged.
fn run_job_arms(job: GenJob) -> Result<(Toolpath, Vec<Warning>), GenError> {
    let GenJob {
        tool,
        body,
        neck,
        lathe_body,
        tool_name,
        mut params,
        src,
        mut material,
        frame,
        hs,
        radial,
        mut stock_facets,
        mut stock_aabb,
        stock_cover_allowance,
        mut stock_cover_carried,
        analytic_stock,
        stock_fidelity_known,
        mut section_z,
        mut picked_region,
        mut contour_sel,
        chamfer_edge_z,
        mut sketch_contour,
        mut sketch_plasma,
        mut sketch_mark,
        mut drive_chains,
        mut slot_bound,
        mut rotary_picks,
        mut finish_picks,
        mut prior,
        prior_staged: _,
        verify_prior,
        mut drills_ahead,
        turned_ahead, tap_pair,
        is_mill,
        machine_kind,
        machine_rotaries,
        spindle,
        fixtures,
        fixture_names,
        unread_steel,
        z_ceiling,
        z_stroke,
        workholding,
        fixture_meshes,
        rotary_axis,
        part_solid,
        around_part,
        mut keep_parts,
        keep_bodies,
        mut neighbour_parts,
        mut area,
        avoid,
        wcs_origin,
        unit,
        wcs_yaw,
        spindle_note: _,
        part_off_side,
        post_order,
        carried_overhang: _,
        op_name: _,
        wire,
        wire_ruled,
        wire_sketch,
        sinker_gap,
        has_marking_head,
        sinker_pass,
        sinker_wear,
    } = job;
    let avoid_ok = avoid.transpose()?;
    // The sinker burn (#541) is its own law: one electrode plunged to a
    // depth read from its datum; no milling law has an electrode to
    // judge, the burn's door refuses a depth past the floor by name and
    // the stock sim's box atom verifies the plunge.
    if let OpParams::SinkerBurn(op) = &params {
        let gap = sinker_gap
            .ok_or_else(|| GenError::Invalid("sinker burn: its condition was never read".into()))?
            .map_err(GenError::Invalid)?;
        return super::sinker_op::generate_sinker(op, &tool, &hs, gap, sinker_pass, sinker_wear, &material.facets);
    }
    // The side burn (#545): the burn's plunge plus one lateral move, its
    // allowance refused by name in its own door.
    if let OpParams::SinkerSideBurn(op) = &params {
        let gap = sinker_gap
            .ok_or_else(|| GenError::Invalid("sinker side burn: its condition was never read".into()))?
            .map_err(GenError::Invalid)?;
        return super::sinker_side_op::generate_sinker_side(op, &tool, &hs, gap, &material.facets);
    }
    let geom = tool.geom();
    // #368: what the fixture laws sweep above the shank.
    // #852: and a necked tool's drawn shank beside it.
    let holder = crate::tool_body::stack(&geom, body.as_ref()).with_neck(neck);
    // #1444: the steel laws sweep the head's whole envelope (a
    // lollipop's ball runs on above its neck start); the holder above
    // stays where the real tool puts it.
    let steel_geom = crate::undercut::fixture_geom(&tool);
    // #835: the cutter every stack law reads - its tip (M13.7) and,
    // with a body, the same bands above the shank, never the cylinder
    // enclosing them (#842: drill reach and the cross drill too).
    let cutter = verify::Cutter::of(&tool).with_body(&geom, &holder);
    let mut avoid_spec = avoid_ok.map(|(items, cl)| super::avoid::spec_of(items, cl, &params, cutter));
    // The probe (#108) cuts nothing: its own protected-move law judges
    // the stylus against the model, and no cutting law or region applies.
    if matches!(params, OpParams::Probe { .. }) {
        // #842: its stylus reads the body's bands above the stem; only a
        // body that does not fit it is judged by the enclosing band, and
        // the path says so.
        let stack = body.as_ref().map(|_| &holder);
        let enclosed = stack.is_some_and(|s| super::probe_op::stylus_cutter(&tool, Some(s)).body.is_none());
        let note = super::body_judged::probe_note(&tool, body.as_ref().filter(|_| enclosed));
        return super::probe_op::generate_probe(&params, &tool, stack, hs.clearance, (&material.facets, material.excess)).map(|(mut p, w)| {
            p.notes.extend(note);
            (p, w)
        });
    }
    // The plasma cut (#670) is its own law: picked contours (or the
    // model's through-silhouette) cut with the torch's kerf; no milling
    // law has a torch to judge, the generator certifies its kerf law.
    if let OpParams::PlasmaProfile(op) = &params {
        let sketch_plan = sketch_plasma.take().transpose()?;
        let picks = contour_sel.take().transpose()?.map(|(loops, chains, _)| (loops, chains));
        return super::plasma_op::generate_plasma(
            op,
            &tool,
            &hs,
            super::plasma_op::PlasmaInput { sketch: sketch_plan, picks },
            || region_for_job(&mut picked_region, &mut section_z, &src, &params, &material, None),
            // #1053: the kerf law gives a coarse model's excess back.
            (&material.facets, material.excess, material.file_tolerance),
            // #4586: the plate of an edge start is the setup's stock outline.
            || stock_facets.as_deref().and_then(|f| slice::project(f, FOOTPRINT_SAMPLES).ok()).filter(|r| !r.is_empty()),
        );
    }
    // The waterjet cut (#1883) and the laser cut (#4081) are their own
    // laws: picked contours (or the model's through-silhouette) cut with
    // the nozzle's or the head's kerf; each generator certifies its kerf
    // and cover laws. The geometry is prepared in `sheet_profile` (#5858).
    if let OpParams::WaterjetProfile(_) | OpParams::LaserProfile(_) = &params {
        let picks = contour_sel.take().transpose()?.map(|(loops, chains, _)| (loops, chains));
        let source = super::sheet_profile::SheetSource {
            picks,
            base: || region_for_job(&mut picked_region, &mut section_z, &src, &params, &material, None),
            facets: &material.facets,
            model_excess: material.excess,
            // #5107: the plate of an edge start is the setup's stock outline.
            plate: || super::sheet_profile::stock_plate(stock_facets.as_deref()),
        };
        return super::sheet_profile::generate(&params, &tool, &hs, source);
    }
    // The center punch (#4587) cuts nothing: a mark at the centre of
    // each picked circle (or each circle of the model's
    // through-silhouette) in the op's diameter band.
    if let OpParams::CenterPunch(op) = &params {
        let picks = contour_sel.take().transpose()?.map(|(loops, _, _)| loops);
        return super::punch_op::generate_center_punch(
            op,
            &tool,
            &hs,
            picks,
            || region_for_job(&mut picked_region, &mut section_z, &src, &params, &material, None),
            has_marking_head,
        );
    }
    // The wire cut (#532) is its own law too: one closed profile at
    // the kerf offset of the machine's condition, on the stated side;
    // the generator certifies its kerf and corner laws (#534 verifies).
    if let OpParams::WireContour(op) = &params {
        let cond = wire.ok_or_else(|| unreached("wire condition"))?;
        let k = cond.0.wire_diameter * 0.5 + cond.0.gap;
        // #3937: a selected chain with an arc, a circle or a joint gap is
        // cut on its own lines and arcs.
        if let Some(sketch) = &wire_sketch
            && let Some(mut path) = sketch.generate_arcs(op, &cond.0, &hs)?
        {
            sketch.check_path(&path, k).map_err(GenError::Invalid)?;
            sketch.annotate(&mut path);
            // #4134: the control's wire offset over the judged path.
            super::wire_comp::apply(op, &cond.0, &mut path)?;
            return Ok((path, Vec::new()));
        }
        let picks = if let Some(sketch) = &wire_sketch {
            Some((vec![sketch.nominal_ring(op).map_err(GenError::Invalid)?], Vec::new()))
        } else {
            contour_sel.take().transpose()?.map(|(loops, chains, _)| (loops, chains))
        };
        // #1109: an open run is entered from the stock's edge - the
        // setup's stock outline, read only when a run is picked.
        let stock = || stock_facets.as_deref().and_then(|f| slice::project(f, FOOTPRINT_SAMPLES).ok()).filter(|r| !r.is_empty());
        // #3215: a model's profile has its arcs read back from the facets,
        // bounded by the model's chord; a drawn chain keeps its polygon.
        let arcs = wire_sketch.is_none().then_some(crate::geometry::import::step::CHORD_CAP + material.excess);
        let comp_cond = cond.0.clone();
        let (path, warnings) = super::wire_op::generate_wire(
            op,
            arcs,
            Ok(cond),
            &hs,
            picks,
            wire_ruled,
            || region_for_job(&mut picked_region, &mut section_z, &src, &params, &material, None),
            stock,
        )?;
        let mut path = path;
        if let Some(sketch) = &wire_sketch {
            sketch.check_path(&path, k).map_err(GenError::Invalid)?;
            sketch.annotate(&mut path);
        }
        super::wire_comp::apply(op, &comp_cond, &mut path)?;
        return Ok((path, warnings));
    }
    // #5680: the thickest skin the program ahead may have left on a wall.
    let prior_leave = verify_prior.as_ref().map_or(0.0, crate::rest::PriorPlan::leave);
    // The skin law of a 3D Pocket that keeps less (its arm sets it).
    let mut skin_law: Option<verify::LeaveLaw> = None;
    // The program ahead, cut only when a law asks (#89, #96 review).
    let mut verify_prior = super::drill_prior::PriorCell::new(verify_prior);
    // #339: the mesh law reads the tool as an upright rotating stack -
    // a mill's cutter. A lathe's insert, blade or gauge keeps the box
    // verdict (its body is not that stack). A mill-turn keeps the box
    // verdict too (#3083): the mesh only acquits a box hit, so the box
    // verdict is the stricter one.
    use crate::tools::ToolKind as K;
    let lathe_tool = matches!(tool.kind, K::Turning | K::Groove | K::Thread | K::Form);
    let mesh_steel: &[crate::fixture::MeshedFixture] = if is_mill && !lathe_tool { &fixture_meshes } else { &[] };
    // Tool: the diameter drives the path, the body drives the reach law.
    let d = tool.diameter;
    // #760: carry pure Z-rotated WCS into the generator frame before reading
    // stock projections and 2D/3D geometry; restored to Setup S after `match`.
    let yaw_ctx = match wcs_yaw {
        Some(yw) => {
            verify_prior.set_yaw(yw.origin, -yw.yaw_rad);
            let saved = yw.enter(
                &mut material,
                &mut stock_facets,
                &mut stock_aabb,
                &mut picked_region,
                &mut contour_sel,
                &mut sketch_contour,
                &mut sketch_mark,
                &mut drive_chains,
                &mut slot_bound,
                &mut prior,
                &mut drills_ahead,
                &mut keep_parts,
                &mut neighbour_parts,
                &mut area,
                &mut avoid_spec,
                &mut params,
            )?;
            Some((yw, saved))
        }
        None => None,
    };
    let was_yaw = yaw_ctx.is_some();
    // #5438: the carried dive cover rides into `W_gen` with the stock.
    if let (Some((yw, _)), Some(cover)) = (&yaw_ctx, &mut stock_cover_carried) {
        *cover = yw.enter_facets(cover);
    }

    // Source stock, when it is not the source itself: the swarf column
    // around a smaller model. The world reads that chose it rode into
    // the job (M5.3 B); the projection below is pure, so it stays here.
    // Island-vs-swarf in the reach law keys on `region.contains`, so
    // this only widens what counts as material - and it is THIS
    // operation's setup's stock (M3.2 A), never a neighbor setup's
    // block, which is what the collect read of the setup's stock
    // entity guarantees.
    // #1066: a hole-list kind on the stock itself reads the unpunched stock.
    let stock_region_gen = super::material_source::judged_stock(stock_facets.as_deref(), &src, &params, &material)
        .and_then(|f| slice::project(f, FOOTPRINT_SAMPLES).ok())
        .filter(|r| !r.is_empty());
    let stock_top_z =
        material.top.max(stock_aabb.map(|(_, b)| b.z).unwrap_or(f64::NEG_INFINITY));

    // Which verify laws the path answers to is registry data (M5.0.2):
    // the row's comment explains each choice. One seam-side override:
    // a drill op carrying radial holes runs the live-tooling kernel,
    // whose chain is horizontal in world XY - `Mode::Radial` stands
    // the vertical-axis laws down for exactly that geometry (the
    // sim-side comment is the doctrine; the registry row stays the
    // Z-hole truth).
    // The lathe's axial hole (M13.5 A) is the second seam-side
    // override: a Z drill on a turned bar is a meridian cut no
    // height field can judge, so `Mode::Revolve` stands the column
    // laws down and `drilling::axial_warnings` judges it below.
    // Issue #80: a lathe drill with cross holes is radial work - its
    // laws live in `cross_spindle` (spindle, raw-stock standoffs,
    // reach) - so the axial verdict judges the Z holes only. A list
    // mixing both kinds is refused by name in the drill arm.
    let lathe_axial = matches!(&params, OpParams::Drill { cross, .. } if cross.is_empty())
        && machine_kind == crate::machine::Kind::Lathe;
    let mode = match &params {
        OpParams::Drill { cross, .. } if !cross.is_empty() => {
            crate::verify::Mode::Radial
        }
        OpParams::Drill { .. } if lathe_axial => crate::verify::Mode::Revolve,
        _ => params.kind().info().mode,
    };

    // The height seam crossed in the collect: the params' From+offset
    // expressions became the generators' plain f64s there, every
    // unresolved reference refused by name before a single move was
    // computed - never a guessed z. The 3+2 wrap's frame (M5.1 B)
    // rode along too; the shift below is pure arithmetic -
    // `h - origin.z`, the identity-exact law: an upright frame at the
    // world origin shifts nothing, so every prismatic file and golden
    // rides on untouched. The generators themselves never see a frame
    // - rotation invariance is the whole argument that this is sound
    // - and the laws that verify the path below run on the local one
    // for exactly the same reason. #2389: under a non-upright tilt the
    // reference heights arrive already measured along the tool axis
    // (`fold_height`, as `z_local + oz`), so this one shift lands them
    // on the local values; a Fixed height keeps the plain `h - oz` law.
    let oz = frame.map_or(0.0, |f| f.origin.z);
    let hl = ResolvedHeights {
        clearance: hs.clearance - oz,
        top: hs.top.map(|v| v - oz),
        bottom: hs.bottom.map(|v| v - oz),
        face_top: hs.face_top.map(|v| v - oz),
        retract: hs.retract.map(|v| v - oz),
    };
    let material_local = frame.as_ref().map(|f| Material {
        // A 1:1 map of the facets: the body ranges ride unchanged.
        facets: f.local_facets(&material.facets),
        top: material.top - oz,
        bodies: material.bodies.clone(),
        excess: material.excess,
        file_tolerance: material.file_tolerance,
    });
    let (region, path, relief_zones, turn_note, thread_round, mut broke, lk) = match (|| -> Result<_, GenError> {
    let stock_region = &stock_region_gen;
    let m_gen = material_local.as_ref().unwrap_or(&material);
    // #6125: a thread under a counterbore starts at its step floor - the
    // kernel, the crest rims and the solid law's grant all read it there.
    super::thread_op::resolve_steps(&m_gen.facets, &tool, &mut params, &hl)?;

    // The area controls (M11.5): the region every arm takes is the
    // controlled one, resolved here once into the slot `region_for_job`
    // reads first. Contour and Chamfer selection arms resolve their own
    // raw loops and runs (an open run has no region). Face keeps the band
    // constraints and turn.
    let contour_sel_arm = matches!(
        (&params, &src),
        (
            OpParams::Contour { .. } | OpParams::Chamfer2D { .. },
            SrcRef::Selection(_)
        )
    ) || sketch_contour.is_some();
    if matches!((&params, &src), (OpParams::Chamfer2D { .. }, SrcRef::Selection(_)))
        && area.is_some()
        && matches!(
            contour_sel.as_ref(),
            Some(Ok((loops, runs, _))) if loops.is_empty() && !runs.is_empty()
        )
    {
        return Err(GenError::Invalid(
            "the Boundary settings shape an area, and these picks are open chamfer runs - reset them, or pick closed rings"
                .into(),
        ));
    }
    let mut area = area.transpose()?;
    // A Contour under an open boundary rides the chain itself (its arm
    // below, `contour_open`): no area law runs for it.
    let contour_open = matches!(params, OpParams::Contour { .. }) && area.as_ref().is_some_and(|c| c.open.is_some());
    // A whole-model Contour retains its area context so deeper Z bands slice
    // through the same boundary controls (#2436).
    let whole_contour_area = if matches!((&params, &src), (OpParams::Contour { .. }, SrcRef::Entity(_)))
        && !contour_open
        && part_solid
    {
        area.clone()
    } else {
        None
    };
    let mut face_band: Option<(Vec<(&'static str, Region)>, f64)> = None;
    // #3316: an Outside band's holes are the part (the pass start names them).
    let around_band = area.as_ref().and_then(|c| c.outside_clearing_stock()) == Some(true);
    if !contour_sel_arm && !contour_open && let Some(ctx) = area.take() {
        let base = region_for_job(&mut picked_region, &mut section_z, &src, &params, m_gen, frame.as_ref())?;
        let applied = apply_area_full(base, Some(&ctx))?;
        face_band = Some((applied.forbidden, applied.turn));
        picked_region = Some(Ok(applied.region));
    }


    // Region + path per kind. The level transitions and links (M11.2)
    // are read once: every ladder kind hands them to its generator.
    let mut lk = params.generation_links();
    // M11.3: the tool says whether an entry may plunge into solid - laid
    // over the generation's copy only, never stored in the op.
    lk.approach.center_cutting = tool.center_cutting;
    // #2004: the stock top in the generator's frame - where stock stands
    // over Top Z the level law keeps a level at Top Z (the old ladder).
    lk.approach.stock_top = stock_top_in_frame(&material.facets, material.top, stock_aabb, frame.as_ref());
    // #1559: the stock a 2D ladder's Top leaves standing over its region
    // (the declared stock less the program ahead's cuts): laid over the
    // generation's copy, so the first descent starts over it and feeds
    // down - never a rapid into it. Upright frames only (a tilted plane's
    // top is not a world-Z height).
    macro_rules! carried_top {
        ($region:expr) => {
            if frame.is_none() && stock_aabb.is_some() {
                super::top_stock::carried(
                    hl.top,
                    $region,
                    stock_facets.as_deref().unwrap_or(&material.facets),
                    analytic_stock.then_some(&mut verify_prior),
                )
            } else {
                None
            }
        };
    }
    // #5641: only a readable prior over the whole cutting region can
    // lower the stock top that chooses a 2D ladder's first level.
    macro_rules! remaining_top {
        ($region:expr) => {
            if frame.is_none() && analytic_stock && stock_aabb.is_some() {
                stock_facets.as_deref().and_then(|stock| {
                    super::top_stock::remaining($region, stock, &mut verify_prior)
                })
            } else {
                None
            }
        };
    }
    // ...but only where the plain entry (`$path`, generated with nothing
    // carried) really dives into it: a rapid down under the material the
    // program ahead left under the tool's disc. A finish whose entry
    // falls through what an earlier op cleared keeps its path byte for
    // byte; a carried op is generated a second time, here only.
    macro_rules! carry_need {
        ($reach:expr, $path:expr) => {
            match carried_top!($reach) {
                Some(m) => {
                    let stock = stock_facets.as_deref().unwrap_or(&material.facets);
                    super::top_stock::dives_into($path, m, stock, verify_prior.get(), d * 0.5).then_some(m)
                }
                None => None,
            }
        };
    }
    // The bar the turning kinds approach from (#130), read once.
    let (turn_stock, turn_note) = super::turning_stock::read(&params, &material.facets, stock_facets.as_deref());
    // #894 x #1205: the thread's walls read round (set in its arm).
    let mut thread_round = true;
    // #1557: the through holes' break-through, said and judged below.
    let mut broke: Option<super::break_through::Broke> = None;
    let mut relief_zones: Vec<verify::CornerReliefZone> = Vec::new();
    let (region, path) = match &params {
        OpParams::Probe { .. } | OpParams::PlasmaProfile(_) | OpParams::WaterjetProfile(_) | OpParams::LaserProfile(_) | OpParams::CenterPunch(_) | OpParams::WireContour(_) | OpParams::SinkerBurn(_) | OpParams::SinkerSideBurn(_) => {
            return Err(GenError::Invalid("a probe, plasma cut, waterjet cut, wire cut or sinker burn is generated by its own law".into()));
        }
        OpParams::Face {
            stepover,
            stepdown,
            feed,
            plunge_feed,
            climb,
            blend_turns, blend_radius,
            holes,
            picks,
            ..
        } => {
            let region = region_for_job(
                    &mut picked_region,
                    &mut section_z,
                    &src,
                    &params,
                m_gen,
                frame.as_ref(),
            )?;
            let (turn, band) = match face_band.take() {
                Some((forbidden, turn)) => (turn, Some(forbidden)),
                None => (0.0, None),
            };
            let laid = boundary_turn::turn_region(&region, turn)?;
            if let Some(forbidden) = &band {
                boundary_turn::face_band_sane(&laid, forbidden, turn, d, *stepover)?;
            }
            let fparams = FaceParams {
                tool_diameter: d,
                stepover: *stepover,
                clearance_z: hl.clearance,
                cut_z: req_z(hl.bottom, "Cut Z")?,
                top_z: hl.face_top,
                stepdown: *stepdown,
                feed: *feed,
                plunge_feed: *plunge_feed,
                climb: *climb,
                blend_turns: *blend_turns, blend_radius: *blend_radius,
                holes: *holes,
                // #2004 review: stock over the face's Top keeps the
                // level at Top (a first bite of at most one stepdown).
                stock_top: lk.approach.stock_top,
            };
            // M13.11: under the cut-across law the facer needs to know
            // which holes of its region hold material standing above
            // the face (an island, lifted over) and which are air (cut
            // across) - the outline of the material above the cut
            // plane, in the facer's own turned frame.
            let solid = match holes {
                machining2d::FaceHoles::CutAir => {
                    super::material_source::standing_above(m_gen, fparams.cut_z)
                        .map(|s| boundary_turn::turn_region(&s, turn))
                        .transpose()?
                }
                // #2437: under the lift law a hole counts only where
                // material stands at the cut plane in or beside it; a
                // hole wholly below the plane is no hole of the face.
                machining2d::FaceHoles::Lift => {
                    super::material_source::standing_at(m_gen, fparams.cut_z)
                        .map(|s| boundary_turn::turn_region(&s, turn))
                        .transpose()?
                }
                machining2d::FaceHoles::Through => None,
            };
            // #3343: the keep-out of the protected items at each level, for
            // every tip height from the level up to the clearance plane, in
            // the facer's turned frame (`avoid_spec` is already in `W_gen`).
            let keep_at = |z: f64| -> Result<Region, GenError> {
                match &avoid_spec {
                    Some(spec) => {
                        let ko = spec.keepout_region(z, fparams.clearance_z.max(z), verify::AVOID_PAD).map_err(GenError::Invalid)?;
                        boundary_turn::turn_region(&ko, turn)
                    }
                    None => Ok(Region::empty()),
                }
            };
            let keep = avoid_spec
                .as_ref()
                .map(|spec| machining2d::FaceKeep { names: spec.names_list(), at: &keep_at });
            let path = boundary_turn::face_over_back(&laid, &fparams, 0.0, solid.as_ref(), turn, keep.as_ref(), picks)?;
            // M11.3 owed: the facer enters a radius off the footprint -
            // from air over the stock's edge; over the stock (an inner
            // patch) the entry runs on along its row out to air, or the
            // op is refused by name. A centre-cutting tool reads nothing.
            let path = if tool.center_cutting {
                path
            } else {
                super::plunge_solid::face_air_entry(
                    path,
                    (stock_facets.as_deref(), m_gen, frame.as_ref()),
                    band.as_deref().unwrap_or(&[]),
                    |lead| boundary_turn::face_over_back(&laid, &fparams, lead, solid.as_ref(), turn, keep.as_ref(), picks),
                    d * 0.5,
                )?
            };
            (region, path)
        }
        OpParams::Contour {
            stock_to_leave,
            stepdown,
            feed,
            plunge_feed,
            climb,
            side,
            lead,
            tolerance,
            tab_count,
            tab_width,
            tab_height,
            entry,
            helix_radius,
            blend_turns, blend_radius,
            picks,
            finish,
            finish_feed,
            ..
        } => {
            // Backstop for a committed file that carries Inside on a
            // whole-model source (commands refuse it at creation): the
            // mirror-gouge law must never reach a path.
            if sketch_contour.is_none()
                && *side == Side::Inside
                && !matches!(&src, SrcRef::Selection(_))
            {
                return Err(GenError::Invalid(
                    "Side 'Inside' needs picked rings: this source machines the whole model section, whose \
                     hole walls are already cut from inside - switch Side to Auto, or pick the wall's edges"
                        .into(),
                ));
            }
            // Control-side and wear compensation (M13.11, #38, #5433) ride
            // closed rings and sided open contours (sided open sketch chains,
            // offset open boundaries, and sided open edge runs); un-sided
            // centerlines and 3+2 tilts are refused by name.
            let control_comp = lk.approach.compensation.in_control();
            let comp_name = lk.approach.compensation.label();
            if control_comp && matches!(params, OpParams::Contour { tilt: Some(_), .. }) {
                return Err(GenError::Invalid(format!(
                    "{comp_name} compensation does not ride a 3+2 tilt - choose In computer"
                )));
            }
            // #4303: the finish sequence rides picked closed rings cut in
            // computer, without tabs (#4308: or picked open runs, or a
            // whole-model source, below); every other form is refused by name.
            if finish.is_some() {
                let why = if sketch_contour.is_some() {
                    Some("a DXF sketch source".to_string())
                } else if contour_open {
                    Some("an open boundary".into())
                } else if control_comp {
                    Some(format!("{comp_name} compensation - choose In computer"))
                } else if *tab_count > 0 {
                    Some("tabs - set the tab count to 0".into())
                } else if avoid_spec.as_ref().is_some_and(|s| !s.is_empty()) {
                    Some("'Do not touch' items".into())
                } else {
                    None
                };
                if let Some(why) = why {
                    return Err(GenError::Invalid(format!(
                        "the finish sequence cuts picked closed rings, picked open runs or a whole-model source, not {why}; turn the finish sequence off"
                    )));
                }
            }
            // #5438: in a setup entered with carried stock the cover also
            // holds the uncut incoming block (`contour_stock::carried_cover`).
            let cover_stock = stock_cover_carried.as_deref().or(stock_facets.as_deref());
            let stock_footprint = if tool.center_cutting
                || (cover_stock.is_none() && !matches!(&src, SrcRef::Stock))
            {
                None
            } else {
                camcraft_geometry::geometry::stock_cover::footprint(
                    cover_stock,
                    &m_gen.facets,
                    stock_cover_allowance,
                    |s| frame.as_ref().map_or_else(|| s.to_vec(), |f| f.local_facets(s)),
                )
            };
            let mut cp = ContourParams {
                tool_diameter: d,
                stock_to_leave: *stock_to_leave,
                clearance_z: hl.clearance,
                retract_z: req_z(hl.retract, "Retract Z")?,
                top_z: req_z(hl.top, "Top of Part Z")?,
                bottom_z: req_z(hl.bottom, "Bottom of Part Z")?,
                stepdown: *stepdown,
                feed: *feed,
                plunge_feed: *plunge_feed,
                climb: *climb,
                side: *side,
                lead: *lead,
                tolerance: *tolerance,
                tab_count: *tab_count,
                tab_width: *tab_width,
                tab_height: *tab_height,
                entry: *entry,
                helix_radius: *helix_radius,
                blend_turns: *blend_turns, blend_radius: *blend_radius,
                links: lk,
                picks: picks.clone(),
                stock_footprint,
            };
            // #5611: a tab is as thick in the stock as the Tab height says.
            // Under the stock's bottom the kernel's `bottom_z + tab_height`
            // took the break-through out of the tab (`tab_stock`). Upright
            // frames only: a tilted plane's bottom is not a world-Z height.
            let tab_bottom = cp.bottom_z;
            let tab_under = super::tab_stock::under(
                cp.tab_count,
                cp.tab_height,
                tab_bottom,
                if frame.is_none() { stock_aabb.map(|(lo, _)| lo.z) } else { None },
            );
            cp.tab_height += tab_under;
            cp.links.approach.tool_flute = tool.flute_len;
            // #5611 review: only a closed loop carries tabs; an open run cuts
            // none (`contour_along_chain`). Each way into this arm says whether
            // its closed loops cut a tab, read from the path it generated
            // (#5653 review: not from the loops picked), and the note below is
            // the path's, not the parameters'.
            let tabs_cut;
            let (region, mut path) = if let Some(plan_res) = sketch_contour.take() {
                let plan = plan_res?;
                let mut carry = |reach: &Region, candidate: &Toolpath| -> Option<f64> {
                    carry_need!(reach, candidate)
                };
                let (reg, path, mat_top, cut_tabs) = super::contour_sketch::generate_plan(
                    plan,
                    &cp,
                    *side,
                    *climb,
                    area.take(),
                    d,
                    comp_name,
                    avoid_spec.as_ref(),
                    &mut carry,
                )?;
                tabs_cut = cut_tabs;
                lk.approach.material_top = mat_top;
                (reg, path)
            } else if contour_open {
                tabs_cut = false;
                // The open boundary replaces the selection's own path:
                // the selection's area only says which side is Inside,
                // and is what the verify keeps the tool out of.
                let base = match &src {
                    SrcRef::Selection(_) => {
                        let (loops, _, _) = contour_sel
                            .take()
                            .ok_or_else(|| unreached("contour selection geometry"))??;
                        if loops.is_empty() { Region::empty() } else { Region::new(loops)? }
                    }
                    _ => region_for_job(&mut picked_region, &mut section_z, &src, &params, m_gen, frame.as_ref())?,
                };
                let ctx = area.take().ok_or_else(|| unreached("contour open boundary"))?;
                let path = super::contour_open::open_pass(&base, &ctx, &cp, avoid_spec.as_ref())?;
                (base, path)
            } else { match &src {
                SrcRef::Selection(_) => {
                    // The boundary path cuts the loops the picks bound;
                    // each open run in the picks adds a centerline pass
                    // along its own points. Either half alone is enough;
                    // together they machine the whole pick list. The
                    // walk resolved them on the caller's thread (M5.3 B);
                    // this arm only takes the answer.
                    let (loops, runs, auto) = contour_sel
                        .take()
                        .ok_or_else(|| unreached("contour selection geometry"))??;
                    if loops.is_empty() && runs.is_empty() {
                        return Err(GenError::Empty(
                            "nothing in the selection bounds an area or a run".into(),
                        ));
                    }
                    let mut cp = cp;
                    cp.side = match (side, auto) {
                        (Side::Auto, machining2d::AutoSide::Inside) => Side::Inside,
                        (Side::Auto, machining2d::AutoSide::Outside) => Side::Outside,
                        // #1933: the level reading could not tell - named, never guessed.
                        (Side::Auto, machining2d::AutoSide::Undecided(why)) if !loops.is_empty() => {
                            return Err(GenError::Invalid(why));
                        }
                        (Side::Auto, _) => Side::Outside,
                        (s, _) => *s,
                    };
                    if loops.is_empty() && area.is_some() {
                        return Err(GenError::Invalid(
                            "the Boundary settings shape an area, and these picks are open runs the cutter rides - reset them, or pick closed rings".into(),
                        ));
                    }
                    let region = if loops.is_empty() {
                        Region::empty()
                    } else {
                        // The one area-controls seam (M11.4 A / M11.5),
                        // with the side this arm just resolved.
                        let mut ctx = area.take();
                        if let Some(c) = &mut ctx {
                            c.contour_side(cp.side == Side::Inside);
                        }
                        apply_area_controls(Region::new(loops)?, ctx.as_ref())?
                    };
                    // #7205: picked rings read the stock left over their reach (#5641);
                    // open runs reach elsewhere and keep the declared top.
                    let reach = super::top_stock::contour_reach(&region, cp.side == Side::Inside, d + stock_to_leave.max(0.0));
                    if runs.is_empty() && !region.is_empty() && let Some(m) = remaining_top!(&reach) {
                        cp.links.approach.stock_top = Some(m);
                        lk = cp.links;
                    }
                    let avoid_active = avoid_spec.as_ref().filter(|s| !s.is_empty());
                    let is_blocked = |err: &GenError| {
                        avoid_active.is_some()
                            && matches!(
                                err,
                                GenError::Invalid(m)
                                    if m.starts_with("cannot cut clear of protected 'Do not touch'")
                                        && m.ends_with("no safe cutting room remains")
                            )
                    };
                    let rings = |cp: &ContourParams| {
                        if region.is_empty() {
                            Ok(Toolpath::new(Vec::new()))
                        } else if let Some(f) = finish {
                            // #4303: one fresh contour for each radial band.
                            let part = part_solid.then_some((&m_gen.facets[..], &m_gen.bodies[..]));
                            machining2d::contour_finish_bands(&region, part, cp, f, *finish_feed)
                        } else if part_solid {
                            // Picked rings of a part: each walked only down
                            // to the floor of the wall it trims - the part
                            // read as the union of its touching bodies
                            // (M13.11) when the picks span several models.
                            // #1927: a picked ring that meets its wall at no
                            // level - the side stands in the part - is refused.
                            match avoid_active {
                                Some(spec) => machining2d::contour_on_picked_avoid(&region, &m_gen.facets, &m_gen.bodies, cp, spec),
                                None => machining2d::contour_on_picked(&region, &m_gen.facets, &m_gen.bodies, cp),
                            }
                        } else {
                            match avoid_active {
                                Some(spec) => machining2d::contour_avoid(&region, cp, spec),
                                None => machining2d::contour(&region, cp),
                            }
                        }
                    };
                    let mut blocked_err: Option<GenError> = None;
                    let mut path = match rings(&cp) {
                        Ok(mut p) => {
                            if let Some(m) = carry_need!(&super::top_stock::contour_reach(&region, cp.side == Side::Inside, d), &p) {
                                cp.links.approach.material_top = Some(m);
                                lk = cp.links;
                                p = rings(&cp)?;
                            }
                            p
                        }
                        Err(e) if !runs.is_empty() && is_blocked(&e) => {
                            blocked_err = Some(e);
                            let mut empty = Toolpath::new(Vec::new());
                            if let Some(spec) = avoid_active {
                                empty.notes.push(format!(
                                    "Do not touch ({}): skipped closed selection ring(s) blocked on every level",
                                    spec.names_list()
                                ));
                            }
                            empty
                        }
                        Err(e) => return Err(e),
                    };
                    // The rings alone: the runs join the path below.
                    tabs_cut = super::tab_stock::cuts_tabs(&path, &cp);
                    // #1777: a run on a part is cut on its air side, read
                    // from the part's sections; Side applies to rings only.
                    let cut = |f: &[Triangle], b: &[std::ops::Range<usize>], z: f64| match super::material::section(f, b, z) {
                        Ok(r) => Ok(Some(r)),
                        Err(GenError::Empty(_)) => Ok(None),
                        Err(e) => Err(e),
                    };
                    let section_at = |z: f64| cut(&m_gen.facets, &m_gen.bodies, z);
                    // #1928: a run on the stock stands one radius off its
                    // line on the side Side names (a picked selection has
                    // no tilt frame: world facets are the job's frame).
                    let stock_at = |z: f64| stock_facets.as_deref().map_or(Ok(None), |f| cut(f, &[], z));
                    let part_at = |z: f64| if keep_parts.is_empty() { Ok(None) } else { cut(&keep_parts, &[], z) };
                    let banded = finish.is_some() && !runs.is_empty();
                    if let Some(f) = finish.as_ref().filter(|_| banded) {
                        // #4308: every ring and run at one radial band,
                        // then the next band. The finish gate leaves no
                        // tabs, no 'Do not touch' and no control comp here.
                        let run_band = |bp: &ContourParams| {
                            let mut band = Toolpath::new(Vec::new());
                            for run in &runs {
                                let next = if part_solid {
                                    machining2d::contour_open_run(run, bp, &section_at)
                                } else {
                                    machining2d::contour_open_run_sided(run, bp, *side, &stock_at, &part_at)
                                };
                                let next = next.map_err(|e| e.after_moves(&band.moves))?;
                                let said = next.notes.clone();
                                band = stitch(band, next);
                                for n in said {
                                    if !band.notes.contains(&n) {
                                        band.notes.push(n);
                                    }
                                }
                            }
                            Ok(band)
                        };
                        path = if region.is_empty() {
                            machining2d::contour_finish_each(&cp, f, *finish_feed, run_band)?
                        } else {
                            // The rings are planned band by band as above,
                            // so their cross-band lead fence stays (#4303).
                            let part = part_solid.then_some((&m_gen.facets[..], &m_gen.bodies[..]));
                            machining2d::contour_finish_rings_runs(&region, part, &cp, f, *finish_feed, run_band)?
                        };
                    }
                    let multi_items = !region.is_empty() || runs.len() > 1;
                    for run in runs.iter().filter(|_| !banded) {
                        // #1015: a run refused shows the rings and runs before it.
                        let res = if part_solid {
                            match avoid_active {
                                Some(spec) => machining2d::contour_open_run_avoid(run, &cp, &section_at, spec),
                                None => machining2d::contour_open_run(run, &cp, &section_at),
                            }
                        } else {
                            match avoid_active {
                                Some(spec) => machining2d::contour_open_run_sided_avoid(run, &cp, *side, &stock_at, &part_at, spec),
                                None => machining2d::contour_open_run_sided(run, &cp, *side, &stock_at, &part_at),
                            }
                        };
                        let next = match res {
                            Ok(n) => n,
                            Err(e) if multi_items && is_blocked(&e) => {
                                blocked_err.get_or_insert(e);
                                if let Some(spec) = avoid_active {
                                    path.notes.push(format!(
                                        "Do not touch ({}): skipped blocked open run",
                                        spec.names_list()
                                    ));
                                }
                                continue;
                            }
                            Err(e) => return Err(e.after_moves(&path.moves)),
                        };
                        let said = next.notes.clone();
                        path = stitch(path, next);
                        for n in said {
                            if !path.notes.contains(&n) {
                                path.notes.push(n);
                            }
                        }
                    }
                    if !path.moves.iter().any(|m| m.kind == crate::cl::MoveKind::Feed)
                        && let Some(e) = blocked_err
                    {
                        return Err(e);
                    }
                    if let Some(spec) = avoid_active {
                        let rnotes = super::avoid::route_links(&mut path, spec, None);
                        path.notes.extend(rnotes);
                    }
                    (region, path)
                }
                _ => {
                    let region = region_for_job(
                            &mut picked_region,
                            &mut section_z,
                            &src,
                            &params,
                        m_gen,
                        frame.as_ref(),
                    )?;
                    let mut cp = cp;
                    // #4308: a finish sequence cuts every ring and depth
                    // band of the source at one radial band, then the next;
                    // the floor stays at the operation's stock to leave.
                    // The gate above leaves no tabs, no 'Do not touch' and
                    // no control comp beside it.
                    let run = |cp: &ContourParams| -> Result<(Toolpath, Region), GenError> {
                        let avoid = avoid_spec.as_ref().filter(|s| !s.is_empty());
                        if part_solid {
                            let mut area_at = |r: Region| apply_area_full(r, whole_contour_area.as_ref()).map(|a| a.region);
                            let (facets, bodies) = (&m_gen.facets[..], &m_gen.bodies[..]);
                            let (path, bands) = match (avoid, finish) {
                                (Some(spec), _) => machining2d::contour_whole_bodies_with_avoid(&region, facets, bodies, cp, spec, &mut area_at)?,
                                (None, Some(f)) => machining2d::contour_finish_whole(&region, facets, bodies, cp, f, *finish_feed, &mut area_at)?,
                                (None, None) => machining2d::contour_whole_bodies_with(&region, facets, bodies, cp, &mut area_at)?,
                            };
                            let inside = cp.side == Side::Inside;
                            let mut reach = Region::empty();
                            for r in &bands {
                                let band = super::top_stock::contour_reach(r, inside, d);
                                reach = if reach.is_empty() { band } else { reach.union(&band)? };
                            }
                            if reach.is_empty() {
                                reach = super::top_stock::contour_reach(&region, inside, d);
                            }
                            Ok((path, reach))
                        } else {
                            let path = match (avoid, finish) {
                                (Some(spec), _) => machining2d::contour_avoid(&region, cp, spec)?,
                                (None, Some(f)) => machining2d::contour_finish_bands(&region, None, cp, f, *finish_feed)?,
                                (None, None) => machining2d::contour(&region, cp)?,
                            };
                            let reach = super::top_stock::contour_reach(&region, cp.side == Side::Inside, d);
                            Ok((path, reach))
                        }
                    };
                    // Read the complete stock cover before planning, so a
                    // fully faced block does not first plan from its raw top.
                    // No mesh projection or part-only fallback proves this.
                    if let Some(stock) = stock_facets.as_deref()
                        && let Some(cover) = camcraft_geometry::geometry::stock_cover::footprint(
                            Some(stock), stock, stock_cover_allowance, |s| s.to_vec(),
                        )
                        && let Some(m) = remaining_top!(&cover)
                    {
                        cp.links.approach.stock_top = Some(m);
                        lk = cp.links;
                    }
                    let (mut path, reach) = run(&cp)?;
                    // A local predecessor may clear these bands while stock
                    // elsewhere stays taller. Credit their entire reach only.
                    if let Some(m) = remaining_top!(&reach)
                        && cp.links.approach.stock_top != Some(m)
                    {
                        cp.links.approach.stock_top = Some(m);
                        lk = cp.links;
                        (path, _) = run(&cp)?;
                    }
                    if let Some(m) = carry_need!(&reach, &path) {
                        cp.links.approach.material_top = Some(m);
                        lk = cp.links;
                        (path, _) = run(&cp)?;
                    }
                    tabs_cut = super::tab_stock::cuts_tabs(&path, &cp);
                    (region, path)
                }
            } };
            path.notes.extend(if tabs_cut {
                super::tab_stock::note(tab_under, *tab_height, tab_bottom, unit)
            } else {
                super::tab_stock::none_cut(*tab_count, *tab_height)
            });
            (region, path)
        }
        OpParams::Pocket {
            stepover,
            stock_to_leave,
            stepdown,
            feed,
            plunge_feed,
            climb,
            strategy,
            entry,
            helix_radius,
            optimal_load,
            blend_turns,
            blend_radius,
            rest,
            corner_relief,
            pass_start,
            ..
        } => {
            if *strategy == PocketStrategy::Adaptive {
                return Err(GenError::Invalid(super::POCKET_ADAPTIVE_RETIRED.into()));
            }
            let region = region_for_job(
                    &mut picked_region,
                    &mut section_z,
                    &src,
                    &params,
                m_gen,
                frame.as_ref(),
            )?;
            // #1449: the holes the program ahead proves open, when asked.
            let (holes, hole_notes) = if lk.approach.predrilled {
                super::predrilled_entry::proved_holes(&drills_ahead, d * 0.5, verify_prior.get(), frame.is_some())
            } else {
                (Vec::new(), Vec::new())
            };
            // #1449: "pre-drilled only" with no proved hole is refused
            // here, with the reason each hole was left out.
            if let Some(why) = super::predrilled_entry::only_refusal(&lk.approach, &holes, &hole_notes) {
                return Err(GenError::Invalid(why));
            }
            let mut pp = PocketParams {
                    links: lk,
                    tool_diameter: d,
                    stepover: *stepover,
                    stock_to_leave: *stock_to_leave,
                    clearance_z: hl.clearance,
                    retract_z: hl.retract,
                    top_z: req_z(hl.top, "Top of Part Z")?,
                    bottom_z: req_z(hl.bottom, "Bottom of Part Z")?,
                    stepdown: *stepdown,
                    feed: *feed,
                    plunge_feed: *plunge_feed,
                    climb: *climb,
                    strategy: *strategy,
                    entry: *entry,
                    helix_radius: *helix_radius,
                    optimal_load: *optimal_load,
                    blend_turns: *blend_turns,
                    blend_radius: *blend_radius,
            };
            pp.validate()?;
            // #1449: a typed entry point joins the proved holes on the
            // user's choice "the hole exists", or refuses by name.
            // #5781: the point is in Setup S; under WCS yaw it enters W_gen there.
            let yaw_now = yaw_ctx.as_ref().map(|(yw, _)| *yw);
            let (holes, hole_notes) =
                super::predrilled_typed::with_typed(holes, hole_notes, &pp.links.approach, d, &region, frame.is_some(), yaw_now)
                    .map_err(GenError::Invalid)?;
            super::predrilled_typed::clear_of_avoid(
                &pp.links.approach,
                avoid_spec.as_ref(),
                pp.bottom_z,
                pp.clearance_z.max(pp.top_z),
                yaw_now,
            )
            .map_err(GenError::Invalid)?;
            let (relieved_region, zones) = super::corner_relief::check_op_relief(
                &region,
                &super::corner_relief::JobReliefCtx {
                    tool_diameter: d,
                    stock_to_leave: *stock_to_leave,
                    top_z: pp.top_z,
                    bottom_z: pp.bottom_z,
                    relief: corner_relief,
                    stock_region: stock_region.as_ref(),
                    stock_facets: stock_facets.as_deref(),
                    src: &src,
                    params: &params,
                    material: &material,
                    m_gen,
                    frame: frame.as_ref(),
                    face_band: face_band.as_ref(),
                    avoid: avoid_spec.as_ref(),
                    part_solid,
                    around_part,
                    keep_parts: &keep_parts,
                    neighbour_parts: &neighbour_parts,
                },
            )?;
            // #1489: rest machining cuts only what the entered previous
            // tool left (its note says it trusts that tool); the door
            // refused pre-drilled entry beside it, and the generator
            // refuses the rest by name, never cuts the plain pocket.
            // #1559: when carried stock stands above the entry, the same
            // generator runs again with the entries lifted to that top
            // (rest or plain: only the entry plane moves, the cut does not).
            // #2033: in previous-operations mode the rest area is read
            // from the stock that the program ahead leaves, at every cut
            // depth; that mode never falls back to the entered tool.
            let from_ops = rest.is_some_and(|r| r.source == machining2d::RestSource::PreviousOperations);
            let ahead = if from_ops {
                Some(prior.take().ok_or_else(|| unreached("previous-operations rest stock"))??)
            } else {
                None
            };
            let ahead_cols = ahead.as_ref().and_then(|p| p.grid.as_ref()).map(crate::stock_sim::Columns::of_grid);
            let pocket = |pp: &PocketParams| match (rest, &avoid_spec) {
                (Some(r), Some(spec)) if from_ops => machining2d::rest_pocket_previous_avoid_with_relief(
                    &region,
                    pp,
                    r,
                    ahead_cols.as_ref(),
                    spec,
                    corner_relief,
                ),
                (Some(r), Some(spec)) => machining2d::rest_pocket_avoid_with_relief(&region, pp, r, spec, corner_relief),
                (None, Some(spec)) => {
                    machining2d::pocket_avoid_entered_started_on(
                        &region,
                        pp,
                        &holes,
                        spec,
                        corner_relief,
                        &super::pass_start_stock::pocket(*pass_start, stock_region.as_ref(), frame.as_ref(), stock_facets.as_deref(), &src, &params, &material),
                    )
                }
                (Some(r), None) if from_ops => {
                    machining2d::rest_pocket_previous_with_relief(&region, pp, r, ahead_cols.as_ref(), corner_relief)
                }
                (Some(r), None) => machining2d::rest_pocket_with_relief(&region, pp, r, corner_relief),
                (None, None) => machining2d::pocket_started_on(&region, pp, &holes, corner_relief, &super::pass_start_stock::pocket(*pass_start, stock_region.as_ref(), frame.as_ref(), stock_facets.as_deref(), &src, &params, &material)),
            };
            if let Some(m) = remaining_top!(&relieved_region) {
                pp.links.approach.stock_top = Some(m);
                lk = pp.links;
            }
            let mut path = pocket(&pp)?;
            if let Some(m) = carry_need!(&relieved_region, &path) {
                pp.links.approach.material_top = Some(m);
                lk = pp.links;
                path = pocket(&pp)?;
            }
            super::predrilled_typed::say(&mut path, hole_notes, &pp.links.approach, yaw_now);
            // #1449: a typed hole that ends above the deepest cut.
            super::predrilled_typed::deep_enough(&pp.links.approach, &path).map_err(GenError::Invalid)?;
            // #3354: rest machining walks its own rest areas, not the
            // pocket's rings; it says so by name, never drops the choice
            // silently (the Zigzag rows say it in the planner).
            if rest.is_some() && *pass_start != machining2d::PassStart::Auto {
                super::predrilled_entry::say(&mut path, vec![machining2d::PASS_START_REST_NOTE.to_owned()]);
            }
            relief_zones = zones;
            (relieved_region, path)
        }
        // The roughing twins (M2.4 A) are the pocket's own machinery
        // with the strategy pinned out of the params: Adaptive spaces
        // its rings by the engagement door, Offset runs the
        // concentric tiling at the stepover (its engagement field is
        // inert in the generator, so the legal constant stands in).
        OpParams::Adaptive2D {
            stepover,
            stock_to_leave,
            stepdown,
            feed,
            plunge_feed,
            climb,
            entry,
            helix_radius,
            optimal_load,
            method,
            troch,
            blend_turns,
            blend_radius,
            rest,
            corner_relief,
            pass_start,
            ..
        } => {
            // #1446: the rest group's refusals stand at generation too (a
            // document written past the door): nothing is dropped, and
            // the rest pass is never planned from an entered tool.
            if rest.is_some()
                && let Some(why) = super::rest_op::rest_refusal(&params)
            {
                return Err(GenError::Invalid(why));
            }
            if *method == machining2d::AdaptiveMethod::Trochoidal && !corner_relief.is_off() {
                return Err(GenError::Invalid(
                    "corner relief is not supported with the Trochoidal adaptive method".into(),
                ));
            }
            if let Some(why) = machining2d::trochoidal_pass_start_refusal(*method, *pass_start) {
                return Err(GenError::Invalid(why));
            }
            let region = region_for_job(
                    &mut picked_region,
                    &mut section_z,
                    &src,
                    &params,
                m_gen,
                frame.as_ref(),
            )?;
            let mut pp = PocketParams {
                links: lk,
                tool_diameter: d,
                stepover: *stepover,
                stock_to_leave: *stock_to_leave,
                clearance_z: hl.clearance,
                retract_z: hl.retract,
                top_z: req_z(hl.top, "Top of Part Z")?,
                bottom_z: req_z(hl.bottom, "Bottom of Part Z")?,
                stepdown: *stepdown,
                feed: *feed,
                plunge_feed: *plunge_feed,
                climb: *climb,
                strategy: PocketStrategy::Adaptive,
                entry: *entry,
                helix_radius: *helix_radius,
                optimal_load: *optimal_load,
                blend_turns: *blend_turns,
                blend_radius: *blend_radius,
            };
            pp.validate()?;
            let (relieved_region, zones) = super::corner_relief::check_op_relief(
                &region,
                &super::corner_relief::JobReliefCtx {
                    tool_diameter: d,
                    stock_to_leave: *stock_to_leave,
                    top_z: pp.top_z,
                    bottom_z: pp.bottom_z,
                    relief: corner_relief,
                    stock_region: stock_region.as_ref(),
                    stock_facets: stock_facets.as_deref(),
                    src: &src,
                    params: &params,
                    material: &material,
                    m_gen,
                    frame: frame.as_ref(),
                    face_band: face_band.as_ref(),
                    avoid: avoid_spec.as_ref(),
                    part_solid,
                    around_part,
                    keep_parts: &keep_parts,
                    neighbour_parts: &neighbour_parts,
                },
            )?;
            // #1446: with rest machining on, the stock that the program
            // ahead leaves is read at every cut depth, and the passes are
            // planned on it. No stock is refused by name by the planner.
            let ahead = match rest {
                Some(_) => Some(prior.take().ok_or_else(|| unreached("previous-operations rest stock"))??),
                None => None,
            };
            let ahead_cols = ahead.as_ref().and_then(|p| p.grid.as_ref()).map(crate::stock_sim::Columns::of_grid);
            // #3355: Outside cuts an open side from the air past the
            // stock outline, read in the area's own frame the way the
            // Offset's pass start reads it (#3316). A tilted op takes
            // the projected footprint, or none (its plan says so and
            // rides the rings). The rest pass (#1446) keeps its own
            // order and says so below, the way the Pocket does (#3354).
            let side = machining2d::StartSide {
                start: *pass_start,
                stock: rest
                    .is_none()
                    .then(|| super::pass_start_stock::footprint(stock_region.as_ref(), frame.as_ref(), stock_facets.as_deref(), &src, &params, &material))
                    .flatten(),
                around_part: around_band,
            };
            // #1509 / #1588: the method picks the planner; both cut the same
            // region, the one the op's source and boundary settings give.
            // #1446: a rest pass reads the stock that the earlier
            // operations leave; it keeps precedence, as it does on main.
            // #3346: without rest, "Do not touch" items make each planner
            // cut its area back by the full-tool keep-out; without them,
            // or on a rest pass, the plain planner runs and its path stays
            // the one it always was. The rest planner takes no keep-out,
            // so rest + "Do not touch" is a feature gap, never a silent
            // gouge: `verify_avoid` below still blocks a hit on the post.
            // #1449: the plain Spiral plan is seated on a drilled hole the
            // Pocket's proof holds open; every other plan says it is not read.
            let (holes, hole_notes) = if lk.approach.predrilled {
                let trochoidal = *method == machining2d::AdaptiveMethod::Trochoidal;
                let unread = super::predrilled_entry::adaptive_unread(rest.is_some(), trochoidal, avoid_spec.is_some());
                super::predrilled_entry::proved_for_adaptive(unread, &drills_ahead, d * 0.5, verify_prior.get(), frame.is_some())
            } else {
                (Vec::new(), Vec::new())
            };
            let adaptive = |pp: &PocketParams| match (rest, method, avoid_spec.as_ref()) {
                (Some(r), _, _) => machining2d::rest_adaptive_previous(&region, pp, r, ahead_cols.as_ref()),
                (None, machining2d::AdaptiveMethod::Spiral, Some(spec)) => {
                    machining2d::adaptive_spiral_avoid_on(&region, pp, spec, corner_relief, &side)
                }
                (None, machining2d::AdaptiveMethod::Spiral, None) => {
                    machining2d::pocket_started_on(&region, pp, &holes, corner_relief, &side)
                }
                // #1733: the loops are arcs already; the option is
                // refused by name, never ignored (`sane` says it first).
                (None, machining2d::AdaptiveMethod::Trochoidal, _) if *blend_turns => Err(GenError::Invalid(
                    "arc turns at corners are not available with the Trochoidal method".into(),
                )),
                (None, machining2d::AdaptiveMethod::Trochoidal, Some(spec)) => {
                    machining2d::adaptive_trochoidal_avoid(&region, pp, troch, spec)
                }
                (None, machining2d::AdaptiveMethod::Trochoidal, None) => {
                    machining2d::adaptive_trochoidal_with(&region, pp, troch)
                }
            };
            let mut path = adaptive(&pp)?;
            if let Some(m) = carry_need!(&relieved_region, &path) {
                pp.links.approach.material_top = Some(m);
                lk = pp.links;
                path = adaptive(&pp)?;
            }
            // #1446 / #3355 / #3696: name ignored pass-start and entry choices.
            if rest.is_some() {
                super::rest_op::say_adaptive_rest_ignored(&mut path, *pass_start, *entry);
            }
            super::predrilled_entry::say(&mut path, hole_notes);
            relief_zones = zones;
            (relieved_region, path)
        }
        OpParams::Offset2D {
            stepover,
            stock_to_leave,
            stepdown,
            feed,
            plunge_feed,
            climb,
            entry,
            helix_radius,
            blend_turns,
            blend_radius,
            corner_relief,
            pass_start,
            picks,
            ..
        } => {
            let region = region_for_job(
                    &mut picked_region,
                    &mut section_z,
                    &src,
                    &params,
                m_gen,
                frame.as_ref(),
            )?;
            let mut pp = PocketParams {
                    links: lk,
                    tool_diameter: d,
                    stepover: *stepover,
                    stock_to_leave: *stock_to_leave,
                    clearance_z: hl.clearance,
                    retract_z: hl.retract,
                    top_z: req_z(hl.top, "Top of Part Z")?,
                    bottom_z: req_z(hl.bottom, "Bottom of Part Z")?,
                    stepdown: *stepdown,
                    feed: *feed,
                    plunge_feed: *plunge_feed,
                    climb: *climb,
                    strategy: PocketStrategy::Waterline,
                    entry: *entry,
                    helix_radius: *helix_radius,
                    optimal_load: crate::load::DEFAULT_OPTIMAL_LOAD,
                    blend_turns: *blend_turns,
                    blend_radius: *blend_radius,
            };
            pp.validate()?;
            let (relieved_region, zones) = super::corner_relief::check_op_relief(
                &region,
                &super::corner_relief::JobReliefCtx {
                    tool_diameter: d,
                    stock_to_leave: *stock_to_leave,
                    top_z: pp.top_z,
                    bottom_z: pp.bottom_z,
                    relief: corner_relief,
                    stock_region: stock_region.as_ref(),
                    stock_facets: stock_facets.as_deref(),
                    src: &src,
                    params: &params,
                    material: &material,
                    m_gen,
                    frame: frame.as_ref(),
                    face_band: face_band.as_ref(),
                    avoid: avoid_spec.as_ref(),
                    part_solid,
                    around_part,
                    keep_parts: &keep_parts,
                    neighbour_parts: &neighbour_parts,
                },
            )?;
            // #3316: the stock footprint in the area's frame tells a start
            // ring in open air from one on a wall. #3744: Auto round a part
            // reads it too, to pick the side of the one ring set.
            let side = machining2d::StartSide {
                start: *pass_start,
                stock: (*pass_start != machining2d::PassStart::Auto || around_band)
                    .then(|| super::pass_start_stock::footprint(stock_region.as_ref(), frame.as_ref(), stock_facets.as_deref(), &src, &params, &material))
                    .flatten(),
                around_part: around_band,
            };
            // #3325: the start and exit picks seat each level's rings; an
            // empty seam is the automatic path, byte for byte.
            let seam = machining3d::LevelSeam::of(picks);
            let cut = |pp: &PocketParams| machining2d::offset_picked_on(&region, pp, avoid_spec.as_ref(), corner_relief, &side, &seam);
            let mut path = cut(&pp)?;
            if let Some(m) = carry_need!(&relieved_region, &path) {
                pp.links.approach.material_top = Some(m);
                lk = pp.links;
                path = cut(&pp)?;
            }
            relief_zones = zones;
            (relieved_region, path)
        }
        OpParams::Pocket3D {
            stepover,
            stock_to_leave,
            stepdown,
            feed,
            plunge_feed,
            climb,
            strategy,
            entry,
            helix_radius,
            rest_rough,
            optimal_load,
            feed_opt,
            shell,
            method,
            pass_start,
            ..
        } => {
            // The region is the model's own silhouette (see
            // `region_for`); the level law sections the facets
            // themselves at every plane, so there is nothing here for a
            // picked loop to add - and nothing to erode by hand either:
            // one erosion per level, from that level's target.
            let source_built = picked_region.is_none();
            let region = region_for_job(
                    &mut picked_region,
                    &mut section_z,
                    &src,
                    &params,
                m_gen,
                frame.as_ref(),
            )?;
            // #5184: a selection of faces limits the clearing to the
            // footprint of the picked faces, inside the area controls'
            // own region. A selection that cannot limit it is refused
            // by name - never a silent whole-model clear.
            let picked_faces = super::finish_picks::limit(finish_picks.take(), &m_gen.facets, "3D Pocket", true)?;
            // #5678: a positive Boundary offset grows that footprint,
            // inside the same region.
            let offset_grown = match (picked_faces.footprint.as_ref(), picked_faces.grow, picked_faces.open_floor) {
                (Some(fp), Some(grow), Some(floor)) if frame.is_none() => {
                    Some(super::open_edge::grown_by_offset(&region, fp, grow, &neighbour_parts, floor)?)
                }
                _ => None,
            };
            let (region, source_built) = match picked_faces.footprint.as_ref() {
                Some(fp) => (super::finish_picks::keep_region(region, fp)?, false),
                None => (region, source_built),
            };
            // #5181: the picked floor's open edges are air, as on a 2D
            // pick (#5185): the centre passes them by half a radius.
            // #5678: the notch refusal reads the offset's growth too.
            let region = match picked_faces.open_floor {
                Some(floor) if frame.is_none() => super::open_edge::past_open_picks(
                    region,
                    &m_gen.facets,
                    &neighbour_parts,
                    floor,
                    d * 0.5,
                    *stock_to_leave,
                    offset_grown.as_ref(),
                )?,
                _ => region,
            };
            let region = match offset_grown {
                Some(grown) => region.union(&grown)?,
                None => region,
            };
            // #1749: the silhouette's outside is air, so on a whole model
            // the centre rides up to the silhouette edge - an open-sided
            // notch is cleared past its open edge, never left as a ridge
            // a radius wide. The setup's other parts stay out of reach.
            // A picked or controlled region is the user's boundary and
            // stays as given. #1774: the footprint reaches out to the
            // stock's outline, so stock far past the silhouette is
            // cleared too (the 2D pocket's #12 reading); a tilted
            // plane refuses by name (no 3D Pocket carries one today).
            // #1950: the Adaptive plain ladder reaches 2r past the stock,
            // so its stock ring is planned from the air. The shell and
            // rest variants keep the old band.
            // #1591: the Trochoidal method reads the method only under
            // Adaptive, off the shell (whose rings the method never
            // replaces). Its loops are not planned from the air.
            let troch = matches!(strategy, PocketStrategy::Adaptive) && !*shell && *method == machining2d::AdaptiveMethod::Trochoidal;
            // A tool that is not centre-cutting (an indexable face mill)
            // on rings started Outside takes the same band: each level's
            // start ring runs in the air past the stock edge and the level
            // is entered there, never by a plunge or ramp into the stock.
            let rings_out = matches!(strategy, PocketStrategy::OffsetRings | PocketStrategy::Waterline)
                && *pass_start == machining2d::PassStart::Outside
                && !*shell
                && !*rest_rough;
            let rings_air = rings_out && !tool.center_cutting;
            let air = (matches!(strategy, PocketStrategy::Adaptive) && !*shell && !*rest_rough && !troch) || rings_air;
            let (region, beside) = super::open_side::open_footprint(region, source_built, frame.is_some(), &src, &neighbour_parts, stock_region.as_ref(), d * 0.5, air, *stock_to_leave)?;
            let air_stock = if air && source_built && matches!(src, SrcRef::Entity(_)) { stock_region.as_ref() } else { None };
            // #5681: the air plan and its entry read the stock's whole
            // silhouette: the sliced footprint misses a thin flange or
            // skirt between two slices, and an entry proved against it
            // alone went down through that metal with no plunge law. A
            // footprint that misses nothing (a prism stock) stays as is.
            let air_whole = air_stock.filter(|_| !super::air_stock::footprint_only()).and_then(|fp| {
                let whole = super::air_stock::silhouette(super::material_source::judged_stock(stock_facets.as_deref(), &src, &params, &material), Some(fp))?;
                super::air_stock::missed(Some(&whole), Some(fp)).map(|_| whole)
            });
            let air_stock = air_whole.as_ref().or(air_stock);
            // #4739: each level's fit is judged by the tip the verify trusts.
            // #4976: and by its flute length, where the tip's arc ends.
            let judged = verify::Cutter::judged(&geom, Some(cutter));
            let tip = crate::links::Approach { tool_corner: judged.corner_r, tool_flute: judged.flute_len, ..lk.approach };
            let mut pp = Pocket3DParams {
                links: crate::links::Links { approach: tip, ..lk },
                tool_diameter: d,
                stepover: *stepover,
                stock_to_leave: *stock_to_leave,
                clearance_z: hl.clearance,
                top_z: req_z(hl.top, "Top of Part Z")?,
                bottom_z: req_z(hl.bottom, "Bottom of Part Z")?,
                stepdown: *stepdown,
                feed: *feed,
                plunge_feed: *plunge_feed,
                climb: *climb,
                strategy: *strategy,
                retract_z: hl.retract,
                entry: *entry,
                helix_radius: *helix_radius,
                optimal_load: *optimal_load,
                pass_start: *pass_start,
            };
            // #1950: steel in the air band refuses the op by name.
            if let Some(st) = air_stock {
                let named: Vec<_> = fixture_names.iter().map(String::as_str).zip(fixtures.iter()).collect();
                super::open_side::air_band_refusal(&region, st, &named, pp.bottom_z, *stock_to_leave, rings_air)?;
            }
            // #5445: rings started Outside are told the stock's convex hull
            // (in the op's own frame, as the pass start reads it): it is
            // never smaller than the stock at any height, so a ring start
            // the air reaches is entered from the side, down in the air
            // beside it. With the air band too (a tool that is not
            // centre-cutting): the band's outline is the sliced footprint,
            // which misses what stands between two slices, so each plunge
            // that skips the plunge law is proved against the hull and the
            // band only plans. The lead stands inside the level's own
            // cutter-centre area (`lead_in`), so every wall and keep-out
            // stands off it as off any pass the plan could make there.
            let side_stock = (rings_out && matches!(src, SrcRef::Entity(_)))
                .then(|| super::pass_start_stock::hull(frame.as_ref(), stock_facets.as_deref(), &src, &params, &material))
                .flatten();
            let air_stock = match (air_stock, side_stock.as_ref()) {
                (Some(band), clear) => Some(machining3d::OpenStock { band, clear }),
                (None, clear) => clear.map(machining3d::OpenStock::prism),
            };
            // Re-machining (M3.1 D): what the program ahead of this
            // pocket left standing bounds the coarse run, so it cuts
            // the shelves its predecessors already cleared only if the
            // mask says material still stands there. Nothing ahead (or
            // nothing cut) is `None`, and the path is what it was. The
            // mask itself was resolved on the caller's thread (M5.3 B)
            // - an Arc, because a height field this size is never
            // cloned just to move it between threads.
            let prior = prior
                .take()
                .ok_or_else(|| unreached("re-machining mask"))??;
            // Read through the stock seam (M7.3 4/6): motion takes the
            // column reader, never the grid itself.
            let mask_cols = prior.grid.as_ref().map(crate::stock_sim::Columns::of_grid);
            let mask = mask_cols.as_ref();
            // The rest pass's verdict rides the path: what the sim
            // still reports after the closing ladder is the closing
            // report's business (the simulation view), not a silent
            // extra here.
            // #3329: the start / exit picks seat each level's passes; no
            // pick is the match below, move for move.
            let seam = machining3d::LevelSeam::of(&params.path_picks());
            // #1449: the holes the program ahead proves open, for the plain
            // ladder; each other ladder keeps its entry and says so by name.
            let unread = [
                (!seam.is_empty(), "start or exit points"),
                (troch, "the Trochoidal method"),
                (avoid_spec.is_some(), "\"Do not touch\" items"),
                (*shell, "the offset shells"),
                (*rest_rough, "rest roughing"),
            ];
            let (holes, hole_notes) =
                super::predrilled_entry::rough3d(lk.approach.predrilled, &unread, &drills_ahead, d * 0.5, || verify_prior.get(), frame.is_some());
            let ladder = |pp: &Pocket3DParams| match &avoid_spec {
                spec if !seam.is_empty() => {
                    machining3d::pocket3d_picked(&material.facets, &region, air_stock, pp, *shell, mask, spec.as_ref(), &seam)
                }
                spec if troch => {
                    machining3d::pocket3d_trochoidal(&material.facets, &region, pp, *rest_rough, mask, spec.as_ref())
                }
                Some(spec) if air_stock.is_some() => machining3d::pocket3d_open_avoid(
                    &material.facets,
                    &region,
                    air_stock,
                    pp,
                    mask,
                    spec,
                ),
                Some(spec) => machining3d::pocket3d_avoid(
                    &material.facets,
                    &region,
                    pp,
                    *rest_rough,
                    *shell,
                    mask,
                    spec,
                ),
                None => match (*shell, *rest_rough) {
                    // The level ladder, and its rest-closing sibling:
                    // planes all the way down (M2.1b).
                    (false, false) if !holes.is_empty() => {
                        machining3d::pocket3d_predrilled(&material.facets, &region, air_stock, pp, mask, &holes)
                    }
                    (false, false) => {
                        machining3d::pocket3d_open_prev(&material.facets, &region, air_stock, pp, mask)
                    }
                    (false, true) => {
                        machining3d::pocket3d_with_rest_prev(&material.facets, &region, pp, mask)
                            .map(|(p, _)| p)
                    }
                    // The offset shells (M2.5 F): the same XY plan, the
                    // same superset laws, the rings riding the model's
                    // relief between the planes - and on steep flanks
                    // answering at the waterline, exactly where the plain
                    // ladder's rings already stood.
                    (true, false) => {
                        machining3d::pocket3d_offset_prev(&material.facets, &region, pp, mask)
                    }
                    (true, true) => {
                        machining3d::pocket3d_offset_with_rest_prev(
                            &material.facets,
                            &region,
                            pp,
                            mask,
                        )
                        .map(|(p, _)| p)
                    }
                },
            };
            let mut generated = ladder(&pp);
            // #4749: the stock a Top below the raw or faced top leaves
            // standing over the region (#1559, as the 2D ladders read it):
            // where the plain entry rapids down into it, the ladder runs
            // again with the carried top, so each descent starts over it
            // and feeds down. A path whose entries stay in air keeps its
            // moves byte for byte.
            if let Ok(path) = &generated
                && let Some(m) = carry_need!(&region, path)
            {
                pp.links.approach.material_top = Some(m);
                lk.approach.material_top = Some(m);
                generated = ladder(&pp);
            }
            let path = match generated {
                Ok(path) => super::open_side::uncut_beside(path, beside)?, // #6124
                // The ladder's words are "the model fills the pocket"
                // - true of an unmasked nothing-to-cut. With a mask
                // the truer sentence names the program: it already
                // machined here, and the mask law only ever removes
                // cuts, so the whole path is air. A tool that does not
                // fit keeps the ladder's own reason (#4738).
                Err(e) => return Err(machining3d::masked_empty(e, mask.is_some())),
            };
            // The feed modulation is a re-read of the finished path
            // against the sim (M2.1d): same moves, new F words - it
            // runs after both ladder variants, never instead of one.
            let path = if *feed_opt {
                machining3d::optimize_feed(&path, &material.facets, &region, &pp)?
            } else {
                path
            };
            let mut path = path;
            // #5680: a wall the program ahead left a thicker skin on, above
            // what this path's own flutes cleared there - each vertical
            // rapid at it feeds through the skin at the plunge feed (the
            // 3D Pocket carries no retract feed), and verify's skin law
            // (below) judges what is left.
            // The edge cuts the full radius from the corner up: a bull
            // nose's corner, a ball's whole radius, a flat end mill's none.
            let corner = match tool.kind {
                crate::tools::ToolKind::BallNose => d * 0.5,
                crate::tools::ToolKind::BullNose => tool.corner_r,
                _ => 0.0,
            };
            skin_law = verify::LeaveLaw::of(d * 0.5, prior_leave, *stock_to_leave, tool.flute_len, corner).filter(|_| frame.is_none());
            if let Some(law) = &skin_law {
                let feeds = machining3d::SkinFeeds { up: pp.plunge_feed, down: pp.plunge_feed };
                machining3d::feed_through_skin(&mut path, &material.facets, law, mask, stock_top_z, feeds);
            }
            path.notes.extend(picked_faces.note);
            super::predrilled_entry::say(&mut path, hole_notes);
            (region, path)
        }
        // #1531: a flat end mill or bull-nose cuts the Waterline pattern
        // with its own shape - whole Z-level loops at the stated stepdown,
        // straight moves only, planned on the mesh the verdict reads
        // (`finish3d_shaped`). Every other pattern refuses it by name.
        OpParams::Finish3D { .. } if super::finish3d_tool::is_shaped(tool.kind) => {
            let region = region_for_job(&mut picked_region, &mut section_z, &src, &params, m_gen, frame.as_ref())?;
            let unsupported = super::finish3d_shaped::Unsupported {
                area_controls: face_band.is_some(),
                picked_faces: finish_picks.is_some(),
                avoid: avoid_spec.is_some(),
                path_picks: !finishing3d::RasterSeam::of(&params.path_picks()).is_empty(),
            };
            let (solid_top, solid_fp) = if tool.center_cutting {
                (f64::INFINITY, None)
            } else {
                super::plunge_solid::plunge_solid(stock_facets.as_deref(), m_gen, frame.as_ref())
            };
            let solid = camcraft_motion::plunge_law::Solid { top: solid_top, footprint: solid_fp.as_ref() };
            let job = super::finish3d_shaped::Job { tool_name: &tool_name, tool: &tool, hl: &hl, stock_top: lk.approach.stock_top };
            let path = super::finish3d_shaped::generate(&params, &job, unsupported, &material.facets, &solid)?;
            (region, path)
        }
        OpParams::Finish3D {
            pattern,
            direction_angle,
            stepover,
            tolerance,
            chord_tolerance,
            feed,
            plunge_feed,
            climb,
            ramp,
            min_step,
            ramp_angle,
            entry_ramp,
            steep_stepover,
            pencil_reference,
            fill_openings,
            gap_link,
            waterlines,
            pass_start,
            stepdown,
            ..
        } => {
            // #1531: a ball's levels follow the scallop law, never a
            // stated stepdown.
            if stepdown.is_some() && tool.kind == crate::tools::ToolKind::BallNose {
                return Err(GenError::Invalid(format!(
                    "3D Finish with the ball-nose '{tool_name}' spaces its levels by the scallop law - clear the stepdown, which only a flat end mill or bull-nose Waterline reads"
                )));
            }
            // Ball jurisdiction: the rings are the tangent locus of a
            // sphere. A flat-bottomed or torus-bottomed cutter's
            // forbidden set is not this facetwise support scan (the
            // Minkowski sum differs), so an end mill here refuses by
            // name - never a ball path dressed as something else.
            if tool.kind != crate::tools::ToolKind::BallNose {
                return Err(GenError::Invalid(format!(
                    "3D Finish needs a ball-nose tool, '{}' is a {}",
                    tool_name, tool.kind
                )));
            }
            let region = region_for_job(
                    &mut picked_region,
                    &mut section_z,
                    &src,
                    &params,
                m_gen,
                frame.as_ref(),
            )?;
            let fp = Finish3DParams {
                pattern: *pattern,
                stepover: *stepover,
                tool_diameter: d,
                tolerance: *tolerance,
                chord_tolerance: *chord_tolerance,
                clearance_z: hl.clearance,
                retract_z: hl.retract,
                top_z: req_z(hl.top, "Top of Part Z")?,
                bottom_z: req_z(hl.bottom, "Bottom of Part Z")?,
                feed: *feed,
                plunge_feed: *plunge_feed,
                climb: *climb,
                ramp: *ramp,
                min_step: *min_step,
                ramp_angle: *ramp_angle,
                entry_ramp: *entry_ramp,
                steep_stepover: *steep_stepover,
                pencil_reference: *pencil_reference,
                gap_link: *gap_link,
                waterlines: *waterlines,
            };
            // The pattern picks the generator; Waterline never
            // reaches the raster code at all. SteepShallow is the
            // parallel kernel's twin (M2.5 A): the same raster, the
            // same ladder, and the border law inside `emit_rings`
            // that keeps the rings off shallow tangency - which is
            // the whole difference, and it lives in the pattern.
            // M11.3 owed: the centre-cutting law judges the finished
            // path (read only for a tool that is not centre-cutting).
            let (solid_top, solid_fp) = if tool.center_cutting {
                (f64::INFINITY, None)
            } else {
                super::plunge_solid::plunge_solid(stock_facets.as_deref(), m_gen, frame.as_ref())
            };
            let solid = camcraft_motion::plunge_law::Solid { top: solid_top, footprint: solid_fp.as_ref() };
            // The area controls (M11.5 owed): the whole-model path is
            // clipped to the tool-centre area the law resolved - the
            // precompute above put the controlled region in `region`
            // and its forbidden zones in the band slot Face reads.
            let clip = match face_band.take() {
                Some((forbidden, _)) => Some(super::finish_clip::centre_area(&region, &forbidden, d * 0.5)?),
                None => None,
            };
            // #4734: picked faces limit the cut - the centre keeps within
            // a tool radius of their footprint, inside the area controls'
            // own area; a pick that cannot limit it is named in a note.
            let picked = super::finish_picks::limit(finish_picks.take(), &m_gen.facets, "3D Finish", false)?;
            let clip = super::finish_clip::within_picks(clip, picked.footprint.as_ref(), d * 0.5)?;
            let clip = super::avoid::finish_centre_area(clip, &region, avoid_spec.as_ref(), &fp)?;
            // The land model (#1196): the path is PLANNED on the model
            // plus lids over its closed openings narrower than the
            // stated width - only ever added facets, so the path can
            // rise, never sink; the verdict below still reads the real
            // model. Geodesic marches from the open boundary, and the
            // lids would be new open boundary: refused by name. Pencil
            // and Corner walk crease loci off the mesh's shared-edge
            // index, which the lids (sharing no edge with the model)
            // never join: they would still clean the creases INSIDE a
            // lidded opening, so the land note would lie - refused by
            // name too. Flow grounds every column on the same support
            // as Parallel and honours the lids (pinned in motion's
            // finish3d_land).
            if !*waterlines
                && matches!(
                    *pattern,
                    finishing3d::FinishPattern::Waterline
                        | finishing3d::FinishPattern::Blend
                        | finishing3d::FinishPattern::Morph
                )
            {
                return Err(GenError::Invalid(format!(
                    "{pattern:?} 3D finish relies on the waterline ring pass - enable waterlines or pick a shallow-first pattern"
                )));
            }
            let land = match fill_openings {
                Some(_) if *pattern == finishing3d::FinishPattern::Geodesic => {
                    return Err(GenError::Invalid(
                        "Geodesic 3D finish cannot fill openings: the lids would be new open boundary for the march - clear 'Fill openings' or pick another pattern".into(),
                    ));
                }
                Some(_)
                    if matches!(
                        *pattern,
                        finishing3d::FinishPattern::Pencil | finishing3d::FinishPattern::Corner
                    ) =>
                {
                    return Err(GenError::Invalid(format!(
                        "{pattern:?} cleans the creases inside openings, so it cannot fill them - clear 'Fill openings' or pick another pattern"
                    )));
                }
                Some(w) => Some((finishing3d::fill_openings(&material.facets, *w, *tolerance)?, *w)),
                None => None,
            };
            let drive = land.as_ref().map_or(&material.facets[..], |(f, _)| f.facets.as_slice());
            // #3329: the picks choose the raster corner where the Parallel
            // cut starts and where its last pass ends (each other pattern
            // refuses a pick by name); an empty seam is the automatic
            // path, byte for byte.
            let seam = finishing3d::RasterSeam::of(&params.path_picks());
            let (seamed_ends, boundary_link) = (std::cell::Cell::new(None), std::cell::Cell::new(None));
            let link_ceil = super::finish_links::LinkCeiling::of(&mut verify_prior, d * 0.5, stock_top_z);
            let run = |fp: &Finish3DParams| -> Result<Toolpath, GenError> {
                let whole = match fp.pattern {
                _ if !seam.is_empty() || super::finish3d_boundary::on(&params) => {
                    super::finish3d_boundary::raster(&params, drive, fp, *direction_angle, &seam, &seamed_ends, &boundary_link, clip.as_ref())?
                }
                finishing3d::FinishPattern::Waterline => {
                    finishing3d::waterline(drive, fp)?
                }
                finishing3d::FinishPattern::Parallel => {
                    finishing3d::parallel_with_angle(drive, fp, *direction_angle)?
                }
                finishing3d::FinishPattern::ParallelMulti
                | finishing3d::FinishPattern::Scallop
                | finishing3d::FinishPattern::SteepShallow => {
                    finishing3d::parallel(drive, fp)?
                }
                finishing3d::FinishPattern::Radial => finishing3d::radial(drive, fp)?,
                finishing3d::FinishPattern::Spiral => finishing3d::spiral(drive, fp)?,
                finishing3d::FinishPattern::Contour => {
                    finishing3d::contour_from(drive, fp, *pass_start)?
                }
                finishing3d::FinishPattern::Project => finishing3d::project(drive, fp)?,
                finishing3d::FinishPattern::Flat => {
                    finishing3d::flat_from(drive, fp, *pass_start)?
                }
                // The crease pair (M2.5 B): the same locus walk in
                // pencil.rs, and the band filter's reference is the
                // only thing that differs - Corner asks its own
                // ball's band, Pencil the stated reference's.
                finishing3d::FinishPattern::Pencil => finishing3d::pencil(drive, fp)?,
                finishing3d::FinishPattern::Corner => finishing3d::corner(drive, fp)?,
                // M2.5 C. Ramp is Parallel's twin with the sloped
                // laws always on - the diagonal chains (M2.2e) and
                // the ramped ring entries (M8.2 B) are the two
                // certified ways a cut engages without a vertical
                // plunge; the pattern only forces what the pane
                // otherwise asks. MorphSpiral rides the spiral's
                // march with the terrain's LOCAL scallop spacing;
                // Geodesic marches the iso contours of the open
                // boundary's distance field.
                finishing3d::FinishPattern::Ramp => {
                    let mut q = *fp;
                    q.pattern = finishing3d::FinishPattern::Parallel;
                    q.ramp = true;
                    q.entry_ramp = true;
                    finishing3d::parallel(drive, &q)?
                }
                finishing3d::FinishPattern::MorphSpiral => {
                    finishing3d::morphed_spiral(drive, fp)?
                }
                finishing3d::FinishPattern::Geodesic => {
                    finishing3d::geodesic(drive, fp)?
                }
                // M2.5 D. Blend is Parallel's raster plus the ring
                // ladder reading the border at the BAND line: the
                // 30-45° transition gets both families' lines and
                // the seam's staircase is shaved, per `blend`'s own
                // note - the difference lives in `emit_rings`.
                finishing3d::FinishPattern::Blend => {
                    finishing3d::blend(drive, fp)?
                }
                // M2.5 D. Morph is the waterline ladder PLUS the
                // ruled lofts between its levels: the ring part is
                // emit_rings' ordinary walk (Morph is neither steep
                // nor band there), and `morph` adds one column-
                // grounded interpolated guide per paired level gap.
                finishing3d::FinishPattern::Morph => {
                    finishing3d::morph(drive, fp)?
                }
                // M2.5 E. Flow is the 5-axis kind's field law asked
                // of a 3-axis machine: the host lives in
                // `multiaxis::flow3d` - the SAME `build_field` the
                // Flow5D operation runs, no `stamp_axes` - so the
                // grain lives once and the two entries can never
                // drift.
                finishing3d::FinishPattern::Flow => {
                    crate::multiaxis::flow3d(drive, fp)?
                }
                };
                // M13.10: the clip's re-entries ramp along the kept chain under the guard's
                // `entry_ramp` retry, from the solid's top (infinite for a centre-cutting
                // tool, so its re-entry stays the plunge it may make). #5837: then the links.
                match &clip {
                    Some(c) => super::finish_clip::clip_path(whole, c, fp, solid_top).map_err(|e| {
                        match avoid_spec.as_ref() {
                            Some(spec) => GenError::Invalid(format!(
                                "3D Finish cannot keep clear of 'Do not touch' {}: {e}", spec.names_list()
                            )),
                            None => e,
                        }
                    }),
                    None => Ok(whole),
                }.map(|path| super::finish3d_boundary::certify(&link_ceil, path, drive, fp, clip.as_ref(), boundary_link.get()))
            };
            let mut path = finishing3d::center_cut_guard(tool.center_cutting, &solid, &fp, run)?;
            // #3329: the clip of the area controls may cut the picked
            // corner away; the finished path keeps it, or is refused.
            if let Some(ends) = seamed_ends.get() {
                finishing3d::raster_ends_kept(
                    &path,
                    ends,
                    &seam,
                    "the area controls clip the raster",
                    "clear the area controls ('Do not touch', the machining boundary) or the picks",
                )?;
            }
            if clip.is_some() && let Some(spec) = &avoid_spec {
                path.notes.push(format!(
                    "3D Finish keeps clear of 'Do not touch' {}; material beside these items may remain unfinished",
                    spec.names_list()
                ));
            }
            path.notes.extend(picked.note);
            if let Some((f, w)) = &land {
                path.notes.push(f.note(*w));
            }
            (region, path)
        }
        // Deburr (M2.5 E B): the cone stands OVER each exposed edge -
        // rim or convex crease - and breaks it. Tool jurisdiction is
        // the chamfer mill's own cone, and the angle is the TOOL's
        // word, never a second promise on the operation: the op
        // authors only the break width, and `drop` (the kernel's
        // single formula) follows. The congruence test with the 2D
        // chamfer needs no shared number because there is none to
        // disagree with.
        OpParams::Deburr {
            width,
            feed,
            plunge_feed,
            min_edge_angle_deg,
            exclude_holes,
            hole_min_diameter,
            hole_max_diameter,
            unreachable,
            sizing,
            ..
        } => {
            if tool.kind != crate::tools::ToolKind::Taper {
                return Err(GenError::Invalid(format!(
                    "Deburr rides its cone over the edge - it needs a chamfer mill, '{}' is a {}",
                    tool_name, tool.kind
                )));
            }
            if !(0.0..180.0).contains(&tool.tip_angle) || !tool.tip_angle.is_finite() {
                return Err(GenError::Invalid(format!(
                    "Deburr needs a cone tool: '{}' has an included angle of {}, which rules no chamfer",
                    tool_name, tool.tip_angle
                )));
            }
            // The cone's flank must physically reach the contact
            // circle: at the tip's drop the flank stands `width` out
            // from the axis, that far along the flank from the apex -
            // a short-fluted V stands on its shank there, and the
            // ride would dress a cylinder as a cone (the derived
            // float quotes to a tenth, chamfer's reading law).
            // #1890: the largest setback the size law gives any edge.
            let slant = sizing.max_setback(*width) / (0.5 * tool.tip_angle.to_radians()).sin();
            if tool.flute_len < slant - 1e-9 {
                return Err(GenError::Invalid(format!(
                    "the break reaches {:.1} mm up the cone's flank; '{}' has {} mm of flute",
                    slant, tool_name, tool.flute_len
                )));
            }
            let region = region_for_job(
                    &mut picked_region,
                    &mut section_z,
                    &src,
                    &params,
                m_gen,
                frame.as_ref(),
            )?;
            // #1888: the picked chains, then the excluded ones, in one
            // list (`deburr_picks::chains_of`); the source's pick count
            // is where it splits.
            let chains = drive_chains.take().ok_or_else(|| unreached("deburr chains"))??;
            let (include, exclude) = chains.split_at(super::deburr_picks::picked(&src).min(chains.len()));
            // #3329: the start / exit picks order the chains; an empty
            // seam is the automatic ride, byte for byte.
            let seam = finishing3d::ChainSeam::of(&params.path_picks(), tool.diameter);
            let path = finishing3d::deburr_seamed(
                &material.facets,
                &DeburrParams {
                    width: *width,
                    tip_angle_deg: tool.tip_angle,
                    clearance_z: hl.clearance,
                    top_z: req_z(hl.top, "Window Top Z")?,
                    bottom_z: req_z(hl.bottom, "Window Bottom Z")?,
                    feed: *feed,
                    plunge_feed: *plunge_feed,
                    min_edge_angle_deg: *min_edge_angle_deg,
                    exclude_holes: *exclude_holes,
                    hole_min_diameter: *hole_min_diameter,
                    hole_max_diameter: *hole_max_diameter,
                    unreachable: *unreachable,
                    sizing: *sizing,
                },
                &finishing3d::DeburrEdges { include, exclude },
                &seam,
            )?;
            (region, path)
        }
        // #1894: the Deburr's edges and size with the axis tilted onto
        // each break; the kernel poses, dodges the holder and refuses.
        OpParams::MultiAxisDeburr { .. } => {
            // The posed cone guard reads only its source mesh. Other
            // kept parts have no chamfer grant and must not pass unjudged.
            if !keep_parts.is_empty() || !neighbour_parts.is_empty() {
                return Err(GenError::Invalid("Multi-Axis Deburr cannot judge the posed cutter against other kept parts; use a document with only the source part".into()));
            }
            super::multiaxis_deburr_op::refuse_unread_fixtures(&unread_steel)?;
            super::multiaxis_deburr_op::audit_stock(stock_facets.as_deref(), m_gen, frame.as_ref())?;
            let cone_d = super::multiaxis_deburr_op::cone_diameter(&tool, &tool_name)?;
            // #3568: Axis4 turns about the mounted machine's own tilting rotary.
            let rotary = super::multiaxis_deburr_op::axis4_rotary(&params, machine_rotaries.as_ref())?;
            let region = region_for_job(&mut picked_region, &mut section_z, &src, &params, m_gen, frame.as_ref())?;
            let chains = drive_chains.take().ok_or_else(|| unreached("deburr chains"))??;
            let (include, exclude) = chains.split_at(super::deburr_picks::picked(&src).min(chains.len()));
            let window = (hl.clearance, req_z(hl.top, "Window Top Z")?, req_z(hl.bottom, "Window Bottom Z")?);
            let kp = super::multiaxis_deburr_op::kernel_params(&params, window, tool.tip_angle, cone_d, shank_of(&tool), rotary)
                .ok_or_else(|| unreached("multi-axis deburr params"))?;
            let obstacles = super::multiaxis_deburr_op::obstacle_facets(&fixture_names, &fixtures, mesh_steel, yaw_ctx.as_ref().map(|(yw, _)| yw), frame.as_ref());
            let bands = super::multiaxis_deburr_op::tool_bands(&steel_geom, &holder, spindle);
            let path = super::multiaxis_deburr_op::ride(&m_gen.facets, &kp, &cutter, &finishing3d::DeburrEdges { include, exclude }, &obstacles, &bands)?;
            super::plunge_solid::audit_posed(
                "Multi-Axis Deburr", tool.center_cutting, stock_facets.as_deref(), m_gen, frame.as_ref(), &path, d * 0.5,
            )?;
            (region, path)
        }
        // The simultaneous-axis kinds (M5.1 stage C). The ball-center
        // path is the finish's own - a sphere's envelope is rotation-
        // invariant, so leaning the spindle changes what the SHANK
        // sees, not what the ball leaves - and the kind adds the POSE
        // to every cut move. No ramp, no min_step: the plunge owns
        // the first contact, and the scallop law alone authors the
        // ladder. The two arms are the same generator pair the finish's
        // pattern combo runs, with the axis stamp bolted on.
        OpParams::Contour5D {
            tolerance,
            chord_tolerance,
            feed,
            plunge_feed,
            climb,
            lead_deg,
            lag_deg,
            max_tilt_deg,
            shank_avoid,
            ..
        }
        | OpParams::Parallel5D {
            tolerance,
            chord_tolerance,
            feed,
            plunge_feed,
            climb,
            lead_deg,
            lag_deg,
            max_tilt_deg,
            shank_avoid,
            ..
        } => {
            let is_contour = matches!(&params, OpParams::Contour5D { .. });
            // The contour has no stepover field to bind (the or-pattern
            // binds one name on one side and E0642s); read it here,
            // where the parallel's own arm answers.
            let stepover = match &params {
                OpParams::Parallel5D { stepover, .. } => *stepover,
                _ => None,
            };
            if tool.kind != crate::tools::ToolKind::BallNose {
                return Err(GenError::Invalid(format!(
                    "{} needs a ball-nose tool, '{}' is a {}",
                    if is_contour {
                        "5-Axis Contour"
                    } else {
                        "5-Axis Parallel"
                    },
                    tool_name,
                    tool.kind
                )));
            }
            let region = region_for_job(
                    &mut picked_region,
                    &mut section_z,
                    &src,
                    &params,
                m_gen,
                frame.as_ref(),
            )?;
            let fp = Finish3DParams {
                gap_link: finishing3d::GapLink::Jump,
                pattern: if is_contour {
                    finishing3d::FinishPattern::Waterline
                } else {
                    finishing3d::FinishPattern::Parallel
                },
                stepover: if is_contour { None } else { stepover },
                tool_diameter: d,
                tolerance: *tolerance,
                chord_tolerance: *chord_tolerance,
                clearance_z: hl.clearance,
                retract_z: hl.retract,
                top_z: req_z(hl.top, "Top of Part Z")?,
                bottom_z: req_z(hl.bottom, "Bottom of Part Z")?,
                feed: *feed,
                plunge_feed: *plunge_feed,
                climb: *climb,
                ramp: false,
                min_step: None,
                ramp_angle: 45.0,
                entry_ramp: false,
                steep_stepover: None,
                pencil_reference: None,
                waterlines: true,
            };
            let axis = crate::multiaxis::AxisControl {
                lead_deg: *lead_deg,
                lag_deg: *lag_deg,
                max_tilt_deg: Some(*max_tilt_deg),
            };
            // Stage F's dodge is opt-in and adds nothing when off:
            // None means the stamp never measures the shank, so the
            // paths of every v28 document regenerate byte-identical.
            let shank = (*shank_avoid).then(|| shank_of(&tool));
            // M11.3 owed: the centre-cutting law, read along the pose.
            // #3330: the contour's start / exit picks seat its rings; an
            // empty seam is the automatic ladder, byte for byte.
            let seam = crate::finishing3d::RingSeam::of(&params.path_picks());
            // #3330: the parallel's picks choose the raster corner where
            // the cut starts and where the last pass ends; an empty seam
            // is the automatic order, byte for byte.
            let raster = crate::finishing3d::RasterSeam::of(&params.path_picks());
            let run = |q: &Finish3DParams| if is_contour {
                crate::multiaxis::contour5d_seamed(&material.facets, q, &axis, shank.as_ref(), &seam)
            } else {
                crate::multiaxis::parallel5d_seamed(&material.facets, q, &axis, shank.as_ref(), &raster).map(|(t, _)| t)
            };
            let kind = if is_contour { "5-Axis Contour" } else { "5-Axis Parallel" };
            let path = super::plunge_solid::guard_posed(
                kind, tool.center_cutting, tool.kind == crate::tools::ToolKind::BallNose, stock_facets.as_deref(), m_gen, frame.as_ref(), &fp, run,
            )?;
            (region, path)
        }
        // M5.1 stage D: the swarf family. The path is the raster run
        // along the ruling the model states, so the numbers ride the
        // parallel's law; what the kind ADDS is where the ruling comes
        // from - the generator reads it off the facets, and refuses by
        // name (a dome, a Z-wall) when the surface has none. The
        // ladder's count is the one field the plain kind has no name
        // for, so it reads back below, the twins' stepover trick.
        OpParams::Swarf {
            tolerance,
            chord_tolerance,
            stepover,
            feed,
            plunge_feed,
            climb,
            lead_deg,
            lag_deg,
            max_tilt_deg,
            ..
        }
        | OpParams::AdvancedSwarf {
            tolerance,
            chord_tolerance,
            stepover,
            feed,
            plunge_feed,
            climb,
            lead_deg,
            lag_deg,
            max_tilt_deg,
            ..
        } => {
            let is_ladder = matches!(&params, OpParams::AdvancedSwarf { .. });
            let passes = match &params {
                OpParams::AdvancedSwarf { passes, .. } => *passes,
                _ => 1,
            };
            if tool.kind != crate::tools::ToolKind::BallNose {
                return Err(GenError::Invalid(format!(
                    "{} needs a ball-nose tool, '{}' is a {}",
                    if is_ladder { "Advanced Swarf" } else { "Swarf" },
                    tool_name,
                    tool.kind
                )));
            }
            let region = region_for_job(
                    &mut picked_region,
                    &mut section_z,
                    &src,
                    &params,
                m_gen,
                frame.as_ref(),
            )?;
            let fp = Finish3DParams {
                gap_link: finishing3d::GapLink::Jump,
                // The ruling replaces the pattern's choice of lines;
                // the geometry that remains is the parallel's exactly.
                pattern: finishing3d::FinishPattern::Parallel,
                stepover: *stepover,
                tool_diameter: d,
                tolerance: *tolerance,
                chord_tolerance: *chord_tolerance,
                clearance_z: hl.clearance,
                retract_z: hl.retract,
                top_z: req_z(hl.top, "Top of Part Z")?,
                bottom_z: req_z(hl.bottom, "Bottom of Part Z")?,
                feed: *feed,
                plunge_feed: *plunge_feed,
                climb: *climb,
                ramp: false,
                min_step: None,
                ramp_angle: 45.0,
                entry_ramp: false,
                steep_stepover: None,
                pencil_reference: None,
                waterlines: true,
            };
            let axis = crate::multiaxis::AxisControl {
                lead_deg: *lead_deg,
                lag_deg: *lag_deg,
                max_tilt_deg: Some(*max_tilt_deg),
            };
            let run = |q: &Finish3DParams| if is_ladder {
                crate::multiaxis::swarf5d_advanced(&material.facets, q, &axis, &shank_of(&tool), passes)
            } else {
                crate::multiaxis::swarf5d(&material.facets, q, &axis, &shank_of(&tool))
            };
            let kind = if is_ladder { "Advanced Swarf" } else { "Swarf" };
            let path = super::plunge_solid::guard_posed(
                kind, tool.center_cutting, tool.kind == crate::tools::ToolKind::BallNose, stock_facets.as_deref(), m_gen, frame.as_ref(), &fp, run,
            )?;
            (region, path)
        }
        // M5.1 stage E: the rotary twins. The path is the finish's
        // own ladder seen through a frame the FITTED axis defines, so
        // the numbers ride the same law; what the kinds add is the
        // axis - model data, refused by name when the model says
        // nothing of turning (and by the other twin when the part's
        // stance is its sibling's) - and the radial pose in place of
        // the surface normal's.
        OpParams::RotaryContour {
            tolerance,
            chord_tolerance,
            feed,
            plunge_feed,
            climb,
            lead_deg,
            lag_deg,
            max_tilt_deg,
            ..
        }
        | OpParams::RotaryParallel {
            tolerance,
            chord_tolerance,
            feed,
            plunge_feed,
            climb,
            lead_deg,
            lag_deg,
            max_tilt_deg,
            ..
        } => {
            let is_contour = matches!(&params, OpParams::RotaryContour { .. });
            let stepover = match &params {
                OpParams::RotaryParallel { stepover, .. } => *stepover,
                _ => None,
            };
            if tool.kind != crate::tools::ToolKind::BallNose {
                return Err(GenError::Invalid(format!(
                    "{} needs a ball-nose tool, '{}' is a {}",
                    if is_contour {
                        "Rotary Contour"
                    } else {
                        "Rotary Parallel"
                    },
                    tool_name,
                    tool.kind
                )));
            }
            let region = region_for_job(
                    &mut picked_region,
                    &mut section_z,
                    &src,
                    &params,
                m_gen,
                frame.as_ref(),
            )?;
            let fp = Finish3DParams {
                gap_link: finishing3d::GapLink::Jump,
                // The kind names the ladder - waterline rings about
                // the axis, or passes along it - so the pattern byte
                // answers the kernel's own reading.
                pattern: finishing3d::FinishPattern::Waterline,
                stepover: if is_contour { None } else { stepover },
                tool_diameter: d,
                tolerance: *tolerance,
                chord_tolerance: *chord_tolerance,
                clearance_z: hl.clearance,
                retract_z: hl.retract,
                top_z: req_z(hl.top, "Top of Part Z")?,
                bottom_z: req_z(hl.bottom, "Bottom of Part Z")?,
                feed: *feed,
                plunge_feed: *plunge_feed,
                climb: *climb,
                ramp: false,
                min_step: None,
                ramp_angle: 45.0,
                entry_ramp: false,
                steep_stepover: None,
                pencil_reference: None,
                waterlines: true,
            };
            let axis = crate::multiaxis::AxisControl {
                lead_deg: *lead_deg,
                lag_deg: *lag_deg,
                max_tilt_deg: Some(*max_tilt_deg),
            };
            // #2848: picked faces. Rotary Parallel keeps its cut over
            // them (the axis still reads the whole model); a selection
            // the kind cannot use refuses here, by name.
            // #2772 parts 1-2: a stated rotation axis first - the op's
            // own direction, else the machine's stated rotary lines,
            // each anchored through the work offset origin and judged
            // against the model's faces (`axis_stated::judged_any`);
            // nothing stated keeps today's free fit.
            let kind = if is_contour { "Rotary Contour" } else { "Rotary Parallel" };
            let lines = crate::rotary_stated::lines_of(
                crate::rotary_stated::op_stated(&params),
                machine_rotaries.as_ref().map(|(_, r)| r.as_slice()),
                wcs_origin,
            )
            .transpose()
            .map_err(|e| GenError::Invalid(format!("{kind}: {e}")))?;
            let ax = match &lines {
                Some(ls) => crate::multiaxis::axis_stated::judged_any(&material.facets, ls)?,
                None => crate::multiaxis::axis::fit(&material.facets)?,
            };
            let picked = super::rotary_picks::usable(rotary_picks.take(), &material.facets, &ax)?;
            let run = |q: &Finish3DParams| if is_contour {
                crate::multiaxis::rotary_contour_stated(&material.facets, ax, q, &axis, radial.into())
            } else {
                crate::multiaxis::rotary_parallel_over_stated(&material.facets, stock_facets.as_deref(), picked.as_deref(), ax, q, &axis, radial.into())
            };
            // M13.5 B: the letter is the machine's. The line the
            // kernel will turn about - stated (#2772) or fitted - must
            // be a rotary the mounted machine states (A/B on a table,
            // or the spindle's C - issue #33 - whose angle the path
            // then states).
            let spindle_c = super::rotary_gate::letter_gate(machine_rotaries.as_ref(), lines.as_ref().map(|_| &ax), &material.facets, kind)?;
            let path = super::plunge_solid::guard_posed(
                kind, tool.center_cutting, tool.kind == crate::tools::ToolKind::BallNose, stock_facets.as_deref(), m_gen, frame.as_ref(), &fp, run,
            )?;
            // Issue #33: on the spindle's C the path states its angle.
            let path = super::rotary_gate::stamp_spindle_c(
                path,
                spindle_c,
                (machine_rotaries.as_ref(), if is_contour { super::rotary_gate::Unwind::Axial } else { super::rotary_gate::Unwind::NoProof }),
                *tolerance,
                kind,
            )?;
            // #3096: the first rapid from the turret's index position onto the station.
            if let Some(ax) = spindle_c.filter(|_| super::rotary_traverse::answers(machine_kind, lathe_tool, &params, true)) {
                let work = super::rotary_traverse::Work { part: &material.facets, part_solid, kept: &keep_parts, neighbours: &neighbour_parts, stock: stock_facets.as_deref(), stock_aabb, turning: &workholding.0, fixed: &workholding.1, excess: material.excess };
                super::rotary_traverse::judge_about(&path, kind, &ax, &tool, &work)?;
            }
            (region, path)
        }
        // M5.1 stage E2: the rotary rough. The pocket ladder runs in
        // WRAP SPACE about the fitted axis, so the numbers ride
        // Pocket3D's shape - but three of them are read the wrap's
        // way: `stepdown` infeeds RADII, `top_z`/`bottom_z` window
        // the STATIONS (the kernel's own `(h - o.z)/u.z` law), and
        // the rapids plane is the kernel's, one infeed and a tool
        // radius off the stock's skin (M13.8) - what resolves here only stands when
        // the axis stands up. The refusal for a model that says
        // nothing of turning comes from the same axis fit the twins
        // invoke, by name.
        OpParams::RotaryOffset {
            stepover,
            stock_to_leave,
            stepdown,
            feed,
            plunge_feed,
            climb,
            strategy,
            entry,
            helix_radius,
            optimal_load,
            tolerance,
            lead_deg,
            lag_deg,
            max_tilt_deg,
            ..
        } => {
            if tool.kind != crate::tools::ToolKind::BallNose {
                return Err(GenError::Invalid(format!(
                    "Rotary Offset needs a ball-nose tool, '{}' is a {}",
                    tool_name, tool.kind
                )));
            }
            let region = region_for_job(
                    &mut picked_region,
                    &mut section_z,
                    &src,
                    &params,
                m_gen,
                frame.as_ref(),
            )?;
            let mut pp = Pocket3DParams {
                links: lk,
                tool_diameter: d,
                stepover: *stepover,
                stock_to_leave: *stock_to_leave,
                clearance_z: hl.clearance,
                top_z: req_z(hl.top, "Top of Part Z")?,
                bottom_z: req_z(hl.bottom, "Bottom of Part Z")?,
                stepdown: *stepdown,
                feed: *feed,
                plunge_feed: *plunge_feed,
                climb: *climb,
                strategy: *strategy,
                retract_z: hl.retract,
                entry: *entry,
                helix_radius: *helix_radius,
                optimal_load: *optimal_load,
                pass_start: crate::machining2d::PassStart::Auto,
            };
            let axis = crate::multiaxis::AxisControl {
                lead_deg: *lead_deg,
                lag_deg: *lag_deg,
                max_tilt_deg: Some(*max_tilt_deg),
            };
            // `tolerance` is the VERIFY budget (the envelope law's),
            // stated here so the field's double life is on record:
            // the kernel chords by its own arc-fit tolerance.
            let _ = tolerance;
            // #2848: the ladder cannot keep to picked faces yet - a
            // face selection refuses by name, never cut as the model.
            if let Some(picks) = rotary_picks.take() {
                picks?;
            }
            // #2772 parts 1-2: a stated rotation axis first - the op's
            // own direction, else the machine's stated rotary lines,
            // each anchored through the work offset origin and judged
            // against the model's faces (`axis_stated::judged_any`);
            // nothing stated keeps today's free fit.
            let lines = crate::rotary_stated::lines_of(
                crate::rotary_stated::op_stated(&params),
                machine_rotaries.as_ref().map(|(_, r)| r.as_slice()),
                wcs_origin,
            )
            .transpose()
            .map_err(|e| GenError::Invalid(format!("Rotary Offset: {e}")))?;
            let ax = match &lines {
                Some(ls) => crate::multiaxis::axis_stated::judged_any(&material.facets, ls)?,
                None => crate::multiaxis::axis::fit(&material.facets)?,
            };
            // #4687: on a laid bar only a Fixed height names a station.
            if let OpParams::RotaryOffset { top_z, bottom_z, .. } = &params {
                (pp.top_z, pp.bottom_z) = super::rotary_window::laid_stations(ax.dir.z, (top_z, pp.top_z), (bottom_z, pp.bottom_z));
            }
            // M13.5 B: the machine's letter for the line the ladder
            // wraps about, or the refusal by name.
            let spindle_c = super::rotary_gate::letter_gate(machine_rotaries.as_ref(), lines.as_ref().map(|_| &ax), &material.facets, "Rotary Offset")?;
            // M13.8: the ladder peels from the setup STOCK's outer
            // radius about the axis (the part's skin when no
            // separate stock is set, or when the stock sits inside it).
            let path = crate::multiaxis::rotary_offset_stated(
                &material.facets,
                stock_facets.as_deref(),
                ax,
                &pp,
                &axis,
                radial.into(),
            )?;
            // Issue #33: on the spindle's C the path states its angle,
            // split to the verify budget so the machine's C-linear
            // motion is the chord the laws judge.
            let path = super::rotary_gate::stamp_spindle_c(path, spindle_c, (machine_rotaries.as_ref(), super::rotary_gate::Unwind::NoProof), *tolerance, "Rotary Offset")?;
            // #3096: the first rapid from the turret's index position onto the station.
            if let Some(ax) = spindle_c.filter(|_| super::rotary_traverse::answers(machine_kind, lathe_tool, &params, true)) {
                let work = super::rotary_traverse::Work { part: &material.facets, part_solid, kept: &keep_parts, neighbours: &neighbour_parts, stock: stock_facets.as_deref(), stock_aabb, turning: &workholding.0, fixed: &workholding.1, excess: material.excess };
                super::rotary_traverse::judge_about(&path, "Rotary Offset", &ax, &tool, &work)?;
            }
            // M11.3 owed (2): the wrap-space entry guard judged the
            // ladder before the wrap posed it; the law judges the FINAL
            // posed path. Solid is the true bar (#16): the stock
            // revolved about the same fitted axis, so a move in the air
            // outside its radius is clean and one into it is judged.
            super::plunge_solid::audit_bar(
                "Rotary Offset", tool.center_cutting, &material.facets, stock_facets.as_deref(), &path, d * 0.5, &ax,
            )?;
            (region, path)
        }
        // M5.1 stage E3: the stamped ladder. The positions are the
        // pocket's - so is this whole arm, down to the re-machining
        // mask and the Empty remap - with the stamp's pose law
        // written over the finished path and the ball-nose gate the
        // tangency search needs (the stamp reads contact off a
        // sphere; a flat end's flank is a cylinder the law does not
        // own). No rest pass, no feed modulation: the stamp has
        // never been shown to commute with either, and silence
        // about a flag is a lie waiting to be filed (RECOMMENDED).
        OpParams::MultiAxisRough {
            stepover,
            stock_to_leave,
            stepdown,
            feed,
            plunge_feed,
            climb,
            strategy,
            entry,
            helix_radius,
            optimal_load,
            tolerance,
            lead_deg,
            lag_deg,
            max_tilt_deg,
            shank_avoid,
            ..
        } => {
            if tool.kind != crate::tools::ToolKind::BallNose {
                return Err(GenError::Invalid(format!(
                    "Multi-Axis Rough needs a ball-nose tool, '{}' is a {}",
                    tool_name, tool.kind
                )));
            }
            // #1749: the same footprint as the 3D Pocket - one ladder.
            let source_built = picked_region.is_none();
            let region = region_for_job(
                    &mut picked_region,
                    &mut section_z,
                    &src,
                    &params,
                m_gen,
                frame.as_ref(),
            )?;
            // #1950: Multi-Axis Rough keeps the old band (an open choice).
            let (region, beside) = super::open_side::open_footprint(region, source_built, frame.is_some(), &src, &neighbour_parts, stock_region.as_ref(), d * 0.5, false, 0.0)?;
            let pp = Pocket3DParams {
                links: lk,
                tool_diameter: d,
                stepover: *stepover,
                stock_to_leave: *stock_to_leave,
                clearance_z: hl.clearance,
                top_z: req_z(hl.top, "Top of Part Z")?,
                bottom_z: req_z(hl.bottom, "Bottom of Part Z")?,
                stepdown: *stepdown,
                feed: *feed,
                plunge_feed: *plunge_feed,
                climb: *climb,
                strategy: *strategy,
                retract_z: hl.retract,
                entry: *entry,
                helix_radius: *helix_radius,
                optimal_load: *optimal_load,
                pass_start: crate::machining2d::PassStart::Auto,
            };
            let axis = crate::multiaxis::AxisControl {
                lead_deg: *lead_deg,
                lag_deg: *lag_deg,
                max_tilt_deg: Some(*max_tilt_deg),
            };
            let _ = tolerance;
            let prior = prior
                .take()
                .ok_or_else(|| unreached("re-machining mask"))??;
            let mask_cols = prior.grid.as_ref().map(crate::stock_sim::Columns::of_grid);
            let mask = mask_cols.as_ref();
            // Same opt-in law as the twins' arm above: off, the ladder
            // stamps exactly as stage E3 shipped it.
            let shank = (*shank_avoid).then(|| shank_of(&tool));
            let path = match crate::multiaxis::multiaxis_rough_prev(
                &material.facets,
                &region,
                &pp,
                &axis,
                mask,
                shank.as_ref(),
            ) {
                Ok(path) => super::open_side::uncut_beside(path, beside)?, // #6124
                // The pocket arm's Empty remap, verbatim: with a mask
                // the truer sentence names the program, not the model.
                Err(e) => return Err(machining3d::masked_empty(e, mask.is_some())),
            };
            // M11.3 owed (2): the pocket's own entry guard judged the
            // ladder before the stamp posed it; the law judges the
            // FINAL posed path along each move's axis.
            super::plunge_solid::audit_posed(
                "Multi-Axis Rough", tool.center_cutting, stock_facets.as_deref(), m_gen, frame.as_ref(), &path, d * 0.5,
            )?;
            (region, path)
        }
        // M5.1 tail, stage I: flowline finishing. The pass is the
        // parallel's law run on lines that TURN - the direction read
        // off the model's own least-curving field, with the fallback
        // law degrading plain ground to straight raster passes so
        // flat interiors are never left uncut. The pose is stage C's
        // lean law with stage F's dodge, and the numbers are the
        // twins', field for field.
        OpParams::Flow5D {
            tolerance,
            chord_tolerance,
            stepover,
            feed,
            plunge_feed,
            climb,
            lead_deg,
            lag_deg,
            max_tilt_deg,
            shank_avoid,
            ..
        } => {
            if tool.kind != crate::tools::ToolKind::BallNose {
                return Err(GenError::Invalid(format!(
                    "5-Axis Flow needs a ball-nose tool, '{}' is a {}",
                    tool_name, tool.kind
                )));
            }
            let region = region_for_job(
                    &mut picked_region,
                    &mut section_z,
                    &src,
                    &params,
                m_gen,
                frame.as_ref(),
            )?;
            let fp = Finish3DParams {
                gap_link: finishing3d::GapLink::Jump,
                // The field replaces the pattern's choice of lines;
                // the geometry that remains is the raster's exactly.
                pattern: finishing3d::FinishPattern::Parallel,
                stepover: *stepover,
                tool_diameter: d,
                tolerance: *tolerance,
                chord_tolerance: *chord_tolerance,
                clearance_z: hl.clearance,
                retract_z: hl.retract,
                top_z: req_z(hl.top, "Top of Part Z")?,
                bottom_z: req_z(hl.bottom, "Bottom of Part Z")?,
                feed: *feed,
                plunge_feed: *plunge_feed,
                climb: *climb,
                ramp: false,
                min_step: None,
                ramp_angle: 45.0,
                entry_ramp: false,
                steep_stepover: None,
                pencil_reference: None,
                waterlines: true,
            };
            let axis = crate::multiaxis::AxisControl {
                lead_deg: *lead_deg,
                lag_deg: *lag_deg,
                max_tilt_deg: Some(*max_tilt_deg),
            };
            // Stage F's law again, opt-in: None stamps the flow lines
            // with the plain lean, as every v30 path regenerates.
            let shank = (*shank_avoid).then(|| shank_of(&tool));
            let run = |q: &Finish3DParams| crate::multiaxis::flow5d(&material.facets, q, &axis, shank.as_ref());
            let path = super::plunge_solid::guard_posed(
                "5-Axis Flow", tool.center_cutting, tool.kind == crate::tools::ToolKind::BallNose, stock_facets.as_deref(), m_gen, frame.as_ref(), &fp, run,
            )?;
            (region, path)
        }
        // The drive-curve contour (M5.1 J): the picked chains, in
        // world 3D, machined WHERE THEY STAND. No pattern is asked of
        // the model - the curve is the path - so there is no stepover
        // to derive, no ladder to author, and the tolerance is not
        // even read here: it belongs to the verify pass below, the
        // envelope budget. The facets are the union `material_of`
        // collected from the selected entities, whole: the ball rests
        // on the model while the chain tells it where to go.
        OpParams::MultiAxisContour {
            feed,
            plunge_feed,
            climb,
            lead_deg,
            lag_deg,
            max_tilt_deg,
            shank_avoid,
            ..
        } => {
            if tool.kind != crate::tools::ToolKind::BallNose {
                return Err(GenError::Invalid(format!(
                    "Multi-Axis Contour needs a ball-nose tool, '{}' is a {}",
                    tool_name, tool.kind
                )));
            }
            let region = region_for_job(
                    &mut picked_region,
                    &mut section_z,
                    &src,
                    &params,
                m_gen,
                frame.as_ref(),
            )?;
            let top = req_z(hl.top, "Top of Part Z")?;
            let bottom = req_z(hl.bottom, "Bottom of Part Z")?;
            let chains = drive_chains
                .take()
                .ok_or_else(|| unreached("drive chains"))??;
            // The window applies to the curve itself: a picked chain
            // standing outside the operation's top/bottom is a
            // disagreement between the pick and the heights that no
            // pose can fix - refused by vertex, never quietly
            // clipped (the Prime Directive's kind of wrong).
            for (ci, ch) in chains.iter().enumerate() {
                if let Some(v) = ch
                    .iter()
                    .find(|v| v.z < bottom - Z_TOL || v.z > top + Z_TOL)
                {
                    return Err(GenError::Invalid(format!(
                        "picked chain {} stands at z {:.3}, outside the window [{:.3}, {:.3}] - widen Top/Bottom of Part Z or re-pick",
                        ci + 1,
                        v.z,
                        bottom,
                        top
                    )));
                }
            }
            let cp = crate::multiaxis::CurveParams {
                tool_diameter: d,
                clearance_z: hl.clearance,
                retract_z: hl.retract,
                feed: *feed,
                plunge_feed: *plunge_feed,
                climb: *climb,
            };
            let axis = crate::multiaxis::AxisControl {
                lead_deg: *lead_deg,
                lag_deg: *lag_deg,
                max_tilt_deg: Some(*max_tilt_deg),
            };
            let shank = (*shank_avoid).then(|| shank_of(&tool));
            let path = crate::multiaxis::contour_curve(
                &chains,
                &material.facets,
                &cp,
                &axis,
                shank.as_ref(),
            )?;
            super::plunge_solid::audit_posed(
                "Multi-Axis Contour", tool.center_cutting, stock_facets.as_deref(), m_gen, frame.as_ref(), &path, d * 0.5,
            )?;
            (region, path)
        }
        // The rotary flow band (#2826, the second slice of #2804):
        // the picked helical guide chains, unwrapped about the STATED
        // axis (the op's own, else the machine's rotary line, else the
        // twins' free fit - #2772's law, judged against the faces
        // either way), machined where they stand by flow passes the
        // kernel blends between each adjacent pair. No window clips
        // the chains: a 360-degree helical band is the kind's own
        // case, and the heights read as BALL-CENTER RADII about the
        // axis - never as world Z - so the clearance and retract
        // cylinders carry the links, and the kernel's radial guard
        // refuses a number that does not clear the work (#2774's
        // alignment: the offset sits on the rotary centreline, so a
        // stock-top reference reads its radius above the stock's own
        // max radius).
        OpParams::RotaryFlow {
            tolerance,
            stepover,
            feed,
            plunge_feed,
            climb,
            link_style,
            lateral_shift,
            lead_deg,
            lag_deg,
            max_tilt_deg,
            ..
        } => {
            if tool.kind != crate::tools::ToolKind::BallNose {
                return Err(GenError::Invalid(format!(
                    "Rotary Flow needs a ball-nose tool, '{}' is a {}",
                    tool_name, tool.kind
                )));
            }
            let region = region_for_job(
                    &mut picked_region,
                    &mut section_z,
                    &src,
                    &params,
                m_gen,
                frame.as_ref(),
            )?;
            let chains = drive_chains
                .take()
                .ok_or_else(|| unreached("drive chains"))??;
            // #2772 parts 1-2: a stated rotation axis first - the op's
            // own direction, else the machine's stated rotary lines,
            // each anchored through the work offset origin. The Rotary
            // Flow kind judges through the SCOPED law
            // (`axis_stated::judged_any_scoped`): the conflict
            // detector, not the whole-model revolution gate - this
            // kind's band contact is the radial ball drop, proved
            // against every facet by the swept-ball guard, so a
            // freeform with a stated axis (the screw rotor) is
            // accepted, a miter end or a D-flat is set aside the way
            // the lathe fit learned, and a revolve placed off the
            // stated line still refuses by name. Nothing stated keeps
            // the twins' free fit, whose own refusal names a model
            // that says nothing of turning.
            let lines = crate::rotary_stated::lines_of(
                crate::rotary_stated::op_stated(&params),
                machine_rotaries.as_ref().map(|(_, r)| r.as_slice()),
                wcs_origin,
            )
            .transpose()
            .map_err(|e| GenError::Invalid(format!("Rotary Flow: {e}")))?;
            // #6037: the shift's side (`axis x radial`) follows the
            // axis direction, and only a stated axis states one - a
            // fitted axis has no front, so a shift on it is refused.
            if *lateral_shift != 0.0 && lines.is_none() {
                return Err(GenError::Invalid(
                    "Rotary Flow: a lateral shift needs a stated rotation axis (the operation's \
                     own, or the machine's rotary) - a fitted axis states no front or back; state \
                     the axis, or set the lateral shift to 0"
                        .into(),
                ));
            }
            let ax = match &lines {
                Some(ls) => crate::multiaxis::axis_stated::judged_any_scoped(&material.facets, ls)?,
                None => crate::multiaxis::axis::fit(&material.facets)?,
            };
            // #6076: the sides' notes, closure and pose-safe walk (`side_chains::prepare`).
            let (chains, side_notes) = super::side_chains::prepare(chains, &ax, d * 0.5);
            let axis = crate::multiaxis::AxisControl {
                lead_deg: *lead_deg,
                lag_deg: *lag_deg,
                max_tilt_deg: Some(*max_tilt_deg),
            };
            let fp = crate::multiaxis::RotaryFlowParams {
                tool: &tool,
                stepover: *stepover,
                tolerance: *tolerance,
                clearance: hl.clearance,
                retract: hl.retract,
                feed: *feed,
                plunge_feed: *plunge_feed,
                climb: *climb,
                link_style: *link_style,
                lateral_shift: *lateral_shift,
                // #6762: the operation's lead field lands with its plumbing.
                pass_lead: crate::multiaxis::RotaryLead::None,
            };
            // M13.5 B: the letter is the machine's. The line the
            // kernel will turn the part about - stated (#2772) or
            // fitted - must be a rotary the mounted machine states
            // (A/B on a table, or the spindle's C - issue #33).
            let spindle_c = super::rotary_gate::letter_gate(machine_rotaries.as_ref(), lines.as_ref().map(|_| &ax), &material.facets, "Rotary Flow")?;
            // #5084, decision 3: a spiral link keeps the tool in the
            // cut a whole band, and the C unwind law rewinds only at
            // clear retract links (cl::unwind_c) - a limited C travel
            // cannot hold the continuous wind. Refused by name before
            // a move is planned; the Lift link style is the way back.
            // #5584: the lap+link spiral held the same law.
            if matches!(
                *link_style,
                crate::multiaxis::RotaryLinkStyle::Spiral
                    | crate::multiaxis::RotaryLinkStyle::SpiralLap
            ) && spindle_c.is_some()
                && let Some((c_lo, c_hi)) = super::rotary_gate::c_travel(machine_rotaries.as_ref())
            {
                let model = machine_rotaries.as_ref().map_or("this machine", |m| m.0.as_str());
                return Err(GenError::Invalid(format!(
                    "Rotary Flow: the spiral link keeps the tool in the cut a whole band with no \
                     retract link to unwind the C at; {model}'s C travel {c_lo:.3}..{c_hi:.3} deg is \
                     limited and cannot hold the continuous wind - use the Lift link style, or a \
                     machine whose C turns without limit"
                )));
            }
            let mut path = crate::multiaxis::rotary_flow(&chains, &material.facets, &ax, &fp, &axis)?;
            path.notes.extend(side_notes); // #6076: the sides and their closure, after the kernel's
            super::plunge_solid::audit_posed(
                "Rotary Flow", tool.center_cutting, stock_facets.as_deref(), m_gen, frame.as_ref(), &path, d * 0.5,
            )?;
            // Issue #33: on the spindle's C the path states its angle.
            // #2828: the unwind law is proven on this kind's band links
            // end to end - they rest ON the retract cylinder, never
            // over an axial plane - so the band unwinds by whole turns
            // at its radial retract links, the rewinds riding as orbit
            // rapids the verifier and the post both judge.
            let path = super::rotary_gate::stamp_spindle_c(path, spindle_c, (machine_rotaries.as_ref(), super::rotary_gate::Unwind::Radial), *tolerance, "Rotary Flow")?;
            // #3096: the first rapid from the turret's index position onto the station.
            if let Some(ax) = spindle_c.filter(|_| super::rotary_traverse::answers(machine_kind, lathe_tool, &params, true)) {
                let work = super::rotary_traverse::Work { part: &material.facets, part_solid, kept: &keep_parts, neighbours: &neighbour_parts, stock: stock_facets.as_deref(), stock_aabb, turning: &workholding.0, fixed: &workholding.1, excess: material.excess };
                super::rotary_traverse::judge_about(&path, "Rotary Flow", &ax, &tool, &work)?;
            }
            (region, path)
        }
        // #6462: the guided passes (`rotary_guided_arm`), gated as the
        // flow band is.
        OpParams::RotaryGuided { .. } => {
            let region = region_for_job(&mut picked_region, &mut section_z, &src, &params, m_gen, frame.as_ref())?;
            let chains = drive_chains.take().ok_or_else(|| unreached("drive chains"))??;
            let work = super::rotary_traverse::Work { part: &material.facets, part_solid, kept: &keep_parts, neighbours: &neighbour_parts, stock: stock_facets.as_deref(), stock_aabb, turning: &workholding.0, fixed: &workholding.1, excess: material.excess };
            let cx = super::rotary_guided_arm::Ctx {
                tool: &tool,
                tool_name: &tool_name,
                facets: &material.facets,
                stock: stock_facets.as_deref(),
                material: m_gen,
                frame: frame.as_ref(),
                machine: machine_rotaries.as_ref(),
                machine_kind,
                lathe_tool,
                wcs_origin,
                clearance: hl.clearance,
                retract: hl.retract,
                work: &work,
            };
            (region, super::rotary_guided_arm::generate(&params, chains, &cx)?)
        }
        OpParams::Slot {
            a,
            b,
            width,
            stock_to_leave,
            stepdown,
            stepover,
            feed,
            plunge_feed,
            climb,
            entry,
            helix_radius, blend_turns, blend_radius,
            extend_start,
            extend_end,
            floor_radius,
            picks,
            ..
        } => {
            // #1504: picks bound the room the slot may cut in - a slot
            // too wide, too long or placed past them is refused by name,
            // never cut across the wall. The room judges the AUTHORED
            // slot: an end extension (#1731) runs past the picks by the
            // user's choice, and the gouge laws judge where it goes.
            // #2912: a curved DXF centerline is followed, at the typed width.
            let mut curve = None;
            if let Some(room) = slot_bound.take() {
                let room = room?;
                room.judge(*a, *b, *width)?;
                curve = room.center_path().cloned();
            }
            if curve.is_some() {
                super::slot_sketch_path::refuse_straight_only(&params, lk.approach.predrilled)?;
            }
            let (ea, eb) = machining2d::slot_extended_ends(*a, *b, *extend_start, *extend_end)?;
            let sp = SlotParams {
                    links: lk,
                    tool_diameter: d,
                    entry: *entry,
                    helix_radius: *helix_radius, blend_turns: *blend_turns, blend_radius: *blend_radius,
                    width: *width,
                    stock_to_leave: *stock_to_leave,
                    clearance_z: hl.clearance,
                    retract_z: hl.retract,
                    top_z: req_z(hl.top, "Top of Part Z")?,
                    bottom_z: req_z(hl.bottom, "Bottom of Part Z")?,
                    stepdown: *stepdown,
                    stepover: *stepover,
                    feed: *feed,
                    plunge_feed: *plunge_feed,
                    climb: *climb,
            };
            // #3325: a start or exit pick chooses which end the pass
            // starts on; without a pick the ends come back as they are.
            let (ea, eb) = machining2d::slot_picked_ends(ea, eb, &sp, picks)?;
            // #4741: a flat floor takes a flat tool; a round floor, a ball that fits it.
            if let Some(why) = super::slot_floor::refusal(&tool_name, &tool, Some(*width), *floor_radius) {
                return Err(GenError::Invalid(why));
            }
            // #1449: the holes the program ahead proves open, when asked;
            // the round floor's centre-line rows keep their own entry.
            let (holes, mut hole_notes) = if lk.approach.predrilled {
                super::predrilled_entry::proved_holes(&drills_ahead, d * 0.5, verify_prior.get(), frame.is_some())
            } else {
                (Vec::new(), Vec::new())
            };
            let mut path = if let Some(c) = &curve {
                super::slot_sketch_path::cut(c, *a, &sp)?
            } else if *floor_radius > 0.0 {
                if lk.approach.predrilled {
                    hole_notes.push(super::predrilled_entry::ROUND_FLOOR_NOTE.to_string());
                }
                machining2d::slot_round(ea, eb, &sp, *floor_radius)?
            } else {
                machining2d::slot_drilled(ea, eb, &sp, &holes)?
            };
            super::predrilled_entry::say(&mut path, hole_notes);
            let region = region_for_job(
                    &mut picked_region,
                    &mut section_z,
                    &src,
                    &params,
                m_gen,
                frame.as_ref(),
            )?;
            // #2912: the machine area of a curved slot is its swept walk.
            let region = match &curve {
                Some(c) => super::slot_sketch_path::area(c, *width)?,
                None => region,
            };
            (region, path)
        }
        // #1444: the undercut's Z moves stand at its entry station only.
        OpParams::SlotUndercut(op) => {
            let path = super::slot_undercut_op::generate(op, &tool_name, &tool, &hl, &cutter)?;
            let region = region_for_job(
                &mut picked_region,
                &mut section_z,
                &src,
                &params,
                m_gen,
                frame.as_ref(),
            )?;
            (region, path)
        }
        OpParams::TrochoidalSlot { a, b, width, picks, .. } => {
            let tp = super::trochoid_op::trochoid_params(
                &params,
                d,
                hl.clearance,
                hl.retract,
                req_z(hl.top, "Top of Part Z")?,
                req_z(hl.bottom, "Bottom of Part Z")?,
                lk.approach.stock_top,
            )?;
            let region = region_for_job(
                    &mut picked_region,
                    &mut section_z,
                    &src,
                    &params,
                m_gen,
                frame.as_ref(),
            )?;
            // #1503: with a selection picked, the slot must fit inside
            // it - refused by name, never cut across a wall into the
            // model and reported OK.
            // #1868: sketch picks are judged by their slot room instead.
            let mut curve = None;
            if let Some(room) = slot_bound.take() {
                let room = room?;
                room.judge(*a, *b, *width)?;
                curve = room.center_path().cloned();
            } else if matches!(src, SrcRef::Selection(_)) {
                super::slot_fit::refuse_unfit_slot(params.kind().info().label, *a, *b, *width, &region)?;
            }
            if curve.is_some() {
                super::slot_sketch_path::refuse_straight_only(&params, false)?;
            }
            // Judge reach and report pick coordinates in the authored frame.
            // The resulting direction then orders the generation-frame ends.
            let (pick_a, pick_b, picks) = match yaw_ctx.as_ref().map(|(_, saved)| &saved.params) {
                Some(OpParams::TrochoidalSlot { a, b, picks, .. }) => (*a, *b, picks),
                _ => (*a, *b, picks),
            };
            let starts_at_a = machining2d::trochoidal_slot_starts_at_a(pick_a, pick_b, &tp, picks)?;
            if !picks.is_empty() && !tool.center_cutting {
                return Err(GenError::Invalid(format!(
                    "{} - the Trochoidal Slot's picked entry needs a centre-cutting tool for its bore",
                    camcraft_motion::approach::CENTER_CUT_REFUSAL
                )));
            }
            // #2912: a curved DXF centerline is the chain, from the end
            // the slot starts at; its swept walk is the machine area.
            let (path, region) = match &curve {
                Some(c) => {
                    let walk = super::slot_sketch_path::from_end(c, if starts_at_a { *a } else { *b });
                    (machining2d::trochoidal_slot(&walk.sample(machining2d::SLOT_PATH_SAG), &tp)?, super::slot_sketch_path::area(c, *width)?)
                }
                None => {
                    let chain = if starts_at_a { [*a, *b] } else { [*b, *a] };
                    (machining2d::trochoidal_slot(&chain, &tp)?, region)
                }
            };
            (region, path)
        }
        // The engrave twin (M2.4 B) shares the trace's machinery: the
        // same zero-width-kerf ride and the same no-entry-knob theorem.
        // Only the registry's name for the pick differs (text on a face,
        // not a boundary line). A V-bit cuts wider than the kerf's claim;
        // that tooling question is M10.1's.
        // #1869: a sketch pick rides its own analytic strokes.
        // #6509: an edge-follow Trace rides its picked 3D chains with a
        // control point; this slice refuses what it does not take yet.
        OpParams::Trace { stepdown, feed, plunge_feed, climb, picks, edge: Some(e), .. } => {
            let avoid = avoid_spec.as_ref().is_some_and(|s| !s.is_empty());
            if let Some(why) = edge_trace_op::refusal(frame.is_some(), sketch_mark.is_some(), !picks.is_empty(), avoid) {
                return Err(GenError::Invalid(why.into()));
            }
            let chains = drive_chains.take().ok_or_else(|| unreached("edge-follow chains"))??;
            let n = edge_trace_op::TraceNumbers { stepdown: *stepdown, feed: *feed, plunge_feed: *plunge_feed, climb: *climb };
            (Region::empty(), edge_trace_op::plan(&chains, e, &hl, &lk, &n)?)
        }
        OpParams::Trace { stepdown, feed, plunge_feed, climb, picks, .. }
        | OpParams::Engrave { stepdown, feed, plunge_feed, climb, picks, .. } => {
            let trace = TraceParams {
                clearance_z: hl.clearance,
                retract_z: hl.retract,
                top_z: req_z(hl.top, "Top of Part Z")?,
                bottom_z: req_z(hl.bottom, "Bottom of Part Z")?,
                stepdown: *stepdown,
                feed: *feed,
                plunge_feed: *plunge_feed,
                climb: *climb,
                stock_top: lk.approach.stock_top,
            };
            if let Some(strokes) = &sketch_mark {
                // #3325: a pick re-seats a closed loop; a sketch stroke is
                // not one, so the pick is refused by name, never dropped.
                if !picks.is_empty() {
                    let kind = params.kind().info().label;
                    return Err(GenError::Invalid(format!(
                        "{kind}: a start or exit point is not taken on a sketch pick yet - its strokes are cut in their drawn order; clear the point on this operation"
                    )));
                }
                // #1869 with #3349: the strokes are not loops, so no
                // keep-out is planned into them. A "Do not touch" spec
                // judges them after fixture routing (`protect_path`).
                (Region::empty(), strokes.trace(&trace, lk)?)
            } else {
                let region = region_for_job(&mut picked_region, &mut section_z, &src, &params, m_gen, frame.as_ref())?;
                // #3349: Engrave plans each level clear of "Do not touch".
                // #3325: Trace/Engrave loops without keep-out route through
                // `trace_picked` (1.5x tool diameter reach); keep-out Engrave
                // refuses a pick by name until `trace_avoid` supports picks.
                let path = match (&avoid_spec, &params) {
                    (Some(spec), OpParams::Engrave { .. }) if !spec.is_empty() => {
                        if !picks.is_empty() {
                            return Err(GenError::Invalid(
                                "Engrave: a start or exit point is not taken with 'Do not touch' yet - clear the point or the keep-out".into(),
                            ));
                        }
                        machining2d::trace_avoid(&region, &trace, spec)?
                    }
                    _ => machining2d::trace_picked(&region, &trace, picks, d * 1.5)?,
                };
                (region, path)
            }
        }
        // V-carve (#1443): the picked closed region, carved by the
        // cone to the depth its width allows. The tool doors stand in
        // `vcarve_op`, where the Tool is visible.
        OpParams::VCarve { .. } => {
            let region = region_for_job(&mut picked_region, &mut section_z, &src, &params, m_gen, frame.as_ref())?;
            let path = super::vcarve_op::carve(&region, &tool, &tool_name, &hl, &params)?;
            (region, path)
        }
        // The 2D chamfer (M2.4 B): a cone ride on the picked edge.
        // The congruence doors live HERE, where the Tool is visible:
        // the kernel states the law on the face alone. The tool must
        // be a chamfer mill whose cone is the supplement of the
        // authored angle (a 45-degree chamfer takes the shop's
        // 90-degree tool), and its cone must reach the selected band's
        // outer radius. The ideal cone has to stand
        // `(minimum_cone_radius + width) * tan(angle)` above its virtual
        // tip. `side` names the air side for loops and open runs.
        OpParams::Chamfer2D {
            width,
            angle_deg,
            minimum_cone_radius,
            tolerance,
            feed,
            plunge_feed,
            climb,
            side,
            picks,
            ..
        } => {
            if !matches!(tool.kind, crate::tools::ToolKind::Taper | crate::tools::ToolKind::SpotDrill) {
                return Err(GenError::Invalid(format!(
                    "2D Chamfer rides its face on a cone - it needs a chamfer mill or a spot drill, '{}' is a {}",
                    tool_name, tool.kind
                )));
            }
            let want = 180.0 - 2.0 * angle_deg;
            if (tool.tip_angle - want).abs() > 1e-6 {
                return Err(GenError::Invalid(format!(
                    "a {angle_deg}-degree chamfer takes a {want:.0}-degree cone; '{}' has {} degrees",
                    tool_name, tool.tip_angle
                )));
            }
            let outer_radius = minimum_cone_radius + width;
            if tool.diameter * 0.5 < outer_radius - 1e-9 {
                if *minimum_cone_radius == 0.0 {
                    return Err(GenError::Invalid(format!(
                        "a {width} mm chamfer reaches {} mm from the wall; '{}' is only {} mm across",
                        width, tool_name, tool.diameter
                    )));
                }
                return Err(GenError::Invalid(format!(
                    "a {width} mm chamfer with a {minimum_cone_radius} mm tip offset reaches \
                     {outer_radius} mm from the cone axis; '{}' has only {} mm of tool radius",
                    tool_name,
                    tool.diameter * 0.5
                )));
            }
            let reach = outer_radius * angle_deg.to_radians().tan();
            if tool.flute_len < reach - 1e-9 {
                // The depth is DERIVED, and a derived float must not
                // reach the user as its bits: tan(45 degrees) is
                // 0.9999999999999999, and a refusal that quotes
                // "3.9999999999999996 mm" reads as a bug, not a law.
                // A tenth is the shop's reading precision.
                if *minimum_cone_radius == 0.0 {
                    return Err(GenError::Invalid(format!(
                        "the cone of '{}' is {} mm of flute, short of the {:.1} mm depth this face stands at",
                        tool_name, tool.flute_len, reach
                    )));
                }
                return Err(GenError::Invalid(format!(
                    "the cone of '{}' is {} mm of flute, short of the {:.1} mm cone reach \
                     for a {minimum_cone_radius} mm tip offset plus a {width} mm chamfer",
                    tool_name, tool.flute_len, reach
                )));
            }
            let cp = ChamferParams {
                width: *width,
                angle_deg: *angle_deg,
                minimum_cone_radius: *minimum_cone_radius,
                clearance_z: hl.clearance,
                retract_z: hl.retract,
                top_z: req_z(hl.top, "Top of Part Z")?,
                feed: *feed,
                plunge_feed: *plunge_feed,
                climb: *climb,
                // #1555: which side of closed picked loops the material
                // stands on - the travel climb follows from it. Open
                // chains read their actual wall side in the motion arm.
                inside: *side == Side::Inside,
            };
            match &src {
                _ if sketch_contour.is_some() => {
                    if !picks.is_empty() {
                        return Err(GenError::Invalid(
                            "2D Chamfer: start and exit points require closed model boundaries; clear them to cut a sketch".into(),
                        ));
                    }
                    let plan = sketch_contour.take()
                        .ok_or_else(|| unreached("chamfer sketch geometry"))??;
                    super::chamfer_sketch::generate_plan(plan, &cp, *tolerance, area.take())?
                }
                SrcRef::Selection(_) => {
                    let (loops, runs, auto) = contour_sel
                        .take()
                        .ok_or_else(|| unreached("chamfer selection geometry"))??;
                    // #6382: Auto on picked rings takes the level law's side.
                    let cp_rings = ChamferParams { inside: super::contour_auto_pick::chamfer_rings_inside(*side, auto, !loops.is_empty())?, ..cp };
                    if !picks.is_empty() && !runs.is_empty() {
                        return Err(GenError::Invalid(
                            "2D Chamfer: start and exit points require closed model boundaries; the selection contains an open edge run".into(),
                        ));
                    }
                    if loops.is_empty() && runs.is_empty() {
                        return Err(GenError::Empty(
                            "nothing in the selection bounds an area or an edge run".into(),
                        ));
                    }
                    let base = if loops.is_empty() {
                        Region::empty()
                    } else {
                        Region::new(loops)?
                    };
                    let region = if let Some(ctx) = area.take() {
                        apply_area_controls(base, Some(&ctx))?
                    } else {
                        base
                    };
                    let mut path = if region.is_empty() && picks.is_empty() {
                        Toolpath::new(Vec::new())
                    } else {
                        machining2d::chamfer_picked(&region, &cp_rings, *tolerance, picks, d * 1.5)?
                    };
                    if !runs.is_empty() {
                        let cut = |facets: &[Triangle],
                                   bodies: &[std::ops::Range<usize>],
                                   z: f64| match super::material::section(facets, bodies, z) {
                            Ok(r) => Ok(Some(r)),
                            Err(GenError::Empty(_)) => Ok(None),
                            Err(e) => Err(e),
                        };
                        let section_at = |z: f64| cut(&m_gen.facets, &m_gen.bodies, z);
                        // #4735: the tool's body above the top plane must
                        // clear the model - a run into a wall is refused.
                        // #5621: Top Z above a picked edge reads the wall under that edge.
                        let mut next = machining2d::chamfer_open_runs_on_edges(&runs, &chamfer_edge_z, &cp, &section_at, &m_gen.facets, tool.diameter * 0.5)
                            .map_err(|e| e.after_moves(&path.moves))?;
                        let notes = std::mem::take(&mut next.notes);
                        let breaks = std::mem::take(&mut next.breaks);
                        path = stitch(path, next);
                        path.breaks.extend(breaks);
                        for note in notes {
                            if !path.notes.contains(&note) {
                                path.notes.push(note);
                            }
                        }
                    }
                    if let Ok(top) = super::material::section(&m_gen.facets, &m_gen.bodies, cp.top_z)
                        && let Some(note) = machining2d::chamfer_partial_loop_note(&top, region.loops(), &runs)
                        && !path.notes.contains(&note)
                    {
                        path.notes.push(note);
                    }
                    (region, path)
                }
                _ => {
                    let region = region_for_job(
                            &mut picked_region,
                            &mut section_z,
                            &src,
                            &params,
                        m_gen,
                        frame.as_ref(),
                    )?;
                    let mut path = machining2d::chamfer_picked(&region, &cp, *tolerance, picks, d * 1.5)?;
                    if let Some(note) = super::chamfer_note::chamfer_ride_note(cp.top_z, &params, m_gen, frame.as_ref())
                        && !path.notes.contains(&note)
                    {
                        path.notes.push(note);
                    }
                    (region, path)
                }
            }
        }
        // Circular interpolation (M2.4 B): concentric rings about an
        // authored center - the pocket family's heights and doors
        // with the region authored like the slot's, and the kernel
        // needs no tool-kind gate: the rings are the disc law, and a
        // ball on them would just be the 3D finish's job (which
        // refuses non-balls at its own door).
        OpParams::Circular {
            center,
            radius,
            vault,
            pass_start,
            stepover,
            stock_to_leave,
            stepdown,
            feed,
            plunge_feed,
            climb,
            entry,
            helix_radius,
            ..
        } => {
            let region = region_for_job(
                    &mut picked_region,
                    &mut section_z,
                    &src,
                    &params,
                m_gen,
                frame.as_ref(),
            )?;
            // Picks author the circle (user report, 0.8.0): a picked
            // rim, round floor or holed face hands its own centre and
            // radius; the typed ones rule only without a selection.
            let (center, radius) = match &src {
                SrcRef::Selection(s) if !s.is_empty() => circle_of_region(&region, unit)?,
                _ => (*center, *radius),
            };
            let mut cp = CircularParams {
                    links: lk,
                    center,
                    radius,
                    vault: *vault,
                    pass_start: *pass_start,
                    bottom_z: req_z(hl.bottom, "Bottom of Part Z")?,
                    top_z: req_z(hl.top, "Top of Part Z")?,
                    tool_diameter: d,
                    stock_to_leave: *stock_to_leave,
                    stepover: *stepover,
                    stepdown: *stepdown,
                    clearance_z: hl.clearance,
                    retract_z: hl.retract,
                    feed: *feed,
                    plunge_feed: *plunge_feed,
                    climb: *climb,
                    entry: *entry,
                    helix_radius: *helix_radius,
            };
            let mut path = machining2d::circular(&region, &cp)?;
            if let Some(m) = carry_need!(&region, &path) {
                cp.links.approach.material_top = Some(m);
                lk = cp.links;
                path = machining2d::circular(&region, &cp)?;
            }
            (region, path)
        }
        OpParams::Drill {
            cycle,
            peck,
            dwell,
            feed,
            plunge_feed,
            holes,
            cross,
            break_through,
            break_through_from,
            ..
        } => {
            // #1557: the stated break-through drives the mill's Z holes;
            // the turret's axial and radial holes keep their own exit.
            if break_through.is_some() && (!cross.is_empty() || lathe_axial) {
                return Err(GenError::Invalid(
                    "a Break-through is a mill drill's setting - a lathe's axial and cross holes keep their own exit; clear it".into(),
                ));
            }
            // #3328: the picked first and last hole. A lathe's axial holes
            // share the spindle axis, so no XY pick names one of them.
            if lathe_axial && !params.path_picks().is_empty() {
                return Err(GenError::Invalid(format!(
                    "Drill: a start or exit point is not taken on a lathe's axial hole - {}; clear it on this operation",
                    super::pick_kinds::PICK_TURRET
                )));
            }
            let ordered = params.holes_in_pick_order(holes).map_err(GenError::Invalid)?;
            let holes = ordered.as_slice();
            // No region feeds the generator - the hole list is the
            // geometry - but the verify pass below needs one, and it is
            // built the same shared way as every other kind's.
            let region = region_for_job(
                    &mut picked_region,
                    &mut section_z,
                    &src,
                    &params,
                m_gen,
                frame.as_ref(),
            )?;
            // M5.2 F2: the radial branch. (Radial first, Z otherwise -
            // both arms end in the shared verify tail below.)
            let path = if !cross.is_empty() {
                // M5.2 F2: the radial branch. The Z laws above are the
                // mill's; these holes are plunged by live tooling from
                // a turret station, so three refusals come first - a
                // document that mixes the two lists (one program, two
                // stories about where the tool stands), a machine with
                // no turret to plunge them (a mill, a cutting table or
                // an EDM), and a bottom plane, which is a Z coordinate
                // no radial hole owns.
                // The heights ride as STANDOFFS: the bar's face is
                // curved, so no world plane says "clear of it" - the
                // kernel adds `stock_r` itself.
                if !holes.is_empty() {
                    return Err(GenError::Invalid(
                        "this op lists Z holes AND cross holes - drill either the mill's holes or the turret's, not both (M5.2 v1)".into(),
                    ));
                }
                if let Some(why) = super::cross_turret::cross_holes_need_a_turret(machine_kind) {
                    return Err(GenError::Invalid(why));
                }
                if hl.bottom.is_some() {
                    return Err(GenError::Invalid(
                        "a Bottom Z plane cannot drive radial holes - each cross hole's depth rides the hole itself (M5.2 v1)".into(),
                    ));
                }
                let top = req_z(hl.top, "Top of Part Z")?;
                // Issue #67: the lathe reads its bar as turned or
                // refuses it by name, and every standoff is measured
                // about the spindle the post programs - world Z
                // through the work offset - not the world origin.
                // #1635: off the stock, the parts it holds are the
                // turned work (the raw stock may be a box).
                if machine_kind == crate::machine::Kind::Lathe {
                    let turned = if part_solid || keep_parts.is_empty() { &material.facets } else { &keep_parts };
                    super::cross_spindle::lathe_reads(turned, wcs_origin)?;
                }
                let radial = drilling::CrossParams {
                    // The clearance/retract planes projected onto the
                    // plunge axis: their Z height above R is exactly
                    // the standoff the radial law wants (a curved
                    // face has no one plane - the kernel owns the
                    // stock_r part, measured about the spindle).
                    clearance_d: (hl.clearance - top).max(1.0),
                    r_d: (hl.clearance - top).max(1.0),
                    hop_d: hl.retract.map(|r| (r - top).max(0.0)),
                    bottom_d: None,
                    cycle: *cycle,
                    peck: *peck,
                    dwell: *dwell,
                    feed: *feed,
                    plunge_feed: *plunge_feed,
                    // Both measured about the spindle by the call below.
                    stock_r: 1.0,
                    stock_z_max: None,
                    tool: &tool,
                    holes: cross,
                    // #4757: the operation's break-through, as the mill kernel reads it.
                    through_clear: break_through.unwrap_or(drilling::THROUGH_CLEAR),
                    break_through_from: *break_through_from,
                };
                {
                    // #1635: off the stock, the chain is the one a part
                    // source drills in that stock - the setup's parts are
                    // the solid it measures and keeps, the source stock
                    // the raw material its mouths stand off. #1641: on a
                    // part source the setup's other parts are kept too.
                    let solids = if part_solid {
                        super::cross_spindle::Solids {
                            source: &material.facets,
                            stock: stock_facets.as_deref(),
                            kept: &material.facets,
                            neighbours: &neighbour_parts,
                        }
                    } else {
                        super::cross_spindle::Solids { source: &keep_parts, stock: Some(&material.facets), kept: &keep_parts, neighbours: &[] }
                    };
                    let t = super::cross_spindle::cross_drill(radial, solids, wcs_origin, &cutter, &tool_name, unit, material.excess)?;
                    // #3077: the first rapid from the turret's index position.
                    let own = if part_solid { "the part" } else { "the stock" };
                    let stock = stock_facets.as_deref().filter(|s| !s.is_empty());
                    let mut named: Vec<(&str, &[crate::geometry::Triangle])> = vec![(own, &material.facets[..]), ("a kept part", &keep_parts[..]), ("a neighbour part", &neighbour_parts[..])];
                    named.extend(stock.map(|s| ("the stock", s)));
                    let work = super::cross_traverse::LiveWork { solids: &named, stock_box: stock_aabb.filter(|_| stock.is_none()), turning: &workholding.0, fixed: &workholding.1, excess: material.excess };
                    super::cross_traverse::judge(&t, wcs_origin, &tool, &work)?;
                    t
                }
            } else {
                // M13.5 A: on a plain lathe the Drill kind is the
                // turret's axial hole - the doors refuse by name a
                // hole off the spindle axis, one past the bar's far
                // end, and a drill wider than the modeled bore,
                // before the mill's cycle kernel makes the chain.
                let tip_from = if lathe_axial {
                    drilling::BreakThroughFrom::Tip
                } else {
                    *break_through_from
                };
                if lathe_axial {
                    drilling::axial_doors(&material.facets, holes, d, hl.bottom, drilling::THROUGH_CLEAR)?;
                } else if part_solid {
                    // #6853: no part solid over a stored hole's mouth.
                    drilling::stored_holes_in_air(holes, &material.facets, &material.bodies)?;
                } else {
                    drilling::stored_holes_in_air(holes, &keep_parts, &keep_bodies)?;
                }
                let run = break_through.unwrap_or(drilling::THROUGH_CLEAR);
                // The tap cycle: stated, or Auto with a tap (`auto_kind`).
                let taps = matches!(cycle, drilling::CycleChoice::Tap | drilling::CycleChoice::FloatingTap)
                    || (*cycle == drilling::CycleChoice::Auto && tool.kind == crate::tools::ToolKind::Tap);
                let tip_run = if hl.bottom.is_none() && holes.iter().any(|h| h.through) {
                    drilling::through_tip_run(&tool, *cycle, run, tip_from)?
                } else {
                    0.0
                };
                // Spot stops at the entry dimple, regardless of a through floor.
                if hl.bottom.is_none() && !lathe_axial && !drilling::spots(*cycle, tool.kind) {
                    // #2528: the note names the field's run and the drill point apart.
                    broke = super::break_through::deepest(
                        holes.iter().filter(|h| h.through).map(|h| (h.xy, h.floor_z - tip_run)),
                        tip_run,
                    )
                    .map(|b| b.with_point(tip_run - run));
                }
                // #2443 review: Auto counts uncut stock over a mouth as
                // depth (the part, the raw stock, the program ahead).
                let tops = if *cycle == drilling::CycleChoice::Auto {
                    let stock = stock_facets.as_deref().unwrap_or(&[]);
                    super::drill_prior::material_tops(holes, &material.facets, stock, 0.5 * d, &mut verify_prior, lathe_axial)
                } else {
                    Vec::new()
                };
                drilling::drill(&drilling::CycleParams {
                    material_top: &tops,
                    through_clear: run,
                    break_through_from: tip_from,
                    clearance_z: hl.clearance,
                    r_z: req_z(hl.top, "Top of Part Z")?,
                    hop_z: hl.retract,
                    bottom_z: hl.bottom,
                    cycle: *cycle,
                    peck: *peck,
                    dwell: *dwell,
                    feed: *feed,
                    plunge_feed: *plunge_feed,
                    tool: &tool,
                    holes,
                })
                .and_then(|mut t| {
                    // Issue #84: flute reach and holder from the stock;
                    // #89: a raw-stock refusal is re-read against what
                    // the setup's earlier operations left standing.
                    let reach = |prior: Option<super::drill_prior::PriorRead<'_>>| {
                        super::drill_reach::axial_reach(
                            &t,
                            holes,
                            &material.facets,
                            stock_facets.as_deref(),
                            prior,
                            (&tool, cutter.body.as_ref()),
                            &tool_name,
                            unit,
                        )
                    };
                    let (r_tops, used_prior) = match reach(None) {
                        Ok(tops) => (tops, false),
                        Err(raw) => match verify_prior.get() {
                            Some(dex) => (reach(Some(super::drill_prior::PriorRead { dex, revolved: lathe_axial }))?, true),
                            None => return Err(raw),
                        },
                    };
                    // #5613: emit an advisory note when the R plane sits on a
                    // hole's material top with no approach gap (or tap run-in).
                    // If the raw stock triggered the note, credit earlier ops
                    // first so a faced stock does not warn falsely.
                    let note_tops = if !used_prior
                        && drilling::r_plane_on_top_note(&t.cycles, &r_tops, unit).is_some()
                    {
                        match verify_prior.get() {
                            Some(dex) => reach(Some(super::drill_prior::PriorRead { dex, revolved: lathe_axial }))?,
                            None => r_tops,
                        }
                    } else {
                        r_tops
                    };
                    if let Some(note) = drilling::r_plane_on_top_note(&t.cycles, &note_tops, unit) {
                        t.notes.push(note);
                    }
                    // #5180, #4990: a tap cuts only the thread form, a
                    // pilot nothing - each hole must be drilled ahead in the
                    // stock the program ahead leaves, or refused by name.
                    let stock = stock_facets.as_deref().or(matches!(src, SrcRef::Stock).then_some(&material.facets[..]));
                    super::bore_ahead::judge(holes, &t, &tool, taps, stock, &mut verify_prior, lathe_axial)?;
                    Ok(t)
                })?
            };
            (region, path)
        }
        // M2.4 C: standalone boring - circular interpolation, the
        // ride M1.6's Bore cycle declines to be. The per-hole entry
        // and floor are the model's (the drill's law); `bottom_z`
        // overrides every floor at once when authored. A hole no
        // wider than the cutter, and a counterbore fold, are the
        // kernel's refusals - named at its doors, not guessed past.
        OpParams::Bore {
            stock_to_leave,
            stepdown,
            feed,
            plunge_feed,
            climb,
            tolerance,
            holes,
            break_through,
            strategy,
            pass_start,
            entry: bore_entry,
            ..
        } => {
            // The command doors refuse it first (`named_refusal`); this is
            // the second check, for a project file or a caller that skipped them.
            if let Some(why) = OpParams::bore_entry_refusal(*bore_entry) {
                return Err(GenError::Invalid(why));
            }
            // #1557: the stated break-through, the drill's own by default.
            let run = break_through.unwrap_or(drilling::THROUGH_CLEAR);
            broke = super::break_through::deepest(
                holes.iter().filter(|h| h.through).map(|h| (h.xy, hl.bottom.unwrap_or(h.floor_z) - run)),
                run,
            );
            let region = region_for_job(
                    &mut picked_region,
                    &mut section_z,
                    &src,
                    &params,
                m_gen,
                frame.as_ref(),
            )?;
            // #3328: the picked first and last hole.
            let holes = params.holes_in_pick_order(holes).map_err(GenError::Invalid)?;
            // #3360: the shared ring order; Auto is the old ladder.
            let path = machining2d::bore_started(&machining2d::BoreParams {
                links: lk,
                holes: holes
                    .iter()
                    .map(|h| machining2d::BoreHole {
                        xy: h.xy,
                        radius: h.radius,
                        top_z: h.entry_z,
                        floor_z: hl.bottom.unwrap_or(h.floor_z),
                        through: h.through,
                        stepped: h.stepped,
                    })
                    .collect(),
                tool_diameter: d,
                // #1556: the corner sets the reach at a through floor.
                corner_radius: tool.corner_r,
                stock_to_leave: *stock_to_leave,
                stepdown: *stepdown,
                // The cycles' exit gift (#1557: the op's stated one).
                through_allowance: run,
                clearance_z: hl.clearance,
                retract_z: hl.retract,
                feed: *feed,
                plunge_feed: *plunge_feed,
                climb: *climb,
                tolerance: *tolerance,
                entry: *bore_entry,
                helix_radius: 1.0,
                // #2830: rings or one helix per hole.
                strategy: *strategy,
            }, *pass_start)?;
            (region, path)
        }
        // M2.4 C, #894: helical thread milling with a thread mill
        // (`thread_op`): the tool's form and the thread's pitch are
        // judged at the door, by name. Every move posted is plain
        // 3-axis interpolation (G2/G3 with Z) - no spindle sync.
        OpParams::Thread { holes, external, .. } => {
            let mut plan = super::thread_op::kernel_params(&tool, &params, &hl)?;
            // #3328: the picked first and last hole.
            plan.holes = params.holes_in_pick_order(&plan.holes).map_err(GenError::Invalid)?;
            // The crest law's wall: the tangency verdict reads the
            // furthest the teeth may reach. #1071: a hole's MAJOR circle,
            // grown from the model's own rim where that stands nearer;
            // #894 x #1205: only over a round wall - a polygon's flats
            // keep their rim, and the solid law's thread grant stands
            // down too. #985: a boss's MINOR circle, with no silhouette
            // beside it, and only over a round boss: a polygonal one (a
            // hex stud) is refused by name, since the crest law and the
            // neighbour law both take its wall for a circle and its
            // flats would be cut unjudged. `thread_round` stays true.
            let region = if *external {
                if let Some(why) = super::thread_boss::not_round(&m_gen.facets, &plan) {
                    return Err(GenError::Invalid(why));
                }
                super::thread_boss::crest_region(holes, plan.depth())?
            } else {
                let region = region_for_job(&mut picked_region, &mut section_z, &src, &params, m_gen, frame.as_ref())?;
                thread_round = super::thread_op::walls_round(&m_gen.facets, &plan);
                if thread_round { super::thread_rims::major_rims(region, holes, plan.depth())? } else { region }
            };
            let path = machining2d::thread_mill(&plan)?;
            // #1557: one pitch past an internal through hole unless stated.
            let run = plan.through_run.unwrap_or(plan.pitch);
            broke = super::break_through::deepest(plan.holes.iter().filter(|x| x.through).map(|x| (x.xy, x.floor_z - run)), run);
            // #992: the mill is not centre-cutting - each hole must be
            // open in the stock the program ahead leaves, or refused.
            // #985: beside a boss, the stock around it must be gone.
            // #1212: first, no rapid down to the R plane ends in stock.
            super::thread_r_plane::judge(&path, d * 0.5, verify_prior.get())?;
            if *external {
                super::thread_entry::judge_bosses(holes, &path, d * 0.5, verify_prior.get())?;
            } else {
                super::thread_entry::judge(holes, &path, d * 0.5, verify_prior.get())?;
            }
            (region, path)
        }
        // M5.2 stage A: the first turning kind. Which documents may
        // HOLD a Facing is the family door in CreateOperation; the
        // door in this arm is the TOOL - the kernel's no-gouge
        // construction IS the nose ball, so a mill cutter named
        // here is refused by name before a move is computed. The
        // facets are the world's (no tilt: the height laws below
        // already read the planes the axis fit walks).
        OpParams::Facing {
            stepdown,
            feed,
            plunge_feed,
            tolerance,
            ..
        } => {
            if tool.kind != crate::tools::ToolKind::Turning {
                return Err(GenError::Invalid(format!(
                    "Facing needs a turning insert, '{}' is a {}",
                    tool_name, tool.kind
                )));
            }
            let region = region_for_job(
                    &mut picked_region,
                    &mut section_z,
                    &src,
                    &params,
                m_gen,
                frame.as_ref(),
            )?;
            // `tolerance` is the VERIFY budget (the envelope law's,
            // as in RotaryOffset) - the kernel itself chords the
            // profile by that law's own tol/4 promise.
            // #122: the setup's stock rides along, so an allowance
            // above a part at its finished length is faced off.
            let path = crate::turning::facing(
                &material.facets,
                stock_facets.as_deref(),
                &crate::turning::FacingParams {
                    clearance_z: hl.clearance,
                    top_z: req_z(hl.top, "Top of Part Z")?,
                    facing_z: req_z(hl.bottom, "Facing Plane Z")?,
                    stepdown: *stepdown,
                    feed: *feed,
                    plunge_feed: *plunge_feed,
                    nose_radius: tool.nose_radius,
                },
            )?;
            // #3331: the user's start and exit picks, in the lathe (Z, X) plane.
            let law = crate::turning::PickLaw { kind: "Facing", nose: tool.nose_radius, leave: 0.0, tolerance: *tolerance };
            let path = crate::turning::with_picks(path, &material.facets, stock_facets.as_deref(), &params.path_picks(), &law)?;
            (region, path)
        }
        // M5.2 stage B: the profile kinds. The same tool door as
        // facing's - the no-gouge construction IS the nose ball
        // rolled along the silhouette's offset - and the same height
        // law: world Z planes read as stations on the fitted axis.
        // `tolerance` is NOT ignored here: the kernel chords the
        // silhouette and the ride at it (quarter budgets each), so
        // it shapes the path exactly as the verdict measures it.
        OpParams::ProfileRough {
            stepdown,
            stock_to_leave,
            feed,
            plunge_feed,
            tolerance,
            ..
        } => {
            if tool.kind != crate::tools::ToolKind::Turning {
                return Err(GenError::Invalid(format!(
                    "Profile Rough needs a turning insert, '{}' is a {}",
                    tool_name, tool.kind
                )));
            }
            let region = region_for_job(
                    &mut picked_region,
                    &mut section_z,
                    &src,
                    &params,
                m_gen,
                frame.as_ref(),
            )?;
            let path = crate::turning::profile_rough_in(
                &material.facets,
                &crate::turning::ProfileRoughParams {
                    clearance_z: hl.clearance,
                    top_z: req_z(hl.top, "Top of Part Z")?,
                    bottom_z: req_z(hl.bottom, "Bottom of Part Z")?,
                    stepdown: *stepdown,
                    stock_to_leave: *stock_to_leave,
                    feed: *feed,
                    plunge_feed: *plunge_feed,
                    nose_radius: tool.nose_radius,
                    tolerance: *tolerance,
                },
                turn_stock,
            )?;
            // #3331: the user's start and exit picks, in the lathe (Z, X) plane.
            let law = crate::turning::PickLaw { kind: "Profile Rough", nose: tool.nose_radius, leave: *stock_to_leave, tolerance: *tolerance };
            let path = crate::turning::with_picks(path, &material.facets, stock_facets.as_deref(), &params.path_picks(), &law)?;
            (region, path)
        }
        OpParams::ProfileFinish {
            feed,
            plunge_feed,
            tolerance,
            ..
        } => {
            if tool.kind != crate::tools::ToolKind::Turning {
                return Err(GenError::Invalid(format!(
                    "Profile Finish needs a turning insert, '{}' is a {}",
                    tool_name, tool.kind
                )));
            }
            let region = region_for_job(
                    &mut picked_region,
                    &mut section_z,
                    &src,
                    &params,
                m_gen,
                frame.as_ref(),
            )?;
            let path = crate::turning::profile_finish_in(
                &material.facets,
                &crate::turning::ProfileFinishParams {
                    clearance_z: hl.clearance,
                    top_z: req_z(hl.top, "Top of Part Z")?,
                    bottom_z: req_z(hl.bottom, "Bottom of Part Z")?,
                    feed: *feed,
                    plunge_feed: *plunge_feed,
                    nose_radius: tool.nose_radius,
                    tolerance: *tolerance,
                },
                turn_stock,
            )?;
            // #3331: the user's start and exit picks, in the lathe (Z, X) plane.
            let law = crate::turning::PickLaw { kind: "Profile Finish", nose: tool.nose_radius, leave: 0.0, tolerance: *tolerance };
            let path = crate::turning::with_picks(path, &material.facets, stock_facets.as_deref(), &params.path_picks(), &law)?;
            (region, path)
        }
        // M5.2 stage C: the blade kinds. The tool door names the
        // grooving blade - the kerf's width IS the tool, so a
        // turning insert could no more groove than an end mill
        // part off a bar. The heights read the axis stations the
        // twins ride; `tolerance` is load-bearing twice, the
        // profile kinds' law - the silhouette chords at it and the
        // verdict gates at it.
        OpParams::GrooveRough {
            stepdown,
            stock_to_leave,
            feed,
            plunge_feed,
            tolerance,
            ..
        } => {
            if tool.kind != crate::tools::ToolKind::Groove {
                return Err(GenError::Invalid(format!(
                    "Groove Rough needs a grooving blade, '{}' is a {}",
                    tool_name, tool.kind
                )));
            }
            let region = region_for_job(
                    &mut picked_region,
                    &mut section_z,
                    &src,
                    &params,
                m_gen,
                frame.as_ref(),
            )?;
            let gp = crate::turning::GrooveRoughParams {
                clearance_z: hl.clearance,
                top_z: req_z(hl.top, "Top of Part Z")?,
                bottom_z: req_z(hl.bottom, "Bottom of Part Z")?,
                stepdown: *stepdown,
                stock_to_leave: *stock_to_leave,
                feed: *feed,
                plunge_feed: *plunge_feed,
                blade_width: tool.width,
                tolerance: *tolerance,
            };
            let path = crate::turning::groove_rough_in(&material.facets, &gp, turn_stock)?;
            // #3331 slice 3: the user's start and exit picks, under the blade law.
            let law = crate::turning::BladePickLaw {
                kind: "Groove Rough",
                width: tool.width,
                leave: *stock_to_leave,
                tolerance: *tolerance,
                window: (gp.top_z, gp.bottom_z),
            };
            let path = crate::turning::with_blade_picks(path, &material.facets, stock_facets.as_deref(), &params.path_picks(), &law)?;
            (region, path)
        }
        OpParams::GrooveFinish {
            feed,
            plunge_feed,
            tolerance,
            ..
        } => {
            if tool.kind != crate::tools::ToolKind::Groove {
                return Err(GenError::Invalid(format!(
                    "Groove Finish needs a grooving blade, '{}' is a {}",
                    tool_name, tool.kind
                )));
            }
            let region = region_for_job(
                    &mut picked_region,
                    &mut section_z,
                    &src,
                    &params,
                m_gen,
                frame.as_ref(),
            )?;
            let gp = crate::turning::GrooveFinishParams {
                clearance_z: hl.clearance,
                top_z: req_z(hl.top, "Top of Part Z")?,
                bottom_z: req_z(hl.bottom, "Bottom of Part Z")?,
                feed: *feed,
                plunge_feed: *plunge_feed,
                blade_width: tool.width,
                tolerance: *tolerance,
            };
            let path = crate::turning::groove_finish_in(&material.facets, &gp, turn_stock)?;
            // #3331 slice 3: the user's start and exit picks, under the blade law.
            let law = crate::turning::BladePickLaw {
                kind: "Groove Finish",
                width: tool.width,
                leave: 0.0,
                tolerance: *tolerance,
                window: (gp.top_z, gp.bottom_z),
            };
            let path = crate::turning::with_blade_picks(path, &material.facets, stock_facets.as_deref(), &params.path_picks(), &law)?;
            (region, path)
        }
        OpParams::Part {
            stepdown,
            feed,
            plunge_feed,
            tolerance,
            kerf,
            picks,
            ..
        } => {
            if tool.kind != crate::tools::ToolKind::Groove {
                return Err(GenError::Invalid(format!(
                    "Parting needs a grooving blade, '{}' is a {}",
                    tool_name, tool.kind
                )));
            }
            let region = region_for_job(
                    &mut picked_region,
                    &mut section_z,
                    &src,
                    &params,
                m_gen,
                frame.as_ref(),
            )?;
            // #3452: where the model goes on past the plane on both sides,
            // the chuck-side rule decides which piece is the part; a setup
            // that cannot say which end is free is refused there. #3469:
            // the kept-piece setting states the side, so it resolves that
            // ambiguity - the refusal stays for the default (cut-off) only.
            let plane = req_z(hl.bottom, "Parting Plane Z")?;
            if let Some(why) = &part_off_side
                && kerf.kept == crate::turning::PartKept::CutOff
                && crate::turning::plane_inside_model(&material.facets, plane, *tolerance)
            {
                return Err(GenError::Invalid(format!(
                    "{why} Or set 'The part is' to 'Chuck piece' to state the side."
                )));
            }
            let path = crate::turning::part_in(
                &material.facets,
                &crate::turning::PartParams {
                    clearance_z: hl.clearance,
                    top_z: req_z(hl.top, "Top of Part Z")?,
                    parting_z: req_z(hl.bottom, "Parting Plane Z")?,
                    stepdown: *stepdown,
                    feed: *feed,
                    plunge_feed: *plunge_feed,
                    blade_width: tool.width,
                    tolerance: *tolerance,
                    kerf: *kerf,
                },
                turn_stock,
            )?;
            let path = crate::turning::with_radial_picks(
                path, &material.facets, stock_facets.as_deref(), picks, crate::turning::RadialCut::Part, tool.width, *tolerance,
            )?;
            // #3452: the revolved-blade scan reads a cutoff's kerf as
            // scrap BY DESIGN, so it cannot see a kerf that stands in
            // the finished part. The part-off law judges the kerf
            // against the part's end face: a blade band that takes
            // part material is a gouge, refused and never posted.
            if let Some(why) =
                crate::turning::part_kerf_refusal_for(&material.facets, &path, tool.width, plane, *tolerance, *kerf)
            {
                return Err(GenError::Invalid(why));
            }
            (region, path)
        }
        // M5.2 stage D: threading. The tool door names the V-form
        // insert - the wave's profile IS the tool, so a grooving
        // blade (rectangular footprint, no flanks) could no more
        // cut a thread than an end mill could. The kernel's own
        // doors read the pair against the pitch (fit, full-form
        // reach) and refuse by name; the heights frame the window
        // of turns the lattice fills.
        OpParams::Threading {
            pitch,
            depth,
            infeed,
            feed,
            plunge_feed,
            tolerance,
            infeed_plan,
            hand,
            ..
        } => {
            if tool.kind != crate::tools::ToolKind::Thread {
                return Err(GenError::Invalid(format!(
                    "Threading needs a threading insert, '{}' is a {}",
                    tool_name, tool.kind
                )));
            }
            // #3023: a helical thread is refused by name BEFORE the
            // slice, which can call a STEP helix "open" instead.
            if let Some(e) = crate::turning::helical_refusal(&material.facets) {
                return Err(e);
            }
            let region = region_for_job(
                    &mut picked_region,
                    &mut section_z,
                    &src,
                    &params,
                m_gen,
                frame.as_ref(),
            )?;
            let path = crate::turning::thread_planned_in(
                &material.facets,
                &crate::turning::ThreadParams {
                    tolerance: *tolerance,
                    clearance_z: hl.clearance,
                    top_z: req_z(hl.top, "Top of Part Z")?,
                    bottom_z: req_z(hl.bottom, "Bottom of Part Z")?,
                    pitch: *pitch,
                    depth: *depth,
                    infeed: *infeed,
                    feed: *feed,
                    plunge_feed: *plunge_feed,
                    insert_width: tool.width,
                    form_angle: tool.tip_angle,
                    hand: *hand,
                },
                infeed_plan,
                turn_stock,
            )?;
            (region, path)
        }
        // M5.2 stage E: the contour rides. The tool door names the
        // turning insert again - the ride is the nose's, and the
        // profile kinds' ball-of-the-nose law is what stands a
        // tolerance's promise up. The kernel's own door reads the
        // authored face against the model and refuses the lie by
        // name; these arms only spend the window and the numbers.
        OpParams::Chamfering {
            angle_deg,
            feed,
            plunge_feed,
            tolerance,
            ..
        } => {
            if tool.kind != crate::tools::ToolKind::Turning {
                return Err(GenError::Invalid(format!(
                    "Chamfering needs a turning insert, '{}' is a {}",
                    tool_name, tool.kind
                )));
            }
            let region = region_for_job(
                    &mut picked_region,
                    &mut section_z,
                    &src,
                    &params,
                m_gen,
                frame.as_ref(),
            )?;
            let path = crate::turning::chamfer_in(
                &material.facets,
                &crate::turning::ChamferParams {
                    clearance_z: hl.clearance,
                    top_z: req_z(hl.top, "Top of Part Z")?,
                    bottom_z: req_z(hl.bottom, "Bottom of Part Z")?,
                    angle_deg: *angle_deg,
                    feed: *feed,
                    plunge_feed: *plunge_feed,
                    nose_radius: tool.nose_radius,
                    tolerance: *tolerance,
                },
                turn_stock,
            )?;
            // #3331: the user's start and exit picks, in the lathe (Z, X) plane.
            let law = crate::turning::PickLaw { kind: "Chamfering", nose: tool.nose_radius, leave: 0.0, tolerance: *tolerance };
            let path = crate::turning::with_picks(path, &material.facets, stock_facets.as_deref(), &params.path_picks(), &law)?;
            (region, path)
        }
        OpParams::TaperTurning {
            bottom_dia,
            top_dia,
            feed,
            plunge_feed,
            tolerance,
            ..
        } => {
            if tool.kind != crate::tools::ToolKind::Turning {
                return Err(GenError::Invalid(format!(
                    "Taper Turning needs a turning insert, '{}' is a {}",
                    tool_name, tool.kind
                )));
            }
            let region = region_for_job(
                    &mut picked_region,
                    &mut section_z,
                    &src,
                    &params,
                m_gen,
                frame.as_ref(),
            )?;
            let path = crate::turning::taper_in(
                &material.facets,
                &crate::turning::TaperParams {
                    clearance_z: hl.clearance,
                    top_z: req_z(hl.top, "Top of Part Z")?,
                    bottom_z: req_z(hl.bottom, "Bottom of Part Z")?,
                    bottom_dia: *bottom_dia,
                    top_dia: *top_dia,
                    feed: *feed,
                    plunge_feed: *plunge_feed,
                    nose_radius: tool.nose_radius,
                    tolerance: *tolerance,
                },
                turn_stock,
            )?;
            // #3331: the user's start and exit picks, in the lathe (Z, X) plane.
            let law = crate::turning::PickLaw { kind: "Taper Turning", nose: tool.nose_radius, leave: 0.0, tolerance: *tolerance };
            let path = crate::turning::with_picks(path, &material.facets, stock_facets.as_deref(), &params.path_picks(), &law)?;
            (region, path)
        }
        // Multi-pass spends stage B's ladder law verbatim: the same
        // rung numbers into the same door, plus the ride count the
        // spring law shares the leave over.
        OpParams::MultiPassTurning {
            stepdown,
            stock_to_leave,
            passes,
            feed,
            plunge_feed,
            tolerance,
            ..
        } => {
            if tool.kind != crate::tools::ToolKind::Turning {
                return Err(GenError::Invalid(format!(
                    "Multi-Pass Turning needs a turning insert, '{}' is a {}",
                    tool_name, tool.kind
                )));
            }
            let region = region_for_job(
                    &mut picked_region,
                    &mut section_z,
                    &src,
                    &params,
                m_gen,
                frame.as_ref(),
            )?;
            let path = crate::turning::multi_pass_in(
                &material.facets,
                &crate::turning::MultiPassParams {
                    clearance_z: hl.clearance,
                    top_z: req_z(hl.top, "Top of Part Z")?,
                    bottom_z: req_z(hl.bottom, "Bottom of Part Z")?,
                    stepdown: *stepdown,
                    stock_to_leave: *stock_to_leave,
                    passes: *passes,
                    feed: *feed,
                    plunge_feed: *plunge_feed,
                    nose_radius: tool.nose_radius,
                    tolerance: *tolerance,
                },
                turn_stock,
            )?;
            // #3331: the user's start and exit picks, in the lathe (Z, X) plane.
            let law = crate::turning::PickLaw { kind: "Multi-Pass Turning", nose: tool.nose_radius, leave: *stock_to_leave, tolerance: *tolerance };
            let path = crate::turning::with_picks(path, &material.facets, stock_facets.as_deref(), &params.path_picks(), &law)?;
            (region, path)
        }
        // M5.2 stage E2: form turning. The tool door names the form
        // gauge - the crown IS ground steel, and a nose circle could
        // no more stamp a formed surface than a flat blade can cut a
        // thread. The kernel's own doors read the crown, the band and
        // the modeled valley against each other and refuse a smooth
        // bar's promise by name; the depths are the model's, never a
        // number's, and these arms spend only the window it stands in.
        OpParams::FormTurning {
            feed,
            plunge_feed,
            tolerance,
            picks,
            ..
        } => {
            if tool.kind != crate::tools::ToolKind::Form {
                return Err(GenError::Invalid(format!(
                    "Form Turning needs a form gauge, '{}' is a {}",
                    tool_name, tool.kind
                )));
            }
            let region = region_for_job(
                    &mut picked_region,
                    &mut section_z,
                    &src,
                    &params,
                m_gen,
                frame.as_ref(),
            )?;
            let path = crate::turning::form_in(
                &material.facets,
                &crate::turning::FormParams {
                    tolerance: *tolerance,
                    clearance_z: hl.clearance,
                    top_z: req_z(hl.top, "Top of Part Z")?,
                    bottom_z: req_z(hl.bottom, "Bottom of Part Z")?,
                    feed: *feed,
                    plunge_feed: *plunge_feed,
                    band_width: tool.width,
                    crown_radius: tool.nose_radius,
                },
                turn_stock,
            )?;
            let path = crate::turning::with_radial_picks(
                path, &material.facets, stock_facets.as_deref(), picks, crate::turning::RadialCut::Form, tool.width, *tolerance,
            )?;
            (region, path)
        }
        // M5.2 stage F: turning boring. The tool door names the boring
        // bar - the ground nose IS the size the hole is held to, and
        // the kernel's doors read the modeled hole against the window
        // and refuse a solid bar, a blocked axis and an unreachable
        // floor by name. The ride is stage B's offset law through the
        // mirror: in on the axis, out to the wall, up the hole.
        OpParams::BoringTurning {
            feed,
            plunge_feed,
            tolerance,
            picks,
            ..
        } => {
            if tool.kind != crate::tools::ToolKind::Bore {
                return Err(GenError::Invalid(format!(
                    "Boring needs a boring bar, '{}' is a {}",
                    tool_name, tool.kind
                )));
            }
            let region = region_for_job(
                    &mut picked_region,
                    &mut section_z,
                    &src,
                    &params,
                m_gen,
                frame.as_ref(),
            )?;
            let path = crate::turning::bore(
                &material.facets,
                &crate::turning::BoreParams {
                    tolerance: *tolerance,
                    clearance_z: hl.clearance,
                    top_z: req_z(hl.top, "Top of Part Z")?,
                    bottom_z: req_z(hl.bottom, "Bottom of Part Z")?,
                    feed: *feed,
                    plunge_feed: *plunge_feed,
                    nose_radius: tool.nose_radius,
                    // The bar's body, centred on the spindle in its
                    // approach and retract (#103).
                    head_d: tool.diameter,
                    shank_d: tool.shank_d,
                },
            )?;
            let path = crate::turning::with_radial_picks(
                path, &material.facets, stock_facets.as_deref(), picks, crate::turning::RadialCut::Bore, tool.width, *tolerance,
            )?;
            (region, path)
        }
    };
    Ok((region, path, relief_zones, turn_note, thread_round, broke, lk))
    })() {
        Ok(ok) => ok,
        Err(e) => return Err(match yaw_ctx { Some((yw, _)) => yw.exit_err(e), None => e }),
    };
    // #2901: the approach starts over its own entry point on the
    // clearance plane - never the frame's zero the generators seed at,
    // and never the WCS origin (#2382's seat, reversed): the machine
    // does not know its X/Y after a tool change and goes Z first, then
    // to the entry. Before the yaw exit and before every law below, so
    // the routed links and the verdicts judge the rapid the viewport
    // draws. The seed is in the path's own (3+2 or yaw) frame.
    let mut path = path;
    path.seat_approach(Point3::new(0.0, 0.0, hl.clearance));
    let (region, path, relief_zones) = if let Some((yw, saved)) = yaw_ctx {
        material.facets = saved.material_facets;
        stock_facets = saved.stock_facets;
        params = saved.params;
        keep_parts = saved.keep_parts;
        neighbour_parts = saved.neighbour_parts;
        avoid_spec = saved.avoid_spec;
        verify_prior.clear_yaw();
        if let Some(b) = &mut broke {
            b.tip = yw.exit_point(b.tip);
        }
        let zones = relief_zones.into_iter().map(|z| yw.exit_zone(z)).collect();
        (yw.exit_region(&region)?, yw.exit_path(&path, machining2d::ARC_FIT_TOL), zones)
    } else {
        (region, path, relief_zones)
    };
    let judged_stock = super::material_source::judged_stock(stock_facets.as_deref(), &src, &params, &material);
    let stock_region = if was_yaw {
        judged_stock
            .and_then(|f| slice::project(f, FOOTPRINT_SAMPLES).ok())
            .filter(|r| !r.is_empty())
    } else {
        stock_region_gen
    };
    let path = super::turning_stock::noted(path, turn_note);
    // #1557: the break-through said, and named below an unmodelled stock bottom.
    let steel = !fixtures.is_empty() || !fixture_meshes.is_empty() || !workholding.0.is_empty() || !workholding.1.is_empty();
    let stock_bottom = if frame.is_none() { stock_aabb.map(|(lo, _)| lo.z) } else { None };
    let path = super::break_through::judge(path, broke, stock_bottom, steel, unit);
    // #369: a turning steel with no lathe body says its holder went unjudged.
    let path = super::turning_holder::noted(path, &params, &tool, lathe_body.is_some());
    // #1037: ...and a bodied one names the fixtures its law cannot read.
    let path = super::turning_holder_steel::noted(path, &params, lathe_body.is_some(), &unread_steel);
    // #1655, #2438: a band or corner of the stock around the part that the
    // tool cannot reach gets no pass - the op names it.
    let cleared_around = around_part || (matches!(src, SrcRef::Stock) && !keep_parts.is_empty());
    let around_stock;
    let narrow_stock = if !cleared_around {
        None
    } else if frame.is_none() && stock_region.is_some() {
        stock_region.as_ref()
    } else {
        let src_facets = stock_facets
            .as_deref()
            .or_else(|| matches!(src, SrcRef::Stock).then_some(&material.facets[..]));
        around_stock = src_facets.and_then(|f| {
            let local = frame.as_ref().map(|fr| fr.local_facets(f));
            slice::project(local.as_deref().unwrap_or(f), FOOTPRINT_SAMPLES)
                .ok()
                .filter(|r| !r.is_empty())
        });
        around_stock.as_ref()
    };
    let path = super::tap_pair::noted(super::keep_law::narrow_noted(path, &params, &region, narrow_stock, d, cleared_around, unit), tap_pair.as_ref());

    // M3.2 stage B: what the program clamps to. The op's setup context
    // decides - user fixtures bound to it (tagged models, implicit-
    // setup resolution on both sides) plus the machine table when the
    // .mch states a travel the table can sit in. Both reads rode in
    // with the job (M5.3 B); the machine's own steel too: the
    // unstated-limit law means a file that names no spindle body adds
    // no band, exactly as it adds no feed or travel check.
    // #1071 x #894: the solid law's thread grant, at the thread's own pitch.
    let thread_bores = super::thread_op::bores(&tool, &params, thread_round);
    // #985: an external thread has no grant (a boss is no bore); the
    // solid law judges it at its tooth roots instead - the cutter
    // narrowed by the external depth, against the whole part - and the
    // neighbour law reads the crests at full radius against every other
    // wall. An internal thread keeps its full cutter.
    let cutter = super::thread_op::root_cutter(cutter, &tool, &params);
    let fixture_boxes = fixtures;
    // #3083: a mill-turn posts a milling tool's first traverse in the
    // mill order, so its mill kinds answer to the same laws as a mill's.
    // #3096: so does a rotary kind there whose path states no C (the
    // mill post writes it); a stamped one was judged in its arm.
    let mill_order = super::first_traverse::mill_order(machine_kind, lathe_tool, &params) || super::rotary_traverse::mill_post_rotary(machine_kind, lathe_tool, &params, &path);
    // #2965: a rotary kind's first traverse reads its work swept about its axis.
    let turned_axis = super::first_traverse::turned_axis(&params, mill_order, rotary_axis, &material.facets).map_err(GenError::Invalid)?;
    // #3084: the work that the machine's own work-turning rotaries can
    // leave at any pose before the rotary words; an unbounded one refuses.
    // #3100: unless the setup's post declares that it turns the rotaries
    // at the safe Z before that traverse (`rotariesBeforeTraverse`).
    let posed_turn = if post_order.first { None } else { super::first_traverse_posed::turn_of(&params, mill_order, super::first_traverse::rotaries_of(machine_rotaries.as_ref()), wcs_origin).map_err(GenError::Invalid)? };
    let rides = if turned_axis.is_some() || posed_turn.is_some() { super::first_traverse::rides_of(stock_facets.as_deref(), stock_aabb, &material.facets) } else { Vec::new() };
    let turned = turned_axis.map(|axis| super::first_traverse::Turned { axis, rides: &rides, turning: &workholding.0, fixed: &workholding.1 });
    // #339 slice 5: an upright mill's links are planned over the steel -
    // a struck link rises over it, an unclearable one refuses by name.
    // Posed and rotary paths keep the report-only verdict below. So does
    // a mill-turn (#3083): the post gate judges each of its links against
    // the steel (`fixture_struck::op_hits`) and refuses a struck one, so
    // no link posts unjudged; routing them would change its program.
    let mut path = if frame.is_none() && rotary_axis.is_none() && is_mill && !lathe_tool {
        let named: Vec<_> = fixture_names.iter().cloned().zip(fixture_boxes.iter().copied()).collect();
        let stack = verify::steel_stack(&steel_geom, &holder, spindle);
        let steel = super::fixture_route::LinkSteel { boxes: &named, stack: &stack, ceiling: z_ceiling };
        // The re-judge is the post gate's own per-op law over the same
        // per-setup inputs (#482's `fixture_struck`), so a routed link
        // posts exactly when the gate would pass it.
        let wh = verify::Workholding { turning: &workholding.0, fixed: &workholding.1, axis: rotary_axis };
        super::fixture_route::plan_links(path, &steel, |p| {
            !crate::fixture_struck::path_hits(p, (&steel_geom, &holder), &wh, spindle, mesh_steel).is_empty()
        })?
    } else {
        path
    };
    // Judge the final Trace, Finish3D, Slot or 2D Chamfer after fixture routing, in the same frame as
    // the protected geometry. All following laws see any elevated links.
    // #1869: a sketch Engrave has no keep-out plan (strokes are not loops),
    // so it is judged and refused by name here, as a Trace is; #5370, #5371: a Slot's authored line and a 2D Chamfer's cone ride too.
    let judged_here = matches!(params, OpParams::Trace { .. } | OpParams::Finish3D { .. } | OpParams::Slot { .. } | OpParams::Chamfer2D { .. })
        || (matches!(params, OpParams::Engrave { .. }) && sketch_mark.is_some());
    if let Some(spec) = avoid_spec.take_if(|_| judged_here) {
        super::avoid::protect_path(&mut path, &spec, frame.is_none(), z_ceiling, params.kind())?;
    }
    let stl = stock_to_leave_of(&params);
    // The 2D kinds' depth-aware verify (the silent-gouge fix): a flat
    // region says where the walls stand at ONE plane, and a path walked
    // at every level of the ladder must also answer to the part solid
    // at each level it cuts - a blind bore's ring below its floor is in
    // steel the flat region never shows.
    let depth_law = match depth_law_of(&params, &src, part_solid) {
        // #1603: with no stock set up a whole-model pocket source is the
        // volume to remove (#12's reading does not apply): nothing to keep.
        // #6509: an edge follow rides the part's own picked edges - the
        // part is always there to keep.
        DepthLaw::Keep if !around_part && !matches!(params, OpParams::Trace { edge: Some(_), .. }) => DepthLaw::None,
        law => law,
    };
    // #1607: an Engrave or Trace off the stock marks the setup's parts.
    let parts_marked = super::mark_law::is_mark_kind(&params) && !keep_parts.is_empty();
    // #1631: a Drill, Bore or Thread off the stock enters the setup's
    // parts only through the holes they model (the containment law).
    let parts_holed = super::keep_law::is_hole_kind(&params) && !keep_parts.is_empty();
    // #1635: a cross drill off the stock answered for the setup's parts
    // in its own radial law (`cross_part`, above); the vertical solid
    // law below would convict the declared cross hole's own wall.
    // #1641: on a part source its radial law also refuses a chain into
    // the setup's other parts; the neighbour law below (no wall excused)
    // stays on it as a second net.
    let parts_crossed = super::keep_law::is_cross_drill(&params);
    // #1595: what a mark may take off the part's surface under the cutter.
    let mark_budget = hl.top.zip(hl.bottom).map_or(0.0, |(t, b)| {
        super::mark_law::budget(t, b, super::mark_law::cutter_depth_limit(&params, &tool))
    });
    // #1057: the containment kinds' declared rims, read untightened.
    let rims = if depth_law == DepthLaw::Contain { super::material_source::rims_of(&params) } else { Vec::new() };
    // #5681 / #5821: the thin stock (a flange, a skirt) the 3D Pocket's
    // and the 2D area kinds' sliced stock footprint misses, read by the
    // post gate's law (d4).
    let thin_missed = match (&params, stock_region.as_ref()) {
        (OpParams::Pocket3D { .. } | OpParams::Pocket { .. } | OpParams::Offset2D { .. } | OpParams::Adaptive2D { .. }, Some(fp)) => {
            super::air_stock::missed(super::air_stock::silhouette(judged_stock, Some(fp)).as_ref(), Some(fp))
        }
        _ => None,
    };
    match &frame {
        None => {
            let ctx = VerifyContext {
                region: &region,
                stock: stock_region.as_ref(),
                // Only the mesh-driven kinds' laws are depth-dependent;
                // every other op verifies against its static region,
                // untouched.
                model: matches!(
                    &params,
                    OpParams::Pocket3D { .. }
                        | OpParams::Finish3D { .. }
                        // The deburr loci ARE the model's welded
                        // edges: its boundary law reads the mesh
                        // at the tip's plane, never the flat
                        // footprint's silhouette wall (M2.5 E B).
                        | OpParams::Deburr { .. } | OpParams::MultiAxisDeburr { .. }
                        | OpParams::Contour5D { .. }
                        | OpParams::Parallel5D { .. }
                        | OpParams::Swarf { .. }
                        | OpParams::AdvancedSwarf { .. }
                        | OpParams::RotaryContour { .. }
                        | OpParams::RotaryParallel { .. }
                        | OpParams::RotaryOffset { .. }
                        // #4820: the flow band rides these same posed
                        // facets - its depth law is None, so without
                        // this arm law (f) has no model and reports a
                        // proves-not Gouge at the first cut on every
                        // program. The scan lifts each center along
                        // the move's own axis (`scan::center_segments_tagged`),
                        // so it measures the band the radial guard proved.
                        | OpParams::RotaryFlow { .. }
                        // #6462: the guided passes ride the same
                        // posed facets, the same radial law.
                        | OpParams::RotaryGuided { .. }
                        | OpParams::MultiAxisRough { .. }
                        | OpParams::Flow5D { .. }
                        // The chain rides the model: the scan
                        // measures the rest against these facets,
                        // the same depth-dependent law (M5.1 J).
                        | OpParams::MultiAxisContour { .. }
                        // Facing rides the fitted axis and its
                        // stations stop at the profile's own
                        // radius: the rest is what the facets
                        // say, measured of revolution (M5.2 A).
                        | OpParams::Facing { .. }
                        // The profile rungs and the ride read
                        // the same revolution's rest - the
                        // silhouette IS the model's own envelope
                        // (M5.2 B).
                        | OpParams::ProfileRough { .. }
                        | OpParams::ProfileFinish { .. }
                        // The blades judge against the same
                        // facets - the meridian scan reads this
                        // very silhouette as E(s), the finished
                        // part's own chord polyline (M5.2 C).
                        | OpParams::GrooveRough { .. }
                        | OpParams::GrooveFinish { .. }
                        | OpParams::Part { .. }
                        // The wave rides the same facets: the
                        // modeled thread's silhouette IS what the
                        // lattice must land in (M5.2 D). The
                        // contour rides promise the very skin
                        // this scan measures - door and verdict
                        // read the same polyline (M5.2 E).
                        | OpParams::Threading { .. }
                        | OpParams::Chamfering { .. }
                        | OpParams::TaperTurning { .. }
                        | OpParams::MultiPassTurning { .. }
                        // The crown sinks on the same silhouette:
                        // the modeled formed surface IS what the
                        // plunge must land in (M5.2 E2). The
                        // boring bar rides the same facets from
                        // the inside: the wall's own envelope,
                        // rolled about the centers, IS what the
                        // ride must stand on (M5.2 F).
                        | OpParams::FormTurning { .. }
                        | OpParams::BoringTurning { .. }
                )
                .then_some(&material.facets[..])
                .or((depth_law == DepthLaw::Section).then_some(&material.facets[..])),
                // #5617: setup stock solid for milling hidden-rest (when its fidelity is known).
                stock_model: judged_stock.filter(|_| stock_fidelity_known),
                tool: &geom,
                // The op's real tip for the solid law (M13.7).
                cutter: Some(cutter),
                mode,
                stock_top_z,
                clearance_z: hl.clearance,
                stock_to_leave: stl,
                gouge_tol: GOUGE_TOL,
                z_tol: Z_TOL,
                // The finish op's envelope budget is its own tolerance;
                // no other kind runs the envelope law - and the
                // 5-axis kinds ARE the envelope law with a leaning
                // shank, so they carry their tolerance the same way
                // (the ball's path is identical; the envelope scan
                // never sees the difference).
                finish_tol: super::fidelity_law::finish_tol_of(&params),
                // Steel runs against the path below, under the
                // post gate's workholding laws (M13.8 owed).
                fixtures: &[],
                spindle: None,
                // #864: a source imported coarser than promised.
                model_excess: material.excess,
                file_tolerance: material.file_tolerance,
                // #1057: the containment kinds' declared rims, read untightened.
                rims: &rims,
                // #3451: stock above the part is not a finished bore wall.
                // #7188: nor is a part face out of the tool's reach of the
                // holes - a mouth below the part top caps the cone there.
                rim_top_z: match &params {
                    OpParams::Drill { holes, .. } => {
                        Some(super::rim_top::drill_rim_top(holes, geom.radius, &material.facets, material.top))
                    }
                    _ => None,
                },
                // #1408: a turning nose path's verdict turns the work
                // about the spindle its kernel fitted.
                lathe_axis: super::turning_axis::lathe_axis_of(&params, &geom, &material.facets),
                corner_reliefs: &relief_zones,
                // #3679: the plunge depth law reads the op's own
                // stepdown; None keeps the kinds that cut no levels
                // silent.
                plunge_stepdown: crate::cutting_rows::plunge_stepdown(&params),
                // #1531: a flat or bull-nose Waterline's stated stepdown;
                // only law (f)'s flat and bull-nose branch reads it.
                level_stepdown: match &params {
                    OpParams::Finish3D { stepdown, .. } => *stepdown,
                    _ => None,
                },
                // #5681: law (d4) reads the 3D Pocket's real stock where
                // the sliced footprint misses it.
                thin_stock: judged_stock.zip(thin_missed.as_ref()).map(|(facets, missed)| verify::ThinStock {
                    facets,
                    missed,
                    center_cutting: tool.center_cutting,
                }), cap_solids: &[], // #4816: upright, the corner cap is the slab
            };
            // The picks' touching bodies, read as their union
            // (M13.11); empty for one body.
            let mut warns = verify::verify_bodies_with_prior(
                &path,
                &ctx,
                &material.bodies,
                || verify_prior.get().map(crate::stock_sim::Columns::of_grid),
                Z_TOL,
            );
            // #1091, #5448: a dive or a band law (c4) held under the stock's highest point, re-read under the tool and the band.
            super::stock_top_law::acquit_both(&path, &ctx, &material, judged_stock.filter(|_| stock_fidelity_known), super::stock_top_law::kerf_stock(judged_stock, &src, &material.facets).filter(|_| stock_fidelity_known), &mut warns);
            // The program ahead cut too (#96 review): a convicted dive
            // and feed plunge are re-read on the sure prior grid (#6260).
            // The verifier re-reads law (c)'s own reach warnings before
            // joining the laws above.
            super::prior_reread::acquit_dives(&path, &mut verify_prior, geom.radius, &mut warns);
            // #1444: an undercut answers to the part's solid with the
            // cutter's real head and neck (a stock source: the kept
            // parts, below), and its Z-move and neck convictions are
            // re-read on the sure prior grid (#6260).
            if mode == crate::verify::Mode::Undercut {
                if part_solid {
                    contain_into(&mut warns, &path, &material.facets, &cutter, DepthLaw::Keep, stl, material.excess, material.file_tolerance, &params, &[]);
                }
                super::prior_reread::acquit_undercut(&path, &geom, cutter, &mut verify_prior, &mut warns);
            }
            // #2121: a traverse AT the clearance plane is judged too; one
            // the program ahead cleared the stock under is re-read, and
            // one that stands is named (the plane is inside the stock).
            let reread = super::clearance_stock::Reread { stock: judged_stock, part: &material.facets, fidelity_known: stock_fidelity_known, tool: &geom, clearance: hl.clearance, excess: material.excess, under_plane: super::clearance_stock::reread_under_plane(&params) };
            super::clearance_stock::acquit(&path, mode, &reread, Some(&mut verify_prior), &mut warns);
            let clearance_note = super::clearance_stock::note(&path, hl.clearance, stock_top_z, false, &warns);
            // #5680: a vertical rapid through the skin the program ahead
            // left on a wall is a rapid in stock; no prior grid acquits it
            // (the skin is thinner than its cell), so it is judged last.
            if let Some(law) = &skin_law {
                verify::convict_rapids_through_leave(&path, &material.facets, law, &mut warns);
            }
            // #2901: the first traverse comes from an unknown X/Y.
            let over = super::first_traverse::Over { stock_top: stock_top_z, fixtures: &fixture_boxes, names: &fixture_names, rotaries: super::first_traverse::rotaries_of(machine_rotaries.as_ref()), turned, clearance: hl.clearance, z_stroke };
            // #3077: a mill-turn's cross drill also answers to the upright
            // law - its default post is the mill's (Z, then X/Y, then the
            // rotary words), so its X/Y traverse comes from an unknown X/Y.
            // #3083: `mill_order` holds that drill too; the flag stays for
            // #3077's reading.
            let mill_post_cross = machine_kind == crate::machine::Kind::MillTurn && !lathe_tool && matches!(&params, OpParams::Drill { cross, .. } if !cross.is_empty());
            super::first_traverse::judge(&path, &params, mill_order || mill_post_cross, None, &over, &mut warns);
            let posed = super::first_traverse_posed::Posed { turn: posed_turn, rides: &rides, fixtures: &fixture_boxes, names: &fixture_names, clearance: hl.clearance, rotaries: super::first_traverse::rotaries_of(machine_rotaries.as_ref()) };
            super::first_traverse_posed::judge(&path, &params, None, &posed, &mut warns);
            // A turned path's axial rapids are judged in the meridian
            // plane, not by the column (#96, #103): the revolved stock
            // less what the program ahead faced and this path cut.
            let meridian = super::turning_rapids::Meridian {
                part: &material.facets,
                stock: stock_facets.as_deref(),
                // Only an insert's moves carry a nose CENTRE; a
                // blade, thread or form gauge's carry its tip, the
                // body standing outward (a form's `nose_radius` is
                // its crown arc, not a ball round the tip).
                nose: if matches!(tool.kind, crate::tools::ToolKind::Turning | crate::tools::ToolKind::Bore) {
                    tool.nose_radius
                } else {
                    0.0
                },
                // #904: tightened by a coarse model's excess, like the
                // gouge laws - every reading the margin excuses shrinks.
                margin: super::fidelity_law::tightened_strict(GOUGE_TOL, material.excess),
                z_tol: Z_TOL,
                drills: &drills_ahead,
                ahead: &turned_ahead,
                outward: match tool.kind {
                    crate::tools::ToolKind::Groove => Some(f64::INFINITY),
                    crate::tools::ToolKind::Thread => Some((tool.tip_angle.to_radians() * 0.5).tan()).filter(|k| k.is_finite() && *k > 0.0),
                    _ => None,
                },
                // A blade's move is its band's centre (a thread's,
                // its crest's): the edge spans half the width.
                band: if matches!(
                    tool.kind,
                    crate::tools::ToolKind::Groove | crate::tools::ToolKind::Thread | crate::tools::ToolKind::Form
                ) {
                    tool.width * 0.5
                } else {
                    0.0
                },
                // A boring bar's body round its nose, up its reach.
                body: (tool.kind == crate::tools::ToolKind::Bore).then_some(super::turning_rapids::BarBody {
                    head_d: tool.diameter,
                    shank_d: tool.shank_d,
                    flute_len: tool.flute_len,
                    shank_len: tool.shank_len,
                }),
            };
            super::turning_rapids::judge_axial_rapids(&params, &path, &meridian, &mut verify_prior, &mut warns);
            // #2878: a Fanuc-type G76 moves to each pass's depth at rapid
            // traverse, so record whether the start band stands in free air
            // (in front of the end face or in a relief groove wider than
            // the insert) against the part, stock and prior cuts.
            super::g76_start::judge(&params, &mut path, &meridian, &mut verify_prior);
            // ...and a boring bar's head and shank on its FEEDS (#146),
            // against the same revolved material at each instant.
            super::turning_feeds::judge_bar_feeds(&params, &path, &meridian, &mut verify_prior, &mut warns);
            // ...and a modelled lathe holder on every move (#369), against
            // the revolved stock standing at each instant.
            super::turning_holder::judge(&params, &path, &meridian, lathe_body.as_deref(), &tool, &mut verify_prior, &mut warns)
                .map_err(GenError::Invalid)?;
            warns.extend(workholding_warnings(&path, (&steel_geom, &holder), &fixture_boxes, &workholding, rotary_axis, spindle, mesh_steel));
            for w in super::turning_pick_steel::hits(
                &params, &path, &material.facets, &tool, (&workholding.0, &workholding.1),
            ).map_err(GenError::Invalid)? {
                if !warns.contains(&w) { warns.push(w); }
            }
            // ...and the lathe holder against that steel (#1037): the chuck
            // revolved, the tailstock standing.
            if let Some(b) = lathe_body.as_deref() {
                let steel = (&workholding.0[..], &workholding.1[..]);
                for w in super::turning_holder_steel::steel_hits(&params, &path, &material.facets, b, steel, GOUGE_TOL).map_err(GenError::Invalid)? {
                    if !warns.contains(&w) {
                        warns.push(w);
                    }
                }
            }
            // The revolved-blade verdict (M5.2 C): the meridian
            // scan of what the bands leave. No sphere can speak it
            // - a grooved part is undercut BY DESIGN, material
            // standing beside the kerf out of every ball's reach
            // along Z - so the envelope law stands the family down
            // and the truth is measured here, against these very
            // facets, move-attributed into the same vocabulary.
            if let Some(tol) = match &params {
                OpParams::GrooveRough { tolerance, .. }
                | OpParams::GrooveFinish { tolerance, .. }
                | OpParams::Part { tolerance, .. } => Some(*tolerance),
                _ => None,
            } {
                warns.extend(crate::turning::blade_warnings_excess(
                    &material.facets,
                    &path,
                    tool.width,
                    tol,
                    stl,
                    // #904: the gouge clause gives a coarse model's
                    // excess back, as `verify`'s laws do (#864).
                    material.excess,
                ));
            }
            // The inspection ask (M5.3 D) is NOT judged here: it
            // measures the PART, and the part is what the program's
            // blades cut TOGETHER - a rough's left floor is silent
            // once a later finish removes it, and no single op's
            // scan can know that. The verdict lives at the post,
            // composing every blade leg into the final cut
            // (posting::verification_gate), where the conviction
            // names the op that left the steel. What is judged
            // here is the machining promise alone: this path under
            // its own tolerance, above. An ask that no probe
            // budgets costs nothing extra anywhere.
            // The threading verdict (M5.2 D): the path's own helix
            // states the lattice - every second arc endpoint is a
            // meridian crossing, where the V's floor belongs - and
            // the same meridian scan reads it with the WAVE clause:
            // the tool's V, not a boxcar, says what stands between
            // the turns. The insert's crest width and included
            // angle ride from the tool, the blade's law again.
            if let OpParams::Threading { tolerance, hand, .. } = &params {
                warns.extend(crate::turning::thread_warnings_excess(
                    &material.facets,
                    &path,
                    tool.width,
                    tool.tip_angle,
                    *tolerance,
                    material.excess,
                ));
                // The hand verdict (#629): every half-turn winds the
                // way the operation asked, or the post is refused.
                warns.extend(crate::turning::thread_hand_warnings(&path, *hand));
            }
            // The crown verdict (M5.2 E2): the same meridian scan the
            // blade and the wave ride, read with the CROWN floor - the
            // gauge's arc, not a boxcar or a flank, says what stands
            // between the band's edges - and with the crest law the
            // thread already keeps: what a crown floor stands above
            // the blank belongs to the shell, not to this cut.
            if let OpParams::FormTurning { tolerance, .. } = &params {
                warns.extend(crate::turning::form_warnings_excess(
                    &material.facets,
                    &path,
                    tool.width,
                    tool.nose_radius,
                    *tolerance,
                    material.excess,
                ));
            }
            // The axial-hole verdict (M13.5 A): `Mode::Revolve` stood
            // the column laws down for a drill that runs down the
            // spindle, so the chain is judged here against the part's
            // own recognized bore - width, floor and existence, by
            // name at the cycle's first move.
            if lathe_axial {
                let tol = super::fidelity_law::tightened_strict(GOUGE_TOL, material.excess);
                warns.extend(drilling::axial_warnings(
                    &material.facets,
                    &path,
                    d,
                    tol,
                    drilling::THROUGH_CLEAR,
                ));
            }
            // The containment kinds' solid law (their verify runs without
            // the model - exact rims): the tool's own tip and stack swept
            // along every move against the part solid. The Section kinds
            // answer the same law inside `verify` (b2), real tip (M13.7).
            if depth_law == DepthLaw::Contain {
                contain_into(&mut warns, &path, &material.facets, &cutter, depth_law, stl, material.excess, material.file_tolerance, &params, &thread_bores);
            }
            // #1603: the pocket family keeps the part - its own mesh
            // for a whole-model source, the setup's parts for a stock one
            // (#1607: every stock-kept kind but the marks and the holes).
            if let Some(kept) = (depth_law == DepthLaw::Keep).then_some(&material.facets).or((!keep_parts.is_empty() && !parts_marked && !parts_holed && !parts_crossed).then_some(&keep_parts)) {
                let start = warns.len();
                contain_into(&mut warns, &path, kept, &cutter, DepthLaw::Keep, stl, material.excess, material.file_tolerance, &params, &[]);
                super::keep_law::note_stock_chamfer_gouges(&params, part_solid, &mut warns[start..]);
            }
            // #1631: a hole kind off the stock - the setup's parts by the
            // containment law, its declared holes' modelled walls excused.
            if parts_holed {
                contain_into(&mut warns, &path, &keep_parts, &cutter, DepthLaw::Contain, stl, material.excess, material.file_tolerance, &params, &thread_bores);
            }
            // #1595: an Engrave or Trace on the part may lower its
            // surface by the mark budget and no more (`mark_law`);
            // #1607: on a stock source, the setup's parts the same way.
            let marked = match (depth_law == DepthLaw::Mark).then_some(&material.facets).or(parts_marked.then_some(&keep_parts)) {
                Some(part) => super::mark_law::mark_into(&mut warns, &path, part, &cutter, mark_budget, material.excess, material.file_tolerance),
                None => super::mark_law::Marked::default(),
            };
            // A sketch lies on stock, which has its own physical surface, underside,
            // and shank clearance even when there are no part solids in the setup.
            if sketch_mark.is_some() {
                let stock = stock_facets.as_deref().ok_or_else(|| GenError::Invalid("no stock geometry for the sketch mark".into()))?;
                // #7112: the depth is read from the top the program ahead left (a faced top).
                let tool_r = (tool.diameter * 0.5).max(geom.radius);
                let reread = &mut |deep: &mut Vec<_>| super::prior_reread::acquit_marks(&path, &mut verify_prior, tool_r, mark_budget, deep);
                let on_stock = super::mark_law::mark_surface_into(&mut warns, &path, stock, &cutter, mark_budget, material.excess, material.file_tolerance, false, reread);
                path.notes.extend(super::mark_law::stock_notes(params.kind().info().label, on_stock, mark_budget, unit));
            }
            // #1621: the setup's other parts, beside a part source - the
            // plain solid law, no budget (a mark is on its own part).
            if !neighbour_parts.is_empty() {
                contain_into(&mut warns, &path, &neighbour_parts, &cutter, DepthLaw::Keep, stl, material.excess, material.file_tolerance, &params, &[]);
            }
            // #985: an external thread's crest ring against every wall
            // that is not the boss it threads, with no thread allowance.
            for w in super::thread_boss::neighbours(&params, &path, &material.facets, &tool) {
                if !warns.contains(&w) {
                    warns.push(w);
                }
            }
            // #266: a tap's cutting moves re-read at its thread's core.
            super::tap_core::acquit(&mut warns, &tool, &params, super::tap_pair::on_path(tap_pair.as_ref(), &path), |core| {
                let g = core.geom();
                let c = verify::Cutter::of(core).with_body(&g, &crate::tool_body::stack(&g, body.as_ref()).with_neck(holder.neck.clone()));
                let mut w = verify::verify_bodies(&path, &VerifyContext { tool: &g, cutter: Some(c), ..ctx.clone() }, &material.bodies);
                if depth_law == DepthLaw::Contain {
                    contain_into(&mut w, &path, &material.facets, &c, depth_law, stl, material.excess, material.file_tolerance, &params, &[]);
                }
                // #1631: the core re-reads every part law the full tap
                // answered to - the parts off the stock, and #1621's
                // neighbours - or their gouges would be acquitted unread.
                if parts_holed {
                    contain_into(&mut w, &path, &keep_parts, &c, DepthLaw::Contain, stl, material.excess, material.file_tolerance, &params, &[]);
                }
                if !neighbour_parts.is_empty() {
                    contain_into(&mut w, &path, &neighbour_parts, &c, DepthLaw::Keep, stl, material.excess, material.file_tolerance, &params, &[]);
                }
                w
            });
            // #2496: a hole wider than its drill is drilled undersize - named,
            // never binding (a pilot drill is a valid plan).
            super::drill_size::undersize_into(&mut warns, &path, &tool, &params);
            // #3035: Adaptive areas cut by Offset rings - a warning, not
            // only a note; advisory (the rings are verified above).
            warns.extend(strategy_fallback(&path));
            // #3849: trochoidal clean-up passes that still exceed the
            // engagement limit - advisory (verified path, load risk).
            warns.extend(cleanup_engagement_warning(&path));
            warns.extend(super::rest_op::rest_material_left_warning(&path));
            // #3748: a selected entry that is not the recommended Arc on a
            // start-side pass - one advisory warning, the entry kept.
            let advice = entry_not_recommended(&path);
            // #3884: each stand-in entry and a selected Plunge into uncut
            // stock of a start-side pass - a warning, not a note only.
            warns.extend(crate::machining2d::entry_warnings(&path, advice.is_some()));
            warns.extend(advice);
            // The rotary kinds' bands and rapids (M13): `Mode::Rotary`
            // stood the vertical-column laws down; the radial field
            // reads rest material in the frame the work turns in.
            if let Some(tol) = super::rotary_law::rotary_tolerance(&params) {
                super::rotary_law::rotary_into(
                    &mut warns,
                    &path,
                    &material.facets,
                    stock_facets.as_deref(),
                    &cutter,
                    (tol, material.excess),
                    rotary_axis.as_ref(),
                );
            }
            // The all-air verdict (M13.8): a finish that provably cuts
            // nothing says so by name instead of passing silent.
            let mut path = super::air_law::air_noted(path, mode, &material.facets, stock_top_z, &geom);
            path.notes.extend(clearance_note);
            path.notes.extend(super::mark_law::notes(params.kind().info().label, marked, mark_budget, unit));
            // #104: explain the height mismatch, without replacing any move-level
            // verdict. Tilted, rotary and turning heights are not world-Z tops.
            // #1559: a ladder that carried the stock says so instead.
            super::top_stock::carried_note(&mut path, hl.top, lk.approach.material_top);
            if stock_aabb.is_some()
                && lk.approach.material_top.is_none()
                && matches!(params.kind().info().section, Section::Mill2D | Section::Mill3D)
            {
                super::top_stock::note(
                    &mut path, hl.face_top.or(hl.top), &region,
                    stock_facets.as_deref().unwrap_or(&material.facets), analytic_stock.then_some(&mut verify_prior),
                );
            }
            // #894: a thread mill's passes retrace one helix by design.
            super::thread_op::stand_down_crossings(&params, &mut warns);
            if let Some(spec) = &avoid_spec {
                let mut route_notes = super::avoid::route_links(&mut path, spec, z_ceiling);
                let (av_warns, av_notes) = super::avoid::verify_avoid(&path, spec);
                if !av_notes.is_empty() {
                    drop_stay_clear_notes(&mut path.notes);
                }
                path.notes.append(&mut route_notes);
                path.notes.extend(av_notes);
                warns.extend(av_warns);
            }
            // #3525: a cut deeper than the flute length is named by its
            // cause, FIRST - before the move findings that it explains.
            super::flute_law::name_first(&params, &mut path, &mut warns, &geom, &tool_name, stock_top_z);
            if let Some(why) = super::turning_pick_verdict::refusal(&params, &path, &warns, &material.facets) {
                return Err(GenError::Invalid(why));
            }
            Ok((path, warns))
        }
        Some(f) => {
            // The split verdict (M5.1 B): the planar laws walk the
            // LOCAL path, because they are rigid-invariant - XY
            // distances, containments and half-planes measured in the
            // cutting plane ARE the machine-truth question (a tilted
            // rapid never "dips" in world Z; it travels the plane).
            // The stock column's cap takes the frame-image of the
            // world stock box's corners: a world-vertical prism is a
            // tilted slab seen from the plane, and the corner max is
            // never below the slab over any sampled column - an over-
            // report, never a hide. The hardware laws walk the WORLD
            // path: the steel of the machine does not move with the
            // index, and stage A's lean enclosures read the pose off
            // the moves' stamped axes. One path is posted; both are
            // measured.
            let path_world = f.world_path(&path, machining2d::ARC_FIT_TOL);
            let m_gen = material_local.as_ref().unwrap_or(&material);
            // #3004: the cap is the corners' own max in this frame, and
            // nothing else. The world top (`stock_top_z`) is a world-Z
            // height; kept as a floor it held a side plane's cap at the
            // blank's Z (70 for a cap of 30) and named clear shanks hits.
            // The model box is always projected, so the cap is set.
            let st_local = super::first_traverse::tilted_stock_top(f, stock_aabb, &material.facets);
            let stock_local = judged_stock.map(|t| f.local_facets(t));
            let stock_region_local = stock_local
                .as_deref()
                .and_then(|t| slice::project(t, FOOTPRINT_SAMPLES).ok())
                .filter(|r| !r.is_empty());
            let cap_stock = super::stock_top_law::tilted_solid(stock_local.as_deref(), stock_fidelity_known, || stock_aabb.map(|(lo, hi)| f.local_facets(crate::geometry::cube(lo, hi).facets.as_ref())));
            let ctx_plane = VerifyContext {
                region: &region,
                stock: stock_region_local.as_ref(),
                // The local facets: the path is local here, and
                // the depth law reads the part in the same frame.
                model: (depth_law == DepthLaw::Section).then_some(&m_gen.facets[..]),
                stock_model: None,
                tool: &geom,
                // The op's real tip for the solid law (M13.7).
                cutter: Some(cutter),
                mode,
                stock_top_z: st_local,
                clearance_z: hl.clearance,
                stock_to_leave: stl,
                gouge_tol: GOUGE_TOL,
                z_tol: Z_TOL,
                finish_tol: None,
                // Steel runs against the world path below.
                fixtures: &[],
                spindle: None,
                // #864: a source imported coarser than promised.
                model_excess: material.excess,
                file_tolerance: material.file_tolerance,
                rims: &rims,
                rim_top_z: None,
                // No envelope runs in a plane's frame (finish_tol None).
                lathe_axis: None,
                corner_reliefs: &relief_zones,
                // #3679: the plunge law reads world-Z axial descents;
                // a tilted plane's descents answer to its own entry
                // law, not to the column - so the law stays silent
                // here.
                plunge_stepdown: None,
                level_stepdown: None,
                thin_stock: None,
                cap_solids: &super::stock_top_law::cap_solids(cap_stock.as_deref(), &m_gen.facets), // #4816, #5645: the solids under the corner cap
            };
            let mut warns = verify::verify_bodies(&path, &ctx_plane, &m_gen.bodies);
            // #1091, #5448: the dive and law (c4)'s band, re-read in the plane's frame, the band on the turned stock itself.
            super::stock_top_law::acquit_both(&path, &ctx_plane, m_gen, stock_local.as_deref().filter(|_| stock_fidelity_known), super::stock_top_law::kerf_stock(judged_stock, &src, &material.facets).map(|t| f.local_facets(t)).as_deref().filter(|_| stock_fidelity_known), &mut warns);
            // #2121: a traverse at the plane's clearance, re-read under the
            // tool in the plane's frame; one that stands is named.
            let reread = super::clearance_stock::Reread { stock: stock_local.as_deref(), part: &m_gen.facets, fidelity_known: stock_fidelity_known, tool: &geom, clearance: hl.clearance, excess: m_gen.excess, under_plane: false };
            super::clearance_stock::acquit(&path, mode, &reread, None, &mut warns);
            let clearance_note = super::clearance_stock::note(&path, hl.clearance, st_local, true, &warns);
            // #2901: the first traverse, read along the plane's tool axis.
            // #2987: the table read where the tool can meet it.
            let over = super::first_traverse::Over { stock_top: st_local, fixtures: &fixture_boxes, names: &fixture_names, rotaries: super::first_traverse::rotaries_of(machine_rotaries.as_ref()), turned, clearance: hl.clearance, z_stroke };
            let table_note = super::first_traverse::judge(&path, &params, mill_order, Some(f), &over, &mut warns);
            let posed = super::first_traverse_posed::Posed { turn: posed_turn, rides: &rides, fixtures: &fixture_boxes, names: &fixture_names, clearance: hl.clearance, rotaries: super::first_traverse::rotaries_of(machine_rotaries.as_ref()) };
            super::first_traverse_posed::judge(&path, &params, Some(f), &posed, &mut warns);
            // The containment kinds' solid law (their verify runs without
            // the model - exact rims): the tool's own tip and stack swept
            // along every move against the part solid. The Section kinds
            // answer the same law inside `verify` (b2), real tip (M13.7).
            if depth_law == DepthLaw::Contain {
                contain_into(&mut warns, &path, &m_gen.facets, &cutter, depth_law, stl, material.excess, material.file_tolerance, &params, &thread_bores);
            }
            // #1603: the keep law in the plane's frame.
            let keep_local = (!keep_parts.is_empty()).then(|| f.local_facets(&keep_parts));
            if let Some(kept) = (depth_law == DepthLaw::Keep).then_some(&m_gen.facets).or(keep_local.as_ref().filter(|_| !parts_marked && !parts_holed && !parts_crossed)) {
                let start = warns.len();
                contain_into(&mut warns, &path, kept, &cutter, DepthLaw::Keep, stl, material.excess, material.file_tolerance, &params, &[]);
                super::keep_law::note_stock_chamfer_gouges(&params, part_solid, &mut warns[start..]);
            }
            // #1631: a hole kind off the stock, in the plane's frame.
            if let Some(kept) = keep_local.as_ref().filter(|_| parts_holed) {
                contain_into(&mut warns, &path, kept, &cutter, DepthLaw::Contain, stl, material.excess, material.file_tolerance, &params, &thread_bores);
            }
            // #1595: the mark law in the plane's frame - local path,
            // local part, the budget measured along the tool (#1607:
            // the setup's parts on a stock source).
            let mut path_world = path_world;
            path_world.notes.extend(clearance_note);
            path_world.notes.extend(table_note);
            let mark_part = (depth_law == DepthLaw::Mark).then_some(&m_gen.facets).or(keep_local.as_ref().filter(|_| parts_marked));
            if let Some(part) = mark_part {
                let marked = super::mark_law::mark_into(&mut warns, &path, part, &cutter, mark_budget, material.excess, material.file_tolerance);
                path_world.notes.extend(super::mark_law::notes(params.kind().info().label, marked, mark_budget, unit));
            }
            // #1621: the setup's other parts, in the plane's frame.
            if !neighbour_parts.is_empty() {
                contain_into(&mut warns, &path, &f.local_facets(&neighbour_parts), &cutter, DepthLaw::Keep, stl, material.excess, material.file_tolerance, &params, &[]);
            }
            warns.extend(workholding_warnings(
                &path_world,
                (&steel_geom, &holder),
                &fixture_boxes,
                &workholding,
                rotary_axis,
                spindle,
                mesh_steel,
            ));
            if let Some(spec) = &avoid_spec {
                let (av_warns, av_notes) = super::avoid::verify_avoid(&path, spec);
                if !av_notes.is_empty() {
                    drop_stay_clear_notes(&mut path_world.notes);
                }
                path_world.notes.extend(av_notes);
                warns.extend(av_warns);
            }
            // #3035 / #3380: Adaptive areas cut by Offset rings warn in a
            // tilted setup too, from the same helper as the untilted arm.
            // Read on the world path: tilting chords the arcs, so its move
            // index is the one the returned path carries.
            warns.extend(strategy_fallback(&path_world));
            Ok((path_world, warns))
        }
    }
}

pub(super) fn drop_stay_clear_notes(notes: &mut [String]) {
    for note in notes {
        if note.contains("; remaining path stays clear") {
            *note = note.replace("; remaining path stays clear", "");
        }
    }
}

/// The fixture laws (c2)/(d2) at generation, exactly as the post gate
/// runs them (`posting::fixture_problems`, M13.8 owed): the steel split
/// by whether it turns with the part, the spindle housing riding posed
/// rapids too. `all` is the unsplit list - empty means no steel this op
/// could strike at all (the machine-derived table included), and the
/// spindle band is never tested on its own. A fixed box loses a hit only
/// where the machine frame proves the move clear; the turning boxes keep
/// the path-frame verdict untouched. #339: `meshes` (the tagged models'
/// closed meshes, empty for a lathe's tool) then acquit the moves
/// (upright, posed or turned) a box flagged and its real steel does not meet
/// (`verify::mesh_refined` - the mesh never adds a hit).
#[allow(clippy::too_many_arguments)] // the gate's inputs + the meshes
fn workholding_warnings(
    path: &Toolpath,
    (geom, holder): (&crate::tools::ToolGeom, &camcraft_tools::holder_profile::HolderStack),
    all: &[crate::fixture::FixtureBox],
    (turning, fixed): &(Vec<crate::fixture::FixtureBox>, Vec<crate::fixture::FixtureBox>),
    axis: Option<verify::RotaryAxis>,
    spindle: Option<(f64, f64)>,
    meshes: &[crate::fixture::MeshedFixture],
) -> Vec<Warning> {
    if all.is_empty() {
        return Vec::new();
    }
    let wh = verify::Workholding { turning, fixed, axis };
    // The post gate's own per-op law (#339 slice 5): one law, one verdict.
    let warns = crate::fixture_struck::path_hits(path, (geom, holder), &wh, spindle, meshes);
    crate::fixture::log_mesh_refusals(meshes);
    warns
}

/// Sample spacing of the solid law along a vertical-plane arc, mm (every
/// other move is swept exactly): finer than any drill the catalog
/// carries.
const CONTAIN_STEP: f64 = 0.25;

/// Append the solid law's warnings that the region laws did not
/// already report, keeping the list's move order: the tool's own tip
/// and stack against the part solid at every sampled position, the
/// containment kinds' tessellated hole rims excused (`SolidLaw`) - the
/// round walls of the holes the op declares, measured about each hole's
/// own axis (#1205), never a flat, with the arc-sample widening on the
/// declared wall (#7027) - and a thread mill's `bores` their threads
/// (#1071).
#[allow(clippy::too_many_arguments)] // the path, the part, the cutter and the law's inputs
pub(super) fn contain_into(
    warns: &mut Vec<Warning>,
    path: &Toolpath,
    facets: &[Triangle],
    cutter: &verify::Cutter,
    law: DepthLaw,
    stl: f64,
    excess: f64,
    file_tolerance: bool,
    params: &OpParams,
    bores: &[verify::ThreadBore],
) {
    let law = verify::SolidLaw {
        step: CONTAIN_STEP,
        // #864: less a coarse model's excess, while that is honest.
        allow: verify::excess_floor_for(GOUGE_TOL, excess, file_tolerance).unwrap_or(GOUGE_TOL) + (-stl).max(0.0),
        hole_walls: law == DepthLaw::Contain,
    };
    let holes = match params {
        OpParams::Drill { holes, .. } | OpParams::Bore { holes, .. } | OpParams::Thread { holes, .. } => holes.as_slice(),
        _ => &[],
    };
    let walls: Vec<verify::HoleAxis> =
        holes.iter().map(|h| verify::HoleAxis::declared(h.xy.x, h.xy.y, h.radius, h.floor_z)).collect();
    for w in verify::solid_hits_threaded(path, facets, cutter, &law, &walls, bores) {
        if !warns.contains(&w) {
            warns.push(w);
        }
    }
}

/// The stock to leave every solid law reads for `params` (#1628: one
/// table, so the post's live re-judge of the kept parts reads the very
/// number generation did).
pub(crate) fn stock_to_leave_of(params: &OpParams) -> f64 {
    match params {
        OpParams::Face { .. }
        | OpParams::Probe { .. }
        // #1444: the undercut cuts to its wall and floor.
        | OpParams::SlotUndercut(_)
        | OpParams::PlasmaProfile(_) | OpParams::WaterjetProfile(_) | OpParams::LaserProfile(_)
        | OpParams::CenterPunch(_)
        | OpParams::WireContour(_)
        | OpParams::SinkerBurn(_)
        | OpParams::SinkerSideBurn(_)
        | OpParams::Trace { .. }
        | OpParams::VCarve { .. }
        // The engrave twin leaves no kerf shelf (M2.4 B), and the
        // chamfer cone owns its face outright - the ride IS the
        // finished surface, a leave number could only move the rest
        // verdict (the contour-rides' answer, spoken on a mill).
        | OpParams::Engrave { .. }
        | OpParams::Chamfer2D { .. }
        // The deburr cone owns its break outright, same grammar as
        // its 2D twin one row up: the ride IS the finished edge, and
        // a leave number could only move the rest verdict (M2.5 E B).
        | OpParams::Deburr { .. } | OpParams::MultiAxisDeburr { .. }
        | OpParams::Drill { .. }
        | OpParams::Finish3D { .. }
        // The 5-axis kinds leave no stock - the ball path is the
        // finish's path, and the pose adds no material law. The swarf
        // family included: lying WITH the flank changes what the
        // shank sees, not what the ball removes.
        | OpParams::Contour5D { .. }
        | OpParams::Parallel5D { .. }
        | OpParams::Swarf { .. }
        | OpParams::AdvancedSwarf { .. }
        // Rotary leaves no stock either: the posed path is the
        // finish's path, the axis fit adds no material law.
        | OpParams::RotaryContour { .. }
        | OpParams::RotaryParallel { .. }
        // Flow bends the lines, not the material law. The drive-curve
        // contour removes what the chain says, nothing more - the
        // ball's envelope at the curve's stations is the whole law.
        | OpParams::Flow5D { .. }
        | OpParams::MultiAxisContour { .. }
        // The flow band's passes are the same answer on the rotor's
        // own skin (#2826): a leave number could only move the rest
        // verdict.
        | OpParams::RotaryFlow { .. }
        // The guided passes are the same answer (#6462).
        | OpParams::RotaryGuided { .. }
        // Facing leaves no shelf: the ladder steps to the facing
        // plane and stops - the tolerance measures the finish, a
        // stock-to-leave number would only move the verdict (M5.2 A).
        // The finish ride is that answer on the skin: the tolerance
        // IS its chord budget, and a leave would only move the
        // verdict (M5.2 B).
        | OpParams::Facing { .. }
        // The finish plunge is the floor itself - the leave would
        // only move the rest verdict, and the verdict already reads
        // it (M5.2 C). Parting leaves nothing: the bar that stands
        // past the kerf is the scrap, and it goes.
        | OpParams::ProfileFinish { .. }
        | OpParams::GrooveFinish { .. }
        | OpParams::Part { .. }
        // Threading leaves no shelf either: the full-form pass owns
        // the whole wave, and the shallower rungs before it only
        // widen it - what stands is what the wave scan measures,
        // with nothing added to the floor (M5.2 D). The contour
        // rides own their skin outright: a chamfer and a taper are
        // finished by definition, and a multi-pass program ends ON
        // the profile - its leave is spent inside the ladder, not
        // standing outside the verdict (M5.2 E).
        | OpParams::Threading { .. }
        | OpParams::Chamfering { .. }
        | OpParams::TaperTurning { .. }
        | OpParams::MultiPassTurning { .. }
        // A crown plunge leaves no shelf either: the valley IS the
        // promise, and the deepest legal sink stands in it exactly -
        // a leave number could only move the rest verdict (M5.2 E2).
        // The bore ride owns its wall outright: the nose stands ON
        // the skin it offsets, and a leave would only move the
        // envelope's pass band (M5.2 F).
        | OpParams::FormTurning { .. }
        | OpParams::BoringTurning { .. }
        // The thread mill owns the wave outright: the helix ends ON
        // the major circle, and the infeed rungs before it only
        // widen it (M2.4 C) - the threading answer on a mill.
        | OpParams::Thread { .. } => 0.0,
        OpParams::Contour { stock_to_leave, .. }
        | OpParams::Pocket { stock_to_leave, .. }
        // The twins leave the pocket's shelf, same law (M2.4 A).
        | OpParams::Adaptive2D { stock_to_leave, .. }
        | OpParams::Offset2D { stock_to_leave, .. }
        | OpParams::Slot { stock_to_leave, .. }
        | OpParams::TrochoidalSlot { stock_to_leave, .. }
        // The circular ladder leaves the pocket's shelf, ring 0 eroded
        // off the wall by it (M2.4 B).
        | OpParams::Circular { stock_to_leave, .. }
        // The boring ride leaves the wall's own shelf: the rim
        // stands this far short of the model's circle (M2.4 C).
        | OpParams::Bore { stock_to_leave, .. }
        | OpParams::Pocket3D { stock_to_leave, .. }
        // The ladder is the one rotary that LEAVES a shelf on purpose:
        // the finishing kinds own the ledge under a column's last cut,
        // so the wrap reads this number as a radial wall (E2).
        | OpParams::RotaryOffset { stock_to_leave, .. }
        // The stamped ladder leaves the pocket's shelf, same law.
        | OpParams::MultiAxisRough { stock_to_leave, .. }
        // The rung ladder leaves a radial wall read as a distance to
        // the part - which is exactly what the scan measures
        // (M5.2 B): every feed point must stand nose+leave off.
        // The blade ladder leaves the same skin on the groove floor,
        // and the meridian verdict gates REST by exactly tol+leave
        // (M5.2 C).
        | OpParams::ProfileRough { stock_to_leave, .. }
        | OpParams::GrooveRough { stock_to_leave, .. } => *stock_to_leave,
    }
}

/// The tool above the ball, as stage F's dodge reads it: the same
/// stack `verify`'s law (c) measures the posted path against, built
/// here at the seam where the ToolDef's diameters halve to radii.
/// One builder for all three axis-law kinds, so the generator and the
/// post-time verifier can never disagree about what the shank is.
fn shank_of(tool: &crate::tools::Tool) -> crate::multiaxis::Shank {
    crate::multiaxis::Shank {
        flute_len: tool.flute_len,
        shank_r: tool.shank_d * 0.5,
        shank_len: tool.shank_len,
        holder_r: tool.holder_d * 0.5,
        holder_len: tool.holder_len,
    }
}
