//! Review compatibility and reciprocal wall checks for open contour sides (#4717).
//! Gate map: covers app::operation (contour_sketch, contour_chain_rows), app::commands.
//! Provenance: synthetic parallel/crossing lines and circular closed walls.

use super::*;
use super::review_direction::{entity_lines, four_mm_tool, placed_world, replace_drawing, Line2};

fn sorted_chains(world: &World) -> Vec<ChainId> {
    let (_, profile) = sketch::find(world, "edge").expect("profile");
    let mut chains: Vec<_> = profile.data.chains().all().map(|chain| chain.id()).collect();
    chains.sort_by_key(|id| id.to_string());
    chains
}

fn selected_op(chains: &[ChainId], params: OpParams) -> camcraft_app::schema::Operation {
    let mut op = operation_for("edge", chains[0], TOOL, params);
    op.src = SrcRef::Selection(chains.iter().map(|chain| GeoSel {
        entity: "edge".into(), feature: FeatureSel::SketchChain(*chain),
    }).collect());
    op
}

#[test]
fn parallel_unset_motion_is_unchanged_but_crossing_a_sided_wall_requires_its_own_operation() {
    for crossing in [false, true] {
        let unset = if crossing { ((20.0, -10.0), (20.0, 10.0)) }
            else { ((0.0, 3.0), (40.0, 3.0)) };
        let (dir, world, mut history, _) = placed_world(&format!("review-unset-neighbour-{crossing}"),
            &[(0.0, 0.0), (40.0, 0.0)]);
        four_mm_tool(&world, &mut history);
        replace_drawing(&world, &entity_lines(&[((0.0, 0.0), (40.0, 0.0)), unset]));
        let chains = sorted_chains(&world);
        assert_eq!(chains.len(), 2);
        let sided = *chains.iter().find(|chain| operation::chains_of(&world,
            &operation_for("edge", **chain, TOOL, stock_contour_params()))[0]
                .iter().all(|p| p.y.abs() < 1e-6)).expect("horizontal wall");
        for reversed_order in [false, true] {
            let mut picks = chains.clone();
            if reversed_order { picks.reverse(); }
            let baseline = selected_op(&picks, stock_contour_params());
            let baseline_path = operation::generate(&world, &baseline, "Unset baseline").expect("base centerlines").0;
            assert!(!baseline_path.moves.is_empty());
            let mut sided_params = sided_params("edge", sided, "left", false);
            if let OpParams::Contour { stock_to_leave, .. } = &mut sided_params { *stock_to_leave = 0.0; }
            let chosen = selected_op(&picks, sided_params);
            if crossing {
                let unset_chain = *chains.iter().find(|chain| **chain != sided).expect("unset crossing chain");
                let refused = operation::generate(&world, &chosen, "Conflicting mixed paths")
                    .expect_err("an unset cut cannot cross another chain's explicit sided wall");
                let at = refused.location().expect("the refusal must mark the crossing");
                assert!((at.x - 20.0).abs() < 1e-6 && at.y.abs() < 1e-6, "marker on the wall: {at:?}");
                let ghost = refused.ghost().expect("the refused moves must show");
                // Chains cut in pick order: an earlier sided path must show too.
                let sided_shown = ghost.moves().iter().any(|m| m.kind == MoveKind::Feed
                    && (m.from.y - 2.0).abs() < 1e-6 && (m.to.y - 2.0).abs() < 1e-6);
                assert_eq!(sided_shown, picks[0] == sided, "only a path generated earlier can show");
                assert!(ghost.moves().iter().any(|m| m.kind == MoveKind::Feed && (m.from.x - 20.0).abs() < 1e-6
                    && (m.to.x - 20.0).abs() < 1e-6), "the refused unset path must show");
                let error = refused.to_string();
                assert!(error.contains(&label(&world, "edge", sided))
                    && error.contains(&label(&world, "edge", unset_chain)), "both conflicting chains must be named: {error}");
                assert!(error.contains("wall") && (error.contains("enters") || error.contains("clear")), "{error}");
                assert!(error.contains("own operation"), "the user must be told how to keep the independent centerline cut: {error}");
                let solo = operation_for("edge", unset_chain, TOOL, stock_contour_params());
                let path = operation::generate(&world, &solo, "Independent unset operation")
                    .expect("an all-unset operation retains the established centerline behavior").0;
                let before: Vec<_> = baseline_path.moves.iter().filter(|m| m.kind == MoveKind::Feed
                    && (m.from.x - 20.0).abs() < 1e-6 && (m.to.x - 20.0).abs() < 1e-6).cloned().collect();
                let after: Vec<_> = path.moves.iter().filter(|m| m.kind == MoveKind::Feed).cloned().collect();
                assert!(!before.is_empty());
                assert_eq!(after, before, "the solo unset main cut must be unchanged");
                continue;
            }
            let path = operation::generate(&world, &chosen, "Separated mixed paths").expect("a parallel unset cut is not a protected wall").0;
            assert!(!path.moves.is_empty());
            let is_unset = |m: &&camcraft_app::cl::Move| matches!(m.kind, MoveKind::Feed | MoveKind::Plunge)
                && if crossing { (m.from.x - 20.0).abs() < 1e-6 && (m.to.x - 20.0).abs() < 1e-6 }
                else { (m.from.y - 3.0).abs() < 1e-6 && (m.to.y - 3.0).abs() < 1e-6 };
            let before: Vec<_> = baseline_path.moves.iter().filter(is_unset).cloned().collect();
            let after: Vec<_> = path.moves.iter().filter(is_unset).cloned().collect();
            assert!(!before.is_empty(), "the unchanged unset feed control must not be empty");
            assert!(before.iter().any(|m| m.kind == MoveKind::Feed));
            assert!(before.iter().any(|m| m.kind == MoveKind::Plunge));
            assert_eq!(after, before, "unset feeds and plunges stay byte-for-byte unchanged; inter-chain rapids are not its own cutting motion");
        }
        std::fs::remove_dir_all(dir).expect("remove fixture");
    }
}

