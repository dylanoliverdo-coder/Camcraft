//! #5611: a 2D Contour tab is as thick in the stock as its Tab height.
//! Where Bottom Z stands under the stock's bottom (a cut through a plate
//! into a spoil board), the height counts from the stock's bottom and a
//! note says so; counted from Bottom Z, the break-through came out of
//! the tab (1 mm under the stock, a 1.5 mm tab: 0.5 mm left in the plate).
//!
//! Measured from the posted feed moves, as `motion`'s
//! `contour2d/contour_tab_height.rs` measures it: at each point of the
//! tool-centre line that the bottom level does not pass, the lowest
//! level that does pass is the top of the tab left there.
//!
//! Provenance: our own made-up plate, 100 x 60 x 10, in a box stock;
//! no vendor material consulted.
//!
//! Gate map: covers app::operation (generate, tab_stock),
//! motion::machining2d (contour, contour_params).

use flecs_ecs::prelude::World;

use camcraft_app::cl::{MoveKind, Toolpath};
use camcraft_app::commands::{AddTool, History, ImportModel, SetStock};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::machining2d::Lead;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{self, Height, OpParams, SrcRef, Tilt};
use camcraft_app::schema::{Location, Operation};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;

const TOOL: &str = "EM-1000-4FL";
/// The D10's radius, and the plate's half sizes and thickness.
const R: f64 = 5.0;
const HX: f64 = 50.0;
const HY: f64 = 30.0;
const THICK: f64 = 10.0;
const TAB_HEIGHT: f64 = 1.5;

/// The plate with its bottom on Z 0, in a box stock 120 x 80 x 10 whose
/// bottom is Z 0 too, and a D10 flat end mill.
fn plate_world() -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("plate", cube(Point3::new(-HX, -HY, 0.0), Point3::new(HX, HY, THICK))));
    h.execute(
        &world,
        SetStock::new(&world, StockShape::Box { dx: 120.0, dy: 80.0, dz: THICK }, Location::default()).expect("stock"),
    );
    let em = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, em).expect("tool"));
    (world, h)
}

/// The plate cut out from the outside, 4 mm a level, down to `bottom_z`,
/// with `tab_count` tabs 6 wide and 1.5 high.
fn cut_out(world: &World, bottom_z: f64, tab_count: u32) -> Toolpath {
    cut_out_in(world, None, THICK, bottom_z, tab_count)
}

/// `cut_out` under an optional tilt, from `top` down to `bottom_z`, both
/// heights in the tilt's own frame.
fn cut_out_in(world: &World, tilt_of: Option<Tilt>, top: f64, bottom_z: f64, tab_count: u32) -> Toolpath {
    let mut params = super::contour_dive_stock::contour_params(Lead::None, Entry3D::Plunge);
    let OpParams::Contour {
        stock_to_leave,
        clearance_z,
        retract_z,
        top_z,
        bottom_z: bottom,
        stepdown,
        tab_count: tabs,
        tab_width,
        tab_height,
        tilt,
        ..
    } = &mut params
    else {
        unreachable!("contour_params builds a 2D Contour");
    };
    *tilt = tilt_of;
    *stock_to_leave = 0.0;
    *clearance_z = Height::fixed(top + 15.0);
    *retract_z = Height::fixed(top + 5.0);
    *top_z = Height::fixed(top);
    *bottom = Height::fixed(bottom_z);
    *stepdown = 4.0;
    *tabs = tab_count;
    *tab_width = 6.0;
    *tab_height = TAB_HEIGHT;
    let op = Operation {
        tool: TOOL.into(),
        src: SrcRef::Entity("plate".into()),
        params,
        stamp: None,
        setup: None,
        area: Default::default(),
        coolant: Default::default(),
        after: Default::default(),
        suppressed: false,
        spindle_rpm: None,
    };
    operation::generate(world, &op, "cut out").unwrap_or_else(|e| panic!("Bottom Z {bottom_z} generates: {e}")).0
}

fn seg_dist(p: Point2, a: Point2, b: Point2) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let ll = dx * dx + dy * dy;
    let t = if ll > 0.0 { (((p.x - a.x) * dx + (p.y - a.y) * dy) / ll).clamp(0.0, 1.0) } else { 0.0 };
    (p.x - (a.x + t * dx)).hypot(p.y - (a.y + t * dy))
}

