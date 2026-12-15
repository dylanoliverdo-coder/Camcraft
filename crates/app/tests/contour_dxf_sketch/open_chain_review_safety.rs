//! Whole-wall open-side lead and input checks (#4717).
//! Gate map: app::operation (contour_sketch, material_region), app::stock_sim.
//! Provenance: synthetic U walls, overlapping runs and existing stock simulation.

use super::*;
use super::review_direction::{four_mm_tool, placed_world};

fn named_refusal(world: &World, chain: ChainId, params: OpParams, cause: &str) {
    let op = operation_for("edge", chain, TOOL, params);
    let error = operation::generate(world, &op, "Invalid sided wall")
        .expect_err("unsafe sided wall must refuse, never connect through its own material")
        .to_string();
    assert!(error.contains(&label(world, "edge", chain)), "{error}");
    let lower = error.to_lowercase();
    assert!(lower.contains("sided wall") && if cause == "retrace" {
        lower.contains("retraces") || lower.contains("doubles back")
    } else { lower.contains("touches itself") || lower.contains("crosses") }, "{error}");
    assert!(operation::chains_of(world, &op).is_empty(), "preview must not advertise an invalid sided ride");
}

#[test]
fn retraced_and_self_touching_sided_walls_refuse_in_generation_and_preview() {
    for (tag, points) in [
        ("retrace", vec![(0.0, 0.0), (32.0, 0.0), (16.0, 0.0)]),
        ("touch", vec![(0.0, 0.0), (24.0, 0.0), (24.0, 20.0),
            (12.0, 0.0), (12.0, -15.0)]),
    ] {
        let (dir, world, mut history, chain) = edge_world(&format!("review-{tag}"), &points);
        four_mm_tool(&world, &mut history);
        for side in ["left", "right"] {
            named_refusal(&world, chain, sided_params("edge", chain, side, false), tag);
        }
        std::fs::remove_dir_all(dir).expect("remove fixture");
    }
}

#[test]
fn redundant_collinear_vertex_keeps_a_simple_sided_wall() {
    let (dir, world, mut history, chain) = edge_world("review-collinear-control",
        &[(0.0, 0.0), (16.0, 0.0), (32.0, 0.0)]);
    four_mm_tool(&world, &mut history);
    let op = operation_for("edge", chain, TOOL, sided_params("edge", chain, "left", false));
    let (path, _) = operation::generate(&world, &op, "Collinear control").expect("redundant vertex is not a fold");
    assert!(!path.moves.is_empty());
    let preview = operation::chains_of(&world, &op);
    assert_eq!(preview.len(), 1);
    assert!(preview[0].len() >= 2);
    let feeds: Vec<_> = path.moves.iter().filter(|m| m.kind == MoveKind::Feed).collect();
    assert!(!feeds.is_empty());
    assert!(feeds.iter()
        .all(|m| (m.from.y - 2.0).abs() < 1e-6 && (m.to.y - 2.0).abs() < 1e-6));
    std::fs::remove_dir_all(dir).expect("remove fixture");
}

