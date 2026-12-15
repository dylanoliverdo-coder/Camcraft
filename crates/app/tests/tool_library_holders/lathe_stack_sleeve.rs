//! #3643: a boring bar in a VDI sleeve, assembled from linked document
//! components. Pinned: the sleeve with a round bore along its axis puts
//! the stack on the axial station, the orientation derives as the bar's
//! own (3, a right-hand bar), and the Turning record and the lathe body
//! are the tools-crate resolver's, with the sleeve in the bands; undo
//! restores the bare tool. A sleeve bore across the sleeve's axis is
//! refused by name with the tool and the sleeve, and changes nothing; so
//! is a sleeve with no lathe body under a bar with one (its steel would
//! go into no clearance band), and a sleeve that states no bore stop (the
//! bar would hang fully out of the bore). A stated overhang:
//! `lathe_stack_overhang`.
//! Provenance: our own tests over our own commands.

use camcraft_app::commands::{AddTool, History, SetToolAssembly};
use camcraft_app::model;
use camcraft_app::schema::{AssemblyLink, DocumentComponent};
use camcraft_app::tool_assembly::assembly_of;
use camcraft_app::tool_body::{BodyFrame, body_of};
use camcraft_tools::component::{ComponentKind, InsertSeat, ToolComponent};
use camcraft_tools::component_geometry::ComponentGeometry;
use camcraft_tools::connection_code::ConnectionCode;
use camcraft_tools::frame::Frame;
use camcraft_tools::insert_seat::HolderDesignation;
use camcraft_tools::lathe_assembly::{BodyBox, LatheBody, LatheNode, LatheStation, resolve_lathe};
use camcraft_tools::tool_assembly::AssemblyNode;
use flecs_ecs::prelude::World;

use super::lathe_stack::{A, insert, on, turning, upsert};

pub(super) const SLEEVE: &str = "vdi40-sleeve";
pub(super) const BAR: &str = "s25-bar";

fn boxed(lo: [f64; 3], hi: [f64; 3]) -> LatheBody {
    LatheBody::boxes(&[BodyBox { lo, hi }]).expect("box body")
}

/// A VDI40 sleeve with a 25 mm bore 60 mm deep (`geometry`), its body a
/// 60 mm box about its axis.
pub(super) fn sleeve(geometry: ComponentGeometry) -> DocumentComponent {
    let kind = ComponentKind::AdaptiveItem { mcs: ConnectionCode::Vdi { d: 40 }, csw: ConnectionCode::Cylindrical { d: 25.0 } };
    let c = ToolComponent::new(SLEEVE, "VDI40 sleeve", kind).expect("sleeve");
    DocumentComponent {
        lathe_body: Some(boxed([-30.0, -30.0, -60.0], [30.0, 30.0, 0.0])),
        ..DocumentComponent::new(c, geometry)
    }
}

/// A 25 mm boring bar 200 mm long, its CNMG seat 17 mm off the bar axis.
pub(super) fn bar() -> DocumentComponent {
    let seat = HolderDesignation::parse("PCLNR2525M12").expect("seat code").seat;
    let kind = ComponentKind::ToolItem {
        mcs: ConnectionCode::Cylindrical { d: 25.0 },
        seats: vec![InsertSeat { port: "CSW1".into(), spec: seat }],
    };
    let c = ToolComponent::new(BAR, "S25 bar", kind).expect("bar");
    let f = Frame::new([17.0, 0.0, -201.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]).expect("seat frame");
    let g = ComponentGeometry::new(vec![("CSW1".into(), f)], None, None).expect("bar geometry");
    DocumentComponent { lathe_body: Some(boxed([-12.5, -12.5, -200.0], [12.5, 12.5, 0.0])), ..DocumentComponent::new(c, g) }
}

/// The sleeve's bore on its axis, 60 mm deep, with its bore stop 50 mm in.
pub(super) fn axial() -> ComponentGeometry {
    ComponentGeometry::axial("CSW", 60.0, None).and_then(|g| g.with_stop("CSW", 50.0)).expect("sleeve geometry")
}

pub(super) fn links() -> Vec<AssemblyLink> {
    vec![
        AssemblyLink { component: SLEEVE.into(), mount: None },
        AssemblyLink { component: BAR.into(), mount: on(0) },
        AssemblyLink { component: "cnmg".into(), mount: on(1) },
    ]
}

/// The three rows (the sleeve row `sleeve_row`) and the Turning tool
/// `A`, not yet assembled.
pub(super) fn shop(sleeve_row: DocumentComponent) -> (World, History) {
    let w = camcraft_app::world::new_world();
    let mut h = History::default();
    for row in [sleeve_row, bar(), insert("CNMG120408")] {
        upsert(&w, &mut h, row);
    }
    h.execute(&w, AddTool::new(&w, A, turning()).expect("tool"));
    (w, h)
}