/// The top of each tab: for each point of the four straight tool-centre
/// lines that the level at `bottom` does not pass, the lowest level that
/// does (infinite where no level passes at all).
fn tab_tops(t: &Toolpath, bottom: f64) -> Vec<f64> {
    let passes: Vec<(f64, Vec<(Point2, Point2)>)> = t
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Feed && (m.from.z - m.to.z).abs() < 1e-12)
        .map(|m| (m.to.z, m.chords(0.001)))
        .collect();
    let on = |p: Point2, z: f64| {
        passes.iter().any(|(pz, ch)| (pz - z).abs() < 1e-9 && ch.iter().any(|&(a, b)| seg_dist(p, a, b) < 1e-6))
    };
    let mut zs: Vec<f64> = passes.iter().map(|(z, _)| *z).collect();
    zs.sort_by(|a, b| b.total_cmp(a));
    zs.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    let mut out = Vec::new();
    for k in 0..=200 {
        let f = f64::from(k) / 200.0;
        let (x, y) = (-HX + 2.0 * HX * f, -HY + 2.0 * HY * f);
        for p in [Point2::new(x, -HY - R), Point2::new(HX + R, y), Point2::new(x, HY + R), Point2::new(-HX - R, y)] {
            if on(p, bottom) {
                continue;
            }
            // `zs` goes down, so the last level that passes `p` is the lowest one.
            out.push(zs.iter().copied().rfind(|&z| on(p, z)).unwrap_or(f64::INFINITY));
        }
    }
    out
}

fn tab_note(t: &Toolpath) -> Option<&String> {
    t.notes.iter().find(|n| n.starts_with("tabs: Bottom Z is"))
}

/// Every tab's top is at `top`, and there are tabs to measure.
fn assert_tab_tops(t: &Toolpath, bottom: f64, top: f64) {
    let tops = tab_tops(t, bottom);
    assert!(tops.len() >= 8, "tabs stand at the bottom level: {} points", tops.len());
    for z in &tops {
        assert!((z - top).abs() < 1e-9, "a tab's top is at Z{z}, not Z{top} (Bottom Z {bottom})");
    }
}

#[test]
fn a_cut_through_into_the_spoil_board_leaves_tabs_of_the_tab_height_in_the_plate() {
    let (world, _h) = plate_world();
    // Bottom Z 1 mm under the plate: counted from Bottom Z the tab's top
    // was at Z0.5, half a millimetre of tab in the plate.
    let t = cut_out(&world, -1.0, 4);
    assert_tab_tops(&t, -1.0, TAB_HEIGHT);
    let note = tab_note(&t).unwrap_or_else(|| panic!("the path says where the tab height counts from: {:?}", t.notes));
    assert!(note.contains("1.000 mm under the stock bottom") && note.ends_with("Z1.500"), "{note}");
}

#[test]
fn a_cut_to_the_stock_bottom_or_above_it_counts_the_tab_height_from_bottom_z() {
    let (world, _h) = plate_world();
    for bottom in [0.0, 2.0] {
        let t = cut_out(&world, bottom, 4);
        assert_tab_tops(&t, bottom, bottom + TAB_HEIGHT);
        assert_eq!(tab_note(&t), None, "Bottom Z {bottom}: nothing changed, nothing said");
    }
}

#[test]
fn a_cut_through_with_no_tabs_carries_no_tab_note() {
    let (world, _h) = plate_world();
    let t = cut_out(&world, -1.0, 0);
    assert_eq!(tab_note(&t), None);
    assert!(tab_tops(&t, -1.0).is_empty(), "the bottom level passes every point of the line");
}

/// #5653 review (SHOULD-FIX of the first counted review): a tilted frame
/// keeps the Tab height from Bottom Z and says nothing. Its Bottom Z is a
/// height along the tool axis, and the world stock bottom is not on that
/// axis. Here the plate is cut from the face opposite the top (A0 B180,
/// local Z = -world Z): Bottom Z -11 is 1 mm past the plate, but the world
/// stock bottom (Z0) is local Z0, so a raise read from it would add 11 mm.
#[test]
fn a_tilted_frame_counts_the_tab_height_from_bottom_z_and_says_nothing() {
    let (world, _h) = plate_world();
    let flip = Tilt { basis_version: 1, a_deg: 0.0, b_deg: 180.0, origin: [0.0; 3] };
    let bottom = -(THICK + 1.0);
    let t = cut_out_in(&world, Some(flip), 0.0, bottom, 4);
    assert_eq!(tab_note(&t), None, "a tilted frame gets no stock-bottom raise: {:?}", t.notes);
    // The tab top is a level of its own: local Z -9.5, world Z 9.5.
    let tab_top_world = -(bottom + TAB_HEIGHT);
    assert!(
        t.moves.iter().any(|m| m.kind == MoveKind::Feed
            && (m.from.z - tab_top_world).abs() < 1e-6
            && (m.to.z - tab_top_world).abs() < 1e-6),
        "a feed level stands at the tab top, world Z{tab_top_world}"
    );
}