/// The closest any cutting move below the stock top (Z10) comes to a drawn
/// wall, in plan, sampled every 0.1 mm or less along each chord.
pub(super) fn cut_gap(moves: &[camcraft_app::cl::Move], wall: &[(f64, f64)]) -> f64 {
    let mut gap = f64::INFINITY;
    for (a, b) in moves.iter().filter(|m| m.kind != MoveKind::Rapid && m.from.z.min(m.to.z) < 10.0 - 1e-6)
        .flat_map(|m| m.segments3(0.0005)) {
        let steps = ((b.x - a.x).hypot(b.y - a.y) / 0.1).ceil().max(1.0) as usize;
        for step in 0..=steps {
            let t = step as f64 / steps as f64;
            let (x, y) = (a.x + t * (b.x - a.x), a.y + t * (b.y - a.y));
            for leg in wall.windows(2) {
                let (dx, dy) = (leg[1].0 - leg[0].0, leg[1].1 - leg[0].1);
                let along = (((x - leg[0].0) * dx + (y - leg[0].1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
                gap = gap.min((x - leg[0].0 - along * dx).hypot(y - leg[0].1 - along * dy));
            }
        }
    }
    gap
}

fn lead_case(name: &str, amount: f64) -> Lead {
    match name {
        "perpendicular" => Lead::Perpendicular { length: amount },
        "arc" => Lead::Arc { radius: amount },
        "tangential" => Lead::Tangential { radius: amount },
        "linear" => Lead::Linear { length: amount },
        _ => Lead::None,
    }
}

#[test]
fn u_wall_short_leads_preserve_stock_beyond_the_far_leg_in_both_cutting_directions() {
    for kind in ["none", "linear", "perpendicular", "arc", "tangential"] {
        for climb in [false, true] {
            let (dir, world, mut history, chain) = placed_world(
                &format!("review-safe-u-{kind}-{climb}"), &[(0.0, 20.0), (0.0, 0.0), (12.0, 0.0), (12.0, 30.0)]);
            four_mm_tool(&world, &mut history);
            let mut params = sided_params("edge", chain, "left", false);
            if let OpParams::Contour { lead, climb: c, .. } = &mut params {
                *lead = lead_case(kind, 1.0);
                *c = climb;
            }
            run(&world, &mut history, CreateOperation::new(&world, "Cut", TOOL,
                source("edge", chain), params), "create safe U");
            run(&world, &mut history, GenerateOperation::new(&world, "Cut"), "generate safe U");
            let path = cached_path(&world, "Cut");
            let feeds: Vec<_> = path.moves.iter().filter(|m| m.kind == MoveKind::Feed
                && (m.from.z - 8.0).abs() < 1e-6 && (m.to.z - 8.0).abs() < 1e-6).collect();
            assert!(!feeds.is_empty(), "the short-lead control must actually cut at full depth");
            for x in [2.0, 10.0] {
                assert!(feeds.iter().any(|m| (m.from.x - x).abs() < 0.01
                    && (m.to.x - x).abs() < 0.01 && (m.to.y - m.from.y).abs() > 10.0),
                    "main U leg at X{x} must cut at Z8: {feeds:?}");
            }
            if kind != "none" {
                let has_lead = feeds.iter().any(|m| match kind {
                    "linear" => (m.to.y - m.from.y).abs() > 0.9
                        && (m.to.y - m.from.y).abs() < 1.1
                        && (m.from.y.max(m.to.y) > 30.5
                            || ((m.from.x - 2.0).abs() < 0.01 && m.from.y.max(m.to.y) > 20.5)),
                    "perpendicular" => (m.to.x - m.from.x).abs() > 0.9
                        && (m.to.x - m.from.x).abs() < 1.1
                        && ((m.to.y - 20.0).abs() < 0.01 || (m.to.y - 30.0).abs() < 0.01),
                    "arc" | "tangential" => m.arc.is_some_and(|arc|
                        (arc.radius_sweep(m.from, m.to).0 - 1.0).abs() < 0.01),
                    _ => false,
                });
                assert!(has_lead, "{kind}, climb={climb}: requested nonzero lead cannot silently disappear");
            }
            let sim = simulate_document(&world).expect("simulate safe U leads");
            let removed: Vec<_> = sim.surface.verts.iter().filter(|p| p.x > 1.0 && p.x < 3.0
                && p.y > 8.0 && p.y < 16.0).collect();
            assert!(!removed.is_empty(), "cut-side witness must sample the real main pass");
            assert!(removed.iter().any(|p| (p.z - 8.0).abs() < 0.2),
                "the U must remove stock to full depth: {removed:?}");
            let beyond: Vec<_> = sim.surface.verts.iter().filter(|p| p.x > 14.2 && p.x < 18.0
                && p.y > 19.0 && p.y < 21.0).collect();
            assert!(!beyond.is_empty(), "far-leg stock probe must sample material");
            assert!(beyond.iter().all(|p| (p.z - 10.0).abs() < 0.2), "{kind}, climb={climb}: {beyond:?}");
            std::fs::remove_dir_all(dir).expect("remove fixture");
        }
    }
}

#[test]
fn u_wall_long_crossing_leads_refuse_by_chain_name_in_both_cutting_directions() {
    for (kind, amount) in [("perpendicular", 16.0), ("arc", 10.0), ("tangential", 8.0)] {
        for climb in [false, true] {
            let (dir, world, mut history, chain) = edge_world(
                &format!("review-unsafe-u-{kind}-{climb}"), &[(0.0, 20.0), (0.0, 0.0), (12.0, 0.0), (12.0, 30.0)]);
            four_mm_tool(&world, &mut history);
            let mut params = sided_params("edge", chain, "left", false);
            if let OpParams::Contour { lead, climb: c, .. } = &mut params {
                // R10's quarter-circle reaches the far leg's endpoint;
                // a much larger quarter-circle could pass above that endpoint.
                // A tangential lead is a half circle: R8 at the short leg's
                // end crosses the far leg at drawn Y27.75, below its Y30 end.
                // R16 passes over it; the next test cuts that one.
                *lead = lead_case(kind, amount);
                *c = climb;
            }
            let op = operation_for("edge", chain, TOOL, params);
            let error = operation::generate(&world, &op, "Long crossing lead")
                .expect_err("lead footprint must not cross the opposite U leg").to_string();
            assert!(error.contains(&label(&world, "edge", chain)), "{kind}: {error}");
            assert!(error.contains("plunge, lead, extension or main pass enters the whole selected wall"), "{error}");
            std::fs::remove_dir_all(dir).expect("remove fixture");
        }
    }
}

#[test]
fn u_wall_long_tangential_leads_that_pass_over_the_leg_ends_keep_the_wall_clearance() {
    let wall = [(0.0, 20.0), (0.0, 0.0), (12.0, 0.0), (12.0, 30.0)];
    for climb in [false, true] {
        let (dir, world, mut history, chain) = placed_world(&format!("review-over-u-{climb}"), &wall);
        four_mm_tool(&world, &mut history);
        let mut params = sided_params("edge", chain, "left", false);
        if let OpParams::Contour { lead, climb: c, .. } = &mut params {
            *lead = lead_case("tangential", 16.0);
            *c = climb;
        }
        let op = operation_for("edge", chain, TOOL, params);
        let (path, _) = operation::generate(&world, &op, "Long clear leads")
            .expect("the R16 half circles stay 2 mm from the wall");
        let leads = path.moves.iter().filter(|m| m.kind == MoveKind::Feed
            && m.arc.is_some_and(|arc| (arc.radius_sweep(m.from, m.to).0 - 16.0).abs() < 0.01)).count();
        assert_eq!(leads, 2, "both requested leads must be cut: {:?}", path.moves);
        // Radius 2 less the 0.01 mm grazing allowance.
        let gap = cut_gap(&path.moves, &wall);
        assert!((1.99..2.001).contains(&gap), "climb={climb}: closest cut to the wall is {gap} mm");
        std::fs::remove_dir_all(dir).expect("remove fixture");
    }
}

#[test]
fn linear_lead_extension_that_hits_a_return_wall_refuses() {
    // The lead before the southbound first leg extends north through the
    // horizontal return wall. The selected ride itself remains offsettable.
    let (dir, world, mut history, chain) = edge_world("review-linear-extension",
        &[(0.0, 10.0), (0.0, 0.0), (20.0, 0.0), (20.0, 20.0), (-10.0, 20.0)]);
    four_mm_tool(&world, &mut history);
    let mut params = sided_params("edge", chain, "left", false);
    if let OpParams::Contour { lead, .. } = &mut params { *lead = Lead::Linear { length: 16.0 }; }
    let op = operation_for("edge", chain, TOOL, params);
    let error = operation::generate(&world, &op, "Linear lead collision")
        .expect_err("linear extension must clear every selected wall").to_string();
    assert!(error.contains(&label(&world, "edge", chain)), "{error}");
    assert!(error.contains("plunge, lead, extension or main pass enters the whole selected wall"), "{error}");
    std::fs::remove_dir_all(dir).expect("remove fixture");
}

#[test]
fn lead_extensions_and_their_plunge_footprints_must_clear_the_return_wall() {
    for climb in [false, true] {
        let (dir, world, mut history, chain) = edge_world(&format!("review-extension-{climb}"),
            &[(0.0, 10.0), (0.0, 0.0), (20.0, 0.0), (20.0, 20.0), (-10.0, 20.0)]);
        four_mm_tool(&world, &mut history);
        for extension in [10.0, 16.0] {
            let mut params = sided_params("edge", chain, "left", false);
            if let OpParams::Contour { links, climb: c, .. } = &mut params {
                *c = climb;
                if climb { links.approach.ext_in = extension; }
                else { links.approach.ext_out = extension; }
            }
            let op = operation_for("edge", chain, TOOL, params);
            let error = operation::generate(&world, &op, "Extended lead collision")
                .expect_err("neither plunge footprint nor extension may enter a return wall").to_string();
            assert!(error.contains(&label(&world, "edge", chain)), "{error}");
            assert!(error.contains("plunge, lead, extension or main pass enters the whole selected wall"), "{error}");
        }
        std::fs::remove_dir_all(dir).expect("remove fixture");
    }
}

#[test]
fn sided_main_ride_must_clear_other_selected_walls() {
    let (dir, world, mut history, _) = edge_world("review-neighbour-wall",
        &[(0.0, 0.0), (40.0, 0.0)]);
    four_mm_tool(&world, &mut history);
    super::review_direction::replace_drawing(&world,
        &super::review_direction::entity_lines(&[
            ((0.0, 0.0), (40.0, 0.0)), ((0.0, 3.0), (40.0, 3.0)),
        ]));
    let (_, profile) = sketch::find(&world, "edge").expect("profile");
    let chains: Vec<_> = profile.data.chains().all().map(|chain| chain.id()).collect();
    assert_eq!(chains.len(), 2);
    let mut params = sided_params("edge", chains[0], "left", false);
    if let OpParams::Contour { chain_overrides, .. } = &mut params {
        *chain_overrides = chains.iter().map(|chain| ChainOverride {
            entity: "edge".into(), chain: *chain, side: Some(ChainSide::Left), reverse: false,
        }).collect();
    }
    let mut op = operation_for("edge", chains[0], TOOL, params);
    op.src = SrcRef::Entity("edge".into());
    let error = operation::generate(&world, &op, "Adjacent selected walls")
        .expect_err("a main ride cannot remove another selected wall").to_string();
    assert!(chains.iter().all(|chain| error.contains(&label(&world, "edge", *chain))), "both chains: {error}");
    assert!(error.contains("sided ride cannot clear the whole selected wall"), "{error}");
    std::fs::remove_dir_all(dir).expect("remove fixture");
}

#[test]
fn unset_open_chain_preview_keeps_the_base_line_even_when_compensation_refuses_generation() {
    let (dir, world, _history) = sheet_world("review-unset-refused-preview");
    let chain = plate_ids(&world).open_line;
    let mut params = stock_contour_params();
    if let OpParams::Contour { links, .. } = &mut params {
        links.approach.compensation = Compensation::Control;
    }
    let op = operation_for("plate", chain, TOOL, params);
    let error = operation::generate(&world, &op, "Refused unset operation")
        .expect_err("control compensation still refuses an open centerline").to_string();
    assert!(error.contains(&label(&world, "plate", chain))
        && error.contains("compensation does not ride open sketch chain"), "{error}");
    let shown = operation::chains_of(&world, &op);
    assert_eq!(shown.len(), 1, "an old refused operation still shows its selected centerline");
    assert!(shown[0].len() >= 2);
    assert!(shown[0].iter().all(|point| (point.y - 10.0).abs() < 1e-6));
    std::fs::remove_dir_all(dir).expect("remove fixture");
}

#[test]
fn sided_straight_leads_have_directed_main_passes_and_air_side_for_every_matrix_case() {
    for side in ["left", "right"] {
        for reverse in [false, true] {
            for climb in [false, true] {
                let (dir, world, _history) = sheet_world(&format!("review-lead-matrix-{side}-{reverse}-{climb}"));
                let chain = plate_ids(&world).open_line;
                let mut params = sided_params("plate", chain, side, reverse);
                if let OpParams::Contour { lead, climb: c, .. } = &mut params {
                    *lead = Lead::Perpendicular { length: 3.0 };
                    *c = climb;
                }
                let op = operation_for("plate", chain, TOOL, params);
                let (path, _) = operation::generate(&world, &op, "Directed leads").expect("straight side");
                let air = if (side == "left") ^ reverse { 1.0 } else { -1.0 };
                let y = 10.0 + air * 2.0;
                let forward = (side == "left") ^ reverse ^ !climb;
                let (start, end) = if forward { (20.0, 100.0) } else { (100.0, 20.0) };
                let mains: Vec<_> = path.moves.iter().filter(|m| m.kind == MoveKind::Feed
                    && (m.from.y - y).abs() < 1e-6 && (m.to.y - y).abs() < 1e-6
                    && (m.to.x - m.from.x).abs() > 70.0).collect();
                assert_eq!(mains.len(), 1);
                assert!((mains[0].from.x - start).abs() < 1e-6 && (mains[0].to.x - end).abs() < 1e-6);
                let leads: Vec<_> = path.moves.iter().filter(|m| m.kind == MoveKind::Feed
                    && (m.from.z - 8.0).abs() < 1e-6 && (m.to.z - 8.0).abs() < 1e-6
                    && (m.from.y - m.to.y).abs() > 2.9).collect();
                assert_eq!(leads.len(), 2);
                assert!(leads.iter().all(|m| air * (m.from.y - y) >= -1e-6
                    && air * (m.to.y - y) >= -1e-6), "leads must stand on air side: {leads:?}");
                std::fs::remove_dir_all(dir).expect("remove fixture");
            }
        }
    }
}
