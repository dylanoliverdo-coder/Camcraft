//! #7370: a Contour that goes to its next level on an arc, with a level
//! link that lifts. The arc onto the second level runs past the ring, into
//! stock that the first level left. These Contours keep the read over the
//! box of the path, so the first level stays at Top and that arc is shallow.
//! The pins measure the axial engagement of each move.
//! An Arc entry with no lead-in or no room is an axial dive: on a lower
//! first level it goes into stock, so there too the first level stays at Top.
//! With Blend turns and Keep down, the ramp to the second level runs a sharp
//! corner that the first level rounded: the level at Top stays there as well.
//! Provenance: original synthetic frame (the block of
//! `stock_at_start_levels` with a square through hole).
//! Gate map: covers app::operation (top_stock::level_stock).

use super::*;

/// A 60 mm square block with a 34 mm square through hole.
fn frame() -> Mesh {
    let ring = |h: f64| [(-h, -h), (h, -h), (h, h), (-h, h)];
    let (o, i) = (ring(30.0), ring(17.0));
    let p = |(x, y): (f64, f64), z: f64| Point3::new(x, y, z);
    let mut f = Vec::new();
    for k in 0..4 {
        let n = (k + 1) % 4;
        for [a, b, c, d] in [
            [p(o[k], 36.0), p(o[n], 36.0), p(i[n], 36.0), p(i[k], 36.0)],
            [p(o[k], 0.0), p(i[k], 0.0), p(i[n], 0.0), p(o[n], 0.0)],
            [p(o[k], 0.0), p(o[n], 0.0), p(o[n], 36.0), p(o[k], 36.0)],
            [p(i[k], 0.0), p(i[k], 36.0), p(i[n], 36.0), p(i[n], 0.0)],
        ] {
            f.push(Triangle::new(a, b, c));
            f.push(Triangle::new(a, c, d));
        }
    }
    Mesh::from_facets(f)
}

/// The frame in a 110 x 110 x 47 stock, faced to Z36.5, with one cleared
/// ring for each of `rings` (its stock to leave). Then the Contour that
/// `set` makes: Top 36.5, Bottom 26, stepdown 4. The path, and the deepest
/// axial engagement of each move.
fn cut_beside_rings(rings: &[f64], set: impl FnOnce(&mut OpParams)) -> (ClPath, Vec<f64>) {
    let world = new_world();
    let mut history = History::default();
    history.execute(&world, ImportModel::from_mesh("part", frame()));
    let wide = StockShape::Box { dx: 110.0, dy: 110.0, dz: 47.0 };
    history.execute(&world, SetStock::new(&world, wide, Location::default()).expect("stock"));
    history.execute(&world, AddTool::new(&world, TOOL, catalog_tool(TOOL)).expect("tool"));
    let source = pocket_source(&world);
    let face = OpParams::Face {
        floor_stock: 0.0, holes: Default::default(), blend_turns: false, blend_radius: None, tilt: None,
        stepover: 4.0, clearance_z: Height::fixed(60.0), cut_z: Height::fixed(36.5), top_z: None, stepdown: None,
        feed: 1200.0, plunge_feed: 300.0, climb: true, picks: Default::default(),
    };
    let ring = |leave: f64, (top, bottom, step): (f64, f64, f64)| {
        let mut p = contour();
        if let OpParams::Contour { top_z, bottom_z, stepdown, stock_to_leave, side, .. } = &mut p {
            (*top_z, *bottom_z, *stepdown) = (Height::fixed(top), Height::fixed(bottom), step);
            (*stock_to_leave, *side) = (leave, Side::Outside);
        }
        p
    };
    let mut stock = Heights::new(110);
    stock.cut(&run(&world, &mut history, "FacePart", SrcRef::Entity("part".into()), face));
    for (k, leave) in rings.iter().enumerate() {
        stock.cut(&run(&world, &mut history, &format!("R{k}"), source.clone(), ring(*leave, (47.0, 36.5, 20.0))));
    }
    let mut p = ring(0.0, (36.5, 26.0, 4.0));
    set(&mut p);
    let path = run(&world, &mut history, "X", source, p);
    let depths = stock.cut(&path);
    (path, depths)
}