#[test]
fn tiny_supported_cutter_refuses_crossing_sided_walls_and_cuts_separated_controls() {
    for crossing in [false, true] {
        let (dir, world, mut history, _) = placed_world(&format!("review-tiny-cutter-{crossing}"),
            &[(0.0, 0.0), (40.0, 0.0)]);
        let mut tiny = catalog().into_iter().find(|(name, _)| *name == TOOL).expect("base tool").1;
        tiny.diameter = 0.016;
        tiny.corner_r = 0.0;
        run(&world, &mut history, AddTool::new(&world, "Tiny", tiny), "supported tiny end mill");
        let other = if crossing { ((20.0, -10.0), (20.0, 10.0)) }
            else { ((0.0, 1.0), (40.0, 1.0)) };
        replace_drawing(&world, &entity_lines(&[((0.0, 0.0), (40.0, 0.0)), other]));
        let chains = sorted_chains(&world);
        assert_eq!(chains.len(), 2);
        let mut params = sided_params("edge", chains[0], "left", false);
        if let OpParams::Contour { chain_overrides, bottom_z, stepdown, tolerance, stock_to_leave, .. } = &mut params {
            *bottom_z = Height::fixed(9.999);
            *stepdown = 0.001;
            *tolerance = 0.00001;
            *stock_to_leave = 0.0;
            *chain_overrides = chains.iter().map(|chain| ChainOverride { entity: "edge".into(), chain: *chain,
                side: Some(ChainSide::Left), reverse: false }).collect();
        }
        let mut op = selected_op(&chains, params);
        op.tool = "Tiny".into();
        let result = operation::generate(&world, &op, "Tiny sided cuts");
        if crossing {
            let error = result.expect_err("0.008mm requested clearance cannot permit actual centerline contact").to_string();
            assert!(chains.iter().all(|chain| error.contains(&label(&world, "edge", *chain))), "both chains: {error}");
            assert!(error.contains("wall") && (error.contains("clear") || error.contains("enters") || error.contains("cross")), "{error}");
        } else {
            let (path, _) = result.expect("the supported tiny tool still cuts separated walls");
            let feeds: Vec<_> = path.moves.iter().filter(|m| m.kind == MoveKind::Feed
                && (m.from.z - 9.999).abs() < 1e-6 && (m.to.z - 9.999).abs() < 1e-6).collect();
            assert!(feeds.len() >= 2);
            for y in [0.008, 1.008] {
                assert!(feeds.iter().any(|m| (m.from.y - y).abs() < 1e-6
                    && (m.to.y - y).abs() < 1e-6 && (m.to.x - m.from.x).abs() > 39.9), "missing full tiny-tool cut at Y{y}: {feeds:?}");
            }
        }
        std::fs::remove_dir_all(dir).expect("remove fixture");
    }
}

