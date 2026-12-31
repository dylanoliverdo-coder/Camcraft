//! A face mill on rings started Outside round standing blocks and lugs:
//! each descent under the stock top lands in the air past the stock or on
//! a floor that an earlier cut cleared, and a join never crosses the link
//! of a restarted pass.
//!
//! Gate map (#1950, #5445): covers app::operation (generate's Pocket3D
//! arm, open_side), motion::machining3d (hsm, ladder, reentry),
//! motion::machining2d (level_rings, ring_side).
//! Provenance: this suite's original block and lug fixtures; no vendor
//! material consulted.

use super::*;

/// A made-up 100 x 100 x 20 plate with a 30 x 60 block standing to Z 70,
/// in a 100 x 100 x 72 stock, and a 50 mm cutter that is not
/// centre-cutting: rings started Outside part about the block, so each
/// level restarts passes.
const BLOCK_STOCK_TOP: f64 = 72.0;

fn world_with_block() -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    let mut f = cube(Point3::new(-50.0, -50.0, 0.0), Point3::new(50.0, 50.0, 20.0)).facets.to_vec();
    f.extend(cube(Point3::new(-15.0, -30.0, 20.0), Point3::new(15.0, 30.0, 70.0)).facets.iter().cloned());
    h.execute(&world, ImportModel::from_mesh("part", camcraft_app::geometry::Mesh::from_facets(f)));
    let stock = StockShape::Box { dx: 100.0, dy: 100.0, dz: BLOCK_STOCK_TOP };
    h.execute(&world, SetStock::new(&world, stock, Location::default()).expect("stock"));
    let t = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, FM, Tool { center_cutting: false, diameter: 50.0, ..t }).expect("tool"));
    (world, h)
}

/// A face mill never enters onto the stock: every descent under the stock
/// top is axial, and lands either in the air past the stock or where an
/// earlier cut at that depth cleared the cutter. With #5445 (rings grown
/// round the part), one central block in `world_with_block` keeps its
/// rings whole (`restarts == 0`), while two separated blocks part the
/// rings and restart each separated pass cleanly (`OPEN_SIDE_ENTRY` is
/// also pinned in `camcraft_motion::machining3d::reentry::tests`).
#[test]
fn a_face_mill_restarts_each_pass_from_its_open_side() {
    for entry in [Entry3D::Plunge, Entry3D::Helix] {
        let mut params = rough(PocketStrategy::OffsetRings, entry, PassStart::Outside, 0.3);
        if let OpParams::Pocket3D { stepover, stepdown, top_z, bottom_z, clearance_z, .. } = &mut params {
            (*stepover, *stepdown) = (35.0, 4.0);
            (*top_z, *bottom_z) = (Height::fixed(BLOCK_STOCK_TOP), Height::fixed(60.0));
            *clearance_z = Height::fixed(BLOCK_STOCK_TOP + 20.0);
        }

        let (block_world, mut block_h) = world_with_block();
        let (block_path, block_warns) = generated(&block_world, &mut block_h, FM, params.clone()).unwrap_or_else(|e| panic!("{entry:?} block: {e}"));
        let block_restarts = check_open_side_descents(&block_path, (50.0, 50.0), entry);
        assert_eq!(block_restarts, 0, "{entry:?}: one central block should grow continuous rings round itself");
        no_solid_entry(&block_path.notes, "block");
        assert!(block_warns.is_empty(), "{entry:?} block: {block_warns:?}");

        if entry == Entry3D::Plunge {
            if let OpParams::Pocket3D { stepdown, .. } = &mut params {
                *stepdown = 6.0;
            }
            let (two_world, mut two_h) = world_with_two_blocks();
            let (path, warns) = generated(&two_world, &mut two_h, FM, params).unwrap_or_else(|e| panic!("{entry:?} two blocks: {e}"));
            let restarts = check_open_side_descents(&path, (80.0, 80.0), entry);
            assert!(restarts > 0, "{entry:?}: the two blocks part the rings, so some pass restarts");
            no_solid_entry(&path.notes, "restart");
            assert!(warns.is_empty(), "{entry:?}: {warns:?}");
        }
    }
}