#[test]
fn a_boring_bar_in_a_vdi_sleeve_equals_the_tools_crate_result() {
    let (w, mut h) = shop(sleeve(axial()));
    let e = model::find_by_name(&w, A).expect("tool");
    let bare = (model::tool_of(&w, &e).expect("a tool"), body_of(&w, &e));
    h.execute(&w, SetToolAssembly::new(&w, A, links()).expect("a bar in a sleeve is assembled"));
    let (tool, body) = (model::tool_of(&w, &e).expect("a tool"), body_of(&w, &e).expect("a lathe body"));

    let rows = [sleeve(axial()), bar(), insert("CNMG120408")];
    let nodes: Vec<LatheNode> = rows
        .into_iter()
        .zip([None, on(0), on(1)])
        .map(|(r, mount)| LatheNode { node: AssemblyNode { component: r.component, geometry: r.geometry, mount }, body: r.lathe_body })
        .collect();
    let r = resolve_lathe(&nodes, LatheStation::AXIAL_SHANK, None).expect("resolved");
    assert_eq!((r.params.orientation, r.params.stated), (3, false), "a right-hand bar derives orientation 3");
    assert_eq!(tool.lathe_orientation(), Some(3), "the record keeps the derived orientation");
    assert!((tool.nose_radius - 0.8).abs() < 1e-12 && (tool.diameter - 12.7).abs() < 1e-12, "{tool:?}");

    let BodyFrame::Lathe { place, clearance, .. } = &body.frame else { panic!("a lathe-frame body") };
    assert_eq!(*place, r.placement, "the nose centre is the tip, on the axial station");
    let want = r.clearance.expect("bands");
    assert_eq!(clearance.words().collect::<Vec<_>>(), want.words().collect::<Vec<_>>(), "the same clearance bands");
    // The bar sits on the bore stop: the sleeve stands 210.2 mm up the bar
    // from the nose centre. It is in the bands, judged with the bar, never
    // left out.
    assert!((clearance.z_hi() - 210.2).abs() < 1e-6, "{}", clearance.z_hi());

    assert!(h.undo(&w));
    assert_eq!((model::tool_of(&w, &e).expect("a tool"), body_of(&w, &e)), bare, "undo restores the bare tool");
}

#[test]
fn a_sleeve_bore_across_its_axis_is_refused_by_name_and_changes_nothing() {
    let across = Frame::new([0.0, 0.0, -60.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]).expect("frame");
    let g = ComponentGeometry::new(vec![("CSW".into(), across)], None, None).and_then(|g| g.with_stop("CSW", 50.0));
    let (w, _h) = shop(sleeve(g.expect("geometry")));
    let Err(e) = SetToolAssembly::new(&w, A, links()) else { panic!("a bore across the sleeve was assembled") };
    let e = e.to_string();
    assert!(e.contains(A) && e.contains("VDI40 sleeve") && e.contains("along the sleeve's axis"), "{e}");
    let t = model::find_by_name(&w, A).expect("tool");
    assert!(assembly_of(&w, &t).is_none() && body_of(&w, &t).is_none(), "nothing landed");
}

#[test]
fn a_sleeve_with_no_body_under_a_bar_with_one_is_refused_by_name_and_changes_nothing() {
    let (w, _h) = shop(DocumentComponent { lathe_body: None, ..sleeve(axial()) });
    let t = model::find_by_name(&w, A).expect("tool");
    let bare = model::tool_of(&w, &t).expect("a tool");
    let Err(e) = SetToolAssembly::new(&w, A, links()) else { panic!("a bodyless sleeve was assembled") };
    let e = e.to_string();
    assert!(e.contains(A) && e.contains("'VDI40 sleeve' has no lathe body"), "{e}");
    assert!(assembly_of(&w, &t).is_none() && body_of(&w, &t).is_none(), "nothing landed");
    assert_eq!(model::tool_of(&w, &t).expect("a tool"), bare, "the tool record is unchanged");
}

#[test]
fn a_sleeve_with_no_bore_stop_is_refused_by_name_and_changes_nothing() {
    let (w, _h) = shop(sleeve(ComponentGeometry::axial("CSW", 60.0, None).expect("sleeve geometry")));
    let t = model::find_by_name(&w, A).expect("tool");
    let bare = model::tool_of(&w, &t).expect("a tool");
    let Err(e) = SetToolAssembly::new(&w, A, links()) else { panic!("a bar with no seat in the sleeve was assembled") };
    let e = e.to_string();
    assert!(e.contains(A) && e.contains("'S25 bar'") && e.contains("'VDI40 sleeve'") && e.contains("no bore stop"), "{e}");
    assert!(assembly_of(&w, &t).is_none() && body_of(&w, &t).is_none(), "nothing landed");
    assert_eq!(model::tool_of(&w, &t).expect("a tool"), bare, "the tool record is unchanged");
}