#[test]
fn a_sided_curve_too_large_for_the_wall_check_refuses_by_name_and_a_normal_arc_cuts() {
    for oversized in [true, false] {
        let (dir, world, mut history, _) = placed_world(&format!("review-large-arc-{oversized}"),
            &[(0.0, 0.0), (40.0, 0.0)]);
        four_mm_tool(&world, &mut history);
        // R10000 over half a turn reaches the sampler's 1024-step cap, where
        // its chords stand about 0.0118 mm inside the drawn arc.
        let (cx, cy, r) = if oversized { (0.0, -10000.0, 10000.0) } else { (20.0, 0.0, 15.0) };
        let empty = entity_lines(&[]);
        let head = empty.strip_suffix("0\nENDSEC\n0\nEOF\n").expect("DXF tail");
        replace_drawing(&world, &format!(
            "{head}0\nARC\n8\nedge\n10\n{cx}\n20\n{cy}\n40\n{r}\n50\n0\n51\n180\n0\nENDSEC\n0\nEOF\n"));
        let chains = sorted_chains(&world);
        assert_eq!(chains.len(), 1);
        let op = operation_for("edge", chains[0], TOOL, sided_params("edge", chains[0], "right", false));
        let result = operation::generate(&world, &op, "Sided arc");
        if oversized {
            let error = result.expect_err("a wall its chords cannot prove must refuse").to_string();
            assert!(error.contains(&label(&world, "edge", chains[0])), "{error}");
            assert!(error.contains("too large for the wall check"), "{error}");
            assert!(operation::chains_of(&world, &op).is_empty(), "a refused wall must not preview a ride");
        } else {
            let (path, _) = result.expect("an ordinary sided arc still cuts");
            // Right of a counterclockwise arc is outside it: R15 plus the 2 mm cutter radius.
            let feeds: Vec<_> = path.moves.iter().filter(|m| m.kind == MoveKind::Feed
                && (m.from.z - 8.0).abs() < 1e-6 && (m.to.z - 8.0).abs() < 1e-6).collect();
            assert!(!feeds.is_empty(), "the arc must cut at full depth");
            assert!(feeds.iter().flat_map(|m| [m.from, m.to])
                .all(|q| ((q.x - 20.0).hypot(q.y) - 17.0).abs() < 0.01), "every feed must ride R17: {feeds:?}");
            // The ride's ends are offset from its end chords, about 0.012 mm along the arc.
            for x in [3.0, 37.0] {
                assert!(feeds.iter().flat_map(|m| [m.from, m.to])
                    .any(|q| (q.x - x).abs() < 0.01 && q.y.abs() < 0.05), "the cut must reach X{x} Y0: {feeds:?}");
            }
            // The lower half of R17 shares those ends, so read inside the moves too.
            let chords: Vec<_> = feeds.iter().flat_map(|m| m.segments3(0.001)).collect();
            assert!(chords.iter().all(|(a, b)| a.y > -0.05 && b.y > -0.05), "only the upper half may cut: {feeds:?}");
            assert!(chords.iter().any(|(a, b)| a.x.min(b.x) <= 20.0 && a.x.max(b.x) >= 20.0
                && (a.y - 17.0).abs() < 0.05 && (b.y - 17.0).abs() < 0.05), "the cut must pass X20 Y17: {feeds:?}");
            assert_eq!(operation::chains_of(&world, &op).len(), 1);
        }
        std::fs::remove_dir_all(dir).expect("remove fixture");
    }
}
#[test]
fn closed_inside_and_outside_paths_must_clear_sided_walls_with_nonempty_controls() {
    // Inside, the tool plunges near (20.24, 1.99), then feeds to the R6 ring near (19.95, -6).
    // No line across X18..22 clears the plunge, feed and ring by 2 mm. X22.8 clears each by 2.5 mm.
    let across = |y: f64| [(18.0, y), (22.0, y)];
    for (inside, cases) in [(false, vec![(across(-15.0), false), (across(-11.0), true)]),
        (true, vec![([(22.8, -2.0), (22.8, 2.0)], false), (across(3.2), true), (across(-5.0), true),
            (across(0.0), true)])] {
        for (case, (wall, blocked)) in cases.into_iter().enumerate() {
            let (dir, world, mut history, _) =
                placed_world(&format!("review-reciprocal-{inside}-{case}"), &wall);
            four_mm_tool(&world, &mut history);
            let lines = entity_lines(&[(wall[0], wall[1])]);
            let head = lines.strip_suffix("0\nENDSEC\n0\nEOF\n").expect("DXF tail");
            replace_drawing(&world, &format!("{head}0\nCIRCLE\n8\nring\n10\n20\n20\n0\n40\n8\n0\nENDSEC\n0\nEOF\n"));
            let (_, profile) = sketch::find(&world, "edge").expect("profile");
            let open = profile.data.chains().all().find(|chain| !chain.is_closed()).expect("open").id();
            let closed = profile.data.chains().all().find(|chain| chain.is_closed()).expect("circle").id();
            let mut params = sided_params("edge", open, if inside { "left" } else { "right" }, false);
            if let OpParams::Contour { chain_overrides, .. } = &mut params {
                chain_overrides.push(ChainOverride { entity: "edge".into(), chain: closed,
                    side: Some(if inside { ChainSide::Inside } else { ChainSide::Outside }), reverse: false });
            }
            let op = selected_op(&[open, closed], params);
            let result = operation::generate(&world, &op, "Closed path beside sided wall");
            if blocked {
                let error = result.expect_err("the closed path must honor the sided wall too").to_string();
                assert!(error.contains(&label(&world, "edge", closed)), "the closed cut must be named: {error}");
                assert!(error.contains(&label(&world, "edge", open)), "the sided wall must be named: {error}");
                assert!(error.to_lowercase().contains("wall")
                    && (error.to_lowercase().contains("clear") || error.to_lowercase().contains("enter")), "{error}");
            } else {
                let (path, _) = result.expect("separated closed and sided cuts are valid");
                let feeds: Vec<_> = path.moves.iter().filter(|m| m.kind == MoveKind::Feed).collect();
                assert!(!feeds.is_empty());
                assert!(feeds.iter().any(|m| m.arc.is_some()), "closed circle must actually cut");
                // The ride stands at X20.8 inside and Y-17 outside. The feed to the ring is on neither.
                assert!(feeds.iter().any(|m| m.arc.is_none() && if inside {
                    (m.from.x - 20.8).abs().max((m.to.x - 20.8).abs()) < 1e-6 && (m.to.y - m.from.y).abs() > 3.9
                } else {
                    (m.from.y + 17.0).abs().max((m.to.y + 17.0).abs()) < 1e-6 && (m.to.x - m.from.x).abs() > 3.9
                }), "open main pass must actually cut");
                let gap = super::review_safety::cut_gap(&path.moves, &wall);
                assert!(gap >= 1.99, "inside={inside}: an entry, link or pass comes {gap} mm from the sided wall");
            }
            std::fs::remove_dir_all(dir).expect("remove fixture");
        }
    }
}
fn lines_and_circles(lines: &[Line2], circles: &[(f64, f64, f64)]) -> String {
    let text = entity_lines(lines);
    let mut text = text.strip_suffix("0\nENDSEC\n0\nEOF\n").expect("DXF tail").to_owned();
    for (x, y, r) in circles {
        text.push_str(&format!("0\nCIRCLE\n8\nring\n10\n{x}\n20\n{y}\n40\n{r}\n"));
    }
    text.push_str("0\nENDSEC\n0\nEOF\n");
    text
}