fn world_with_two_blocks() -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    let mut f = cube(Point3::new(-80.0, -80.0, 0.0), Point3::new(80.0, 80.0, 20.0)).facets.to_vec();
    for (x0, x1) in [(-50.0, -32.0), (32.0, 50.0)] {
        f.extend(cube(Point3::new(x0, -15.0, 20.0), Point3::new(x1, 15.0, 75.0)).facets.iter().cloned());
    }
    h.execute(&world, ImportModel::from_mesh("part", camcraft_app::geometry::Mesh::from_facets(f)));
    let stock = StockShape::Box { dx: 160.0, dy: 160.0, dz: BLOCK_STOCK_TOP };
    h.execute(&world, SetStock::new(&world, stock, Location::default()).expect("stock"));
    let t = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, FM, Tool { center_cutting: false, diameter: 50.0, corner_r: 4.0, flute_len: 6.0, shank_d: 50.0, shank_len: 44.0, holder_d: 63.0, holder_len: 70.1, ..t }).expect("tool"));
    (world, h)
}

fn check_open_side_descents(path: &camcraft_app::cl::Toolpath, half_stock: (f64, f64), entry: Entry3D) -> usize {
    let mut restarts = 0;
    for (i, m) in path.moves.iter().enumerate() {
        if !(m.to.z < BLOCK_STOCK_TOP - 1e-6 && m.to.z < m.from.z - 1e-6) {
            continue;
        }
        assert!(m.from.x == m.to.x && m.from.y == m.to.y && m.arc.is_none(), "{entry:?}: a descent that is not axial: {m:?}");
        let (x, y) = (m.to.x, m.to.y);
        let air = (x.abs() - half_stock.0).max(0.0).hypot((y.abs() - half_stock.1).max(0.0)) >= 25.0;
        let cut = path.moves[..i].iter().any(|q| {
            q.kind == MoveKind::Feed
                && q.arc.is_none()
                && q.from.z.max(q.to.z) <= m.to.z + 1e-6
                && ((q.from.x, q.from.y) == (x, y) || (q.to.x, q.to.y) == (x, y))
        });
        assert!(air || cut, "{entry:?}: the descent at ({x:.3}, {y:.3}) to Z {:.3} is onto the stock: {m:?}", m.to.z);
        restarts += usize::from(!air && m.kind == MoveKind::Plunge);
    }
    restarts
}

/// A made-up 100 x 130 x 20 plate with two 40 x 20 lugs standing to Z 70,
/// 25 mm either side of centre, in a 108 x 141 x 72 stock: the lugs part
/// each level's rings at the stock's sides, so passes restart there.
fn world_with_lugs() -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    let mut f = cube(Point3::new(-50.0, -65.0, 0.0), Point3::new(50.0, 65.0, 20.0)).facets.to_vec();
    for (y0, y1) in [(25.0, 45.0), (-45.0, -25.0)] {
        f.extend(cube(Point3::new(-20.0, y0, 20.0), Point3::new(20.0, y1, 70.0)).facets.iter().cloned());
    }
    h.execute(&world, ImportModel::from_mesh("part", camcraft_app::geometry::Mesh::from_facets(f)));
    let stock = StockShape::Box { dx: 110.0, dy: 140.0, dz: BLOCK_STOCK_TOP };
    h.execute(&world, SetStock::new(&world, stock, Location::default()).expect("stock"));
    let t = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, FM, Tool { center_cutting: false, diameter: 50.0, corner_r: 4.0, flute_len: 6.0, shank_d: 50.0, shank_len: 44.0, holder_d: 63.0, holder_len: 70.1, ..t }).expect("tool"));
    (world, h)
}

/// A restarted pass's dive link and the join after it share a level: the
/// join is held to the feeds the level has made, as to its planned passes,
/// so it flies over the link instead of crossing it (verify's Crossing).
#[test]
fn a_join_never_crosses_a_restarted_passs_link() {
    let (world, mut h) = world_with_lugs();
    let mut params = rough(PocketStrategy::OffsetRings, Entry3D::Plunge, PassStart::Outside, 0.3);
    if let OpParams::Pocket3D { stepover, stepdown, top_z, bottom_z, clearance_z, helix_radius, feed, plunge_feed, .. } = &mut params {
        // The restart's ramp runs two helix radii: 10 lands its link on the join.
        (*stepover, *stepdown, *helix_radius) = (35.0, 4.0, 10.0);
        (*top_z, *bottom_z) = (Height::fixed(BLOCK_STOCK_TOP), Height::fixed(24.0));
        *clearance_z = Height::fixed(BLOCK_STOCK_TOP + 25.0);
        (*feed, *plunge_feed) = (3600.0, 1200.0);
    }
    let (_, warns) = generated(&world, &mut h, FM, params).expect("generate");
    assert!(warns.is_empty(), "{warns:?}");
}