/// Stock to leave 2.5, a linear lead of 8 mm in and an arc lead of 4 mm
/// out, entry Plunge, transition Arc, in a band of 16 mm. With the read
/// along the plan the arc onto Z28.5 cut 7.665 mm before the stepped leads
/// of #9037. The setting keeps the box read.
#[test]
fn an_arc_transition_that_lifts_cuts_no_deeper_than_the_stepdown() {
    for level in [Link::Retract, Link::Clearance] {
        let (path, depths) = cut_beside_rings(&[0.0, 4.5, 10.0], |p| {
            if let OpParams::Contour { stock_to_leave, lead, links, climb, .. } = p {
                (*stock_to_leave, *climb, *lead) = (2.5, false, Lead::Linear { length: 8.0 });
                (links.level, links.transition) = (level, Some(Entry3D::Arc));
                links.approach.lead_out = Some(Lead::Arc { radius: 4.0 });
            }
        });
        for (k, (m, depth)) in path.moves.iter().zip(&depths).enumerate() {
            let allowed = if m.kind == MoveKind::Rapid { 0.0 } else { 4.0 + 1e-6 };
            assert!(*depth <= allowed, "{level:?}: move {k} of {} cuts {depth:.3} mm deep: {m:?}", path.moves.len());
        }
        // The ring in the hole starts its own band. The motion reads its stock
        // from the cuts of this path and the raw top at Z47, so it opens the
        // leads one stepdown at a time, at Z44.5 and Z40.5 (#9037). They run
        // in air here. The level at Top is still the first level.
        assert_eq!(levels(&path), vec![44.5, 40.5, 36.5, 32.5, 28.5, 26.0], "{level:?}: {:?}", path.notes);
        let deepest = depths.iter().copied().fold(0.0, f64::max);
        assert!(deepest > 3.9, "{level:?}: a level cuts the whole stepdown: {deepest}");
    }
}

/// Stock to leave 2.5, no lead, entry Arc, transition Ramp, in a band of
/// 10 mm. The Arc entry has no lead-in, so the tool dives at the start of
/// the ring. On a first level at Z32.5 it dives 4 mm into stock. With the
/// first level at Top the ramp goes into that stock, and no axial move cuts
/// deep.
#[test]
fn an_arc_entry_that_dives_keeps_the_top_level() {
    let (path, depths) = cut_beside_rings(&[0.0, 4.0], |p| {
        if let OpParams::Contour { stock_to_leave, lead, entry, links, .. } = p {
            (*stock_to_leave, *lead, *entry) = (2.5, Lead::None, Entry3D::Arc);
            (links.level, links.transition) = (Link::Retract, Some(Entry3D::Ramp));
        }
    });
    for (k, (m, depth)) in path.moves.iter().zip(&depths).enumerate() {
        let axial = (m.from.x - m.to.x).hypot(m.from.y - m.to.y) < 1e-6;
        assert!(!axial || *depth < 0.5, "move {k} dives {depth:.3} mm into stock: {m:?}");
    }
    assert!(!path.notes.iter().any(|n| camcraft_app::machining2d::is_stand_in_dive(n)), "{:?}", path.notes);
    assert_eq!(levels(&path), vec![36.5, 32.5, 28.5, 26.0], "{:?}", path.notes);
}

/// Stock to leave 2.5, no lead, transition Ramp, level link Keep down and
/// Blend turns, in a band of 11 mm. Without the level at Top the ramp from
/// Z32.5 to Z28.5 cuts 7.024 mm in the corners of the ring in the hole. The
/// same Contour with sharp corners has no level at Top, and stays in the
/// stepdown.
#[test]
fn a_stay_down_ramp_on_blended_corners_keeps_the_top_level() {
    for (blend, chosen, expected) in [
        (true, Entry3D::Plunge, &[36.5, 32.5, 28.5, 26.0][..]),
        (true, Entry3D::Ramp, &[36.5, 32.5, 28.5, 26.0][..]),
        (false, Entry3D::Ramp, &[32.5, 28.5, 26.0][..]),
    ] {
        let (path, depths) = cut_beside_rings(&[0.0, 5.0], |p| {
            if let OpParams::Contour { stock_to_leave, lead, entry, links, blend_turns, .. } = p {
                (*stock_to_leave, *lead, *entry, *blend_turns) = (2.5, Lead::None, chosen, blend);
                (links.level, links.transition) = (Link::KeepDown, Some(Entry3D::Ramp));
            }
        });
        let deepest = depths.iter().copied().fold(0.0, f64::max);
        assert!(deepest <= 4.0 + 1e-6, "blend {blend}, {chosen:?}: a move cuts {deepest:.3} mm deep");
        assert_eq!(levels(&path), expected, "blend {blend}, {chosen:?}: {:?}", path.notes);
    }
}