/// #9675: a circle beside an open line asks on Auto, so its side is stated.
fn outside(mut params: OpParams) -> OpParams {
    if let OpParams::Contour { side, .. } = &mut params { *side = Side::Outside; }
    params
}

fn open_and_closed(world: &World) -> (ChainId, Vec<ChainId>) {
    let (_, profile) = sketch::find(world, "edge").expect("profile");
    let chains = profile.data.chains();
    let open = chains.all().find(|chain| !chain.is_closed()).expect("open").id();
    (open, chains.all().filter(|chain| chain.is_closed()).map(|chain| chain.id()).collect())
}

#[test]
fn a_distant_capped_circle_leaves_a_sided_line_alone_and_a_near_one_refuses_in_both_pick_orders() {
    // An R3000 circle reaches the sampler's cap, where its chords stand about
    // 0.0141 mm inside it. That is only a reason to refuse a cut near it.
    for near in [false, true] {
        let x = if near { 3001.0 } else { 3010.0 };
        let (dir, world, mut history, _) = placed_world(&format!("review-capped-circle-{near}"),
            &[(0.0, 0.0), (40.0, 0.0)]);
        four_mm_tool(&world, &mut history);
        replace_drawing(&world, &lines_and_circles(&[((x, 0.0), (x + 40.0, 0.0))], &[(0.0, 0.0, 3000.0)]));
        let (open, closed) = open_and_closed(&world);
        assert_eq!(closed.len(), 1);
        for picks in [[open, closed[0]], [closed[0], open]] {
            let op = selected_op(&picks, outside(sided_params("edge", open, "left", false)));
            let preview = operation::chains_of(&world, &op);
            let result = operation::generate(&world, &op, "Line beside a capped circle");
            if near {
                assert!(preview.is_empty(), "a refused ride must not preview: {preview:?}");
                let error = result.expect_err("a closed wall in the way still refuses").to_string();
                assert!(picks.iter().all(|chain| error.contains(&label(&world, "edge", *chain))), "both chains: {error}");
                assert!(error.contains("enters the whole selected wall"), "{error}");
            } else {
                assert_eq!(preview.len(), 1, "the sided ride must preview");
                let (path, _) = result.expect("10 mm away, the circle cannot block the line");
                let feeds: Vec<_> = path.moves.iter().filter(|m| m.kind == MoveKind::Feed).collect();
                assert!(feeds.iter().any(|m| (m.from.y - 2.0).abs() < 1e-6 && (m.to.y - 2.0).abs() < 1e-6
                    && (m.to.x - m.from.x).abs() > 39.9), "the sided line must cut");
                assert!(feeds.iter().any(|m| m.to.x < 0.0 && (m.to.x.hypot(m.to.y) - 3002.0).abs() < 0.1),
                    "the circle must cut outside, on its far side too");
            }
        }
        std::fs::remove_dir_all(dir).expect("remove fixture");
    }
}

#[test]
fn a_refused_closed_pass_names_its_only_loop_or_says_it_is_a_group() {
    for grouped in [false, true] {
        let (dir, world, mut history, open) = placed_world(&format!("review-group-name-{grouped}"),
            &[(18.0, -11.0), (22.0, -11.0)]);
        four_mm_tool(&world, &mut history);
        let mut circles = vec![(20.0, 0.0, 8.0)];
        if grouped { circles.push((50.0, 0.0, 8.0)); }
        // The circles are a profile of their own, which has no open line, so Auto gives their sides
        // (#9675). They have no rows, so they keep these sides and cut in one pass.
        let rings = lines_and_circles(&[], &circles);
        run(&world, &mut history, ImportDxf::from_bytes(&world, None, "rings.dxf", rings.as_bytes(), &DxfOptions::default()), "circles");
        let (entity, profile) = sketch::find(&world, "rings").expect("circles");
        let at = model::transform_of(&world, &sketch::find(&world, "edge").expect("line").0).expect("placed");
        model::set_transform(&world, &entity, at);
        let closed: Vec<_> = profile.data.chains().closed.iter().map(|chain| chain.id).collect();
        assert_eq!(closed.len(), circles.len());
        let mut op = selected_op(&[open], sided_params("edge", open, "right", false));
        let SrcRef::Selection(picks) = &mut op.src else { unreachable!() };
        picks.extend(closed.iter().map(|chain| GeoSel { entity: "rings".into(), feature: FeatureSel::SketchChain(*chain) }));
        let error = operation::generate(&world, &op, "Closed pass beside a sided wall")
            .expect_err("the closed pass enters the sided wall").to_string();
        assert!(error.contains(&label(&world, "edge", open)), "the wall must be named: {error}");
        assert_eq!(error.contains("closed sketch loops cut as one group"), grouped, "{error}");
        if !grouped {
            assert!(error.contains(&label(&world, "rings", closed[0])), "the only loop must be named: {error}");
        }
        std::fs::remove_dir_all(dir).expect("remove fixture");
    }
}

#[test]
fn a_sided_lead_into_a_closed_wall_is_refused_and_a_shorter_one_cuts() {
    // The circle's own inside pass is far from the open line, and so is the
    // line's nominal ride at Y-25. Only the sided path's lead can reach the circle.
    for (length, blocked) in [(9.0, true), (3.0, false)] {
        let (dir, world, mut history, _) = placed_world(&format!("review-lead-closed-{blocked}"),
            &[(23.0, -27.0), (27.0, -27.0)]);
        four_mm_tool(&world, &mut history);
        replace_drawing(&world, &lines_and_circles(&[((23.0, -27.0), (27.0, -27.0))], &[(25.0, 0.0, 15.0)]));
        let (open, closed) = open_and_closed(&world);
        assert_eq!(closed.len(), 1);
        let mut params = sided_params("edge", open, "left", false);
        if let OpParams::Contour { chain_overrides, lead, .. } = &mut params {
            chain_overrides.push(ChainOverride { entity: "edge".into(), chain: closed[0],
                side: Some(ChainSide::Inside), reverse: false });
            *lead = Lead::Perpendicular { length };
        }
        for picks in [[open, closed[0]], [closed[0], open]] {
            let op = selected_op(&picks, params.clone());
            assert_eq!(operation::chains_of(&world, &op).len(), 1, "the nominal ride itself is clear");
            let result = operation::generate(&world, &op, "Sided lead beside a closed wall");
            if blocked {
                let error = result.expect_err("the sided lead enters the closed wall").to_string();
                assert!(error.contains(&format!("{}: a plunge, lead,", label(&world, "edge", open))),
                    "the sided path must be the one refused: {error}");
                assert!(error.contains(&format!("wall of {};", label(&world, "edge", closed[0]))),
                    "the closed wall must be named: {error}");
            } else {
                let (path, _) = result.expect("a short lead clears the closed wall");
                let feeds: Vec<_> = path.moves.iter().filter(|m| m.kind == MoveKind::Feed
                    && (m.from.z - 8.0).abs() < 1e-6 && (m.to.z - 8.0).abs() < 1e-6).collect();
                assert!(feeds.iter().any(|m| (m.from.y + 25.0).abs() < 1e-6 && (m.to.y + 25.0).abs() < 1e-6
                    && (m.to.x - m.from.x).abs() > 3.9), "the sided line must cut: {feeds:?}");
                assert!(feeds.iter().any(|m| (m.from.y - m.to.y).abs() > 2.9 && m.from.y.max(m.to.y) < -21.0),
                    "the requested lead must remain: {feeds:?}");
                assert!(feeds.iter().any(|m| m.arc.is_some()
                    && ((m.to.x - 25.0).hypot(m.to.y) - 13.0).abs() < 0.01), "the circle must cut inside: {feeds:?}");
            }
        }
        std::fs::remove_dir_all(dir).expect("remove fixture");
    }
}

fn status(world: &World, name: &str) -> OpStatus {
    operation::status_of(world, &model::find_by_name(world, name).expect("operation"))
}

fn saved_operation(world: &World, name: &str) -> camcraft_app::schema::Operation {
    model::operation_of(world, &model::find_by_name(world, name).expect("operation")).expect("operation data")
}

#[test]
fn a_redraw_too_small_to_change_a_chain_id_stales_sided_work_only_and_then_refuses() {
    // IDs round to 1e-6 mm. Each redraw keeps both IDs but takes the unset cut
    // from 1.9900002 to 1.9899998 mm off the sided wall, under the 1.99 limit.
    // First the sided wall moves, then its unset neighbor.
    for (tag, before, after) in [("wall", (-0.0000002, 1.99), (0.0000002, 1.99)),
        ("neighbor", (0.0, 1.9900002), (0.0, 1.9899998))] {
        for reversed in [false, true] {
            let (dir, world, mut history, _) = placed_world(&format!("review-exact-{tag}-{reversed}"),
                &[(0.0, 0.0), (40.0, 0.0)]);
            four_mm_tool(&world, &mut history);
            let drawing = |(wall, unset): (f64, f64)| entity_lines(&[
                ((0.0, wall), (40.0, wall)), ((0.0, unset), (40.0, unset)),
            ]);
            replace_drawing(&world, &drawing(before));
            let chains = sorted_chains(&world);
            assert_eq!(chains.len(), 2);
            let sided = *chains.iter().find(|chain| operation::chains_of(&world,
                &operation_for("edge", **chain, TOOL, stock_contour_params()))[0]
                    .iter().all(|q| q.y.abs() < 1e-6)).expect("wall");
            // The lines are open runs, so each is picked by itself (#9574), in both orders.
            let mut picks = chains.clone();
            if reversed { picks.reverse(); }
            let source = selected_op(&picks, stock_contour_params()).src;
            for (name, params) in [("Plain", stock_contour_params()),
                ("Cut", sided_params("edge", sided, "left", false))] {
                run(&world, &mut history, CreateOperation::new(&world, name, TOOL, source.clone(), params), "create");
                run(&world, &mut history, GenerateOperation::new(&world, name), "generate");
                assert_eq!(status(&world, name), OpStatus::Ok, "{tag}: {name} must generate first");
            }
            let plain = saved_operation(&world, "Plain").stamp;
            assert!(plain.is_some());
            for (redraw, cut) in [(before, OpStatus::Ok), (after, OpStatus::Stale)] {
                replace_drawing(&world, &drawing(redraw));
                assert_eq!(sorted_chains(&world), chains, "{tag}: the redraw must keep both chain IDs");
                let file = dir.join("redrawn.camproj");
                project::save(&world, &file).expect("save");
                let reopened = new_world();
                project::load(&reopened, &file).expect("reopen");
                for current in [&world, &reopened] {
                    assert_eq!(status(current, "Cut"), cut, "{tag}, reversed={reversed}: sided status after {redraw:?}");
                    assert_eq!(status(current, "Plain"), OpStatus::Ok, "an operation with no side stays current");
                    assert_eq!(saved_operation(current, "Plain").stamp, plain);
                }
            }
            let error = operation::generate(&world, &saved_operation(&world, "Cut"), "Cut")
                .expect_err("the redrawn lines are closer than the limit").to_string();
            assert!(chains.iter().all(|chain| error.contains(&label(&world, "edge", *chain))), "both chains: {error}");
            assert!(error.contains("enters the whole selected wall"), "{error}");
            std::fs::remove_dir_all(dir).expect("remove fixture");
        }
    }
}
