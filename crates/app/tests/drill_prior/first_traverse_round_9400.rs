//! #9400: the first traverse over a round bar. The check read the top of the
//! mesh of 32 sides, and with a side of the mesh on top the bar is higher: 0.24 mm
//! on 100 mm, 0.72 mm on 300 mm. A clearance height between the two posted. The cut
//! is beside the bar, so no rapid of the program itself is in question.
//!
//! Provenance: our own synthetic fixtures; no vendor material.
//!
//! Gate map (#9400): covers app::operation (generate, first_traverse_live, round_top),
//! sim::verify (round_bar), app::posting (the gate).
//! Lane shape: all tests here run in seconds.

use camcraft_app::commands::{ActivateSetup, AddTool, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, SetSetupStockSource, SetStock};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Point3, Triangle, cube, cylinder, quat_from_axis_angle, quat_mul, transform_point};
use camcraft_app::operation::{Height, OpParams, SrcRef, Tilt, first_traverse_entity_warnings};
use camcraft_app::schema::Location;
use camcraft_app::setup_stock::StockSource;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::Tool;
use camcraft_app::verify::Warning;
use camcraft_app::{model, posting};
use flecs_ecs::prelude::World;

use super::low_hop_beside_9001::{catalog_tool, drill, long_mill, slot};

/// The turn of the bar about its own axis, in degrees: a corner of the mesh on
/// top, or the middle of a side there.
const TURNS: [f64; 2] = [0.0, 5.625];
const LENGTH: f64 = 120.0;

fn round(dia: f64) -> StockShape {
    StockShape::Cylinder { diameter: dia, height: LENGTH }
}

fn world_with(dia: f64, at: Location) -> (World, History) {
    let w = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&w, SetStock::new(&w, round(dia), at).expect("stock"));
    let thin = Tool { diameter: 6.0, flute_len: 30.0, shank_d: 6.0, shank_len: 30.0, holder_d: 6.0, holder_len: 25.0, ..catalog_tool("DR-0600") };
    h.execute(&w, AddTool::new(&w, "Drill", thin).expect("tool"));
    h.execute(&w, AddTool::new(&w, "Mill", long_mill()).expect("tool"));
    (w, h)
}

/// The top that `FirstTraverseLow` names at generation and at the read of the
/// post, and the refusal of the post.
type Said = ([Option<f64>; 2], Option<String>);

fn said(w: &World, h: &mut History, tool: &str, src: SrcRef, params: OpParams) -> Said {
    h.execute(w, CreateOperation::new(w, "Op1", tool, src, params).expect("create"));
    h.execute(w, GenerateOperation::new(w, "Op1").expect("generate"));
    let op = model::find_by_name(w, "Op1").expect("op");
    let top = |warns: &[Warning]| {
        warns.iter().find_map(|x| match *x {
            Warning::FirstTraverseLow { top_mm, fixture: false, .. } => Some(top_mm),
            _ => None,
        })
    };
    let made = top(&model::toolpath_of(w, &op).expect("path").warnings);
    ([made, top(&first_traverse_entity_warnings(w, &op))], posting::post_setup_unwritten(w).err().map(|e| format!("{e:?}")))
}

/// The two reads name `want`, or none of them holds the program.
fn check(got: &[Option<f64>; 2], want: Option<f64>, what: &str) {
    for (read, got) in ["generate", "the post"].iter().zip(got) {
        let same = match (got, want) {
            (Some(a), Some(b)) => (a - b).abs() < 1e-6,
            (None, None) => true,
            _ => false,
        };
        assert!(same, "{what}, {read}: {got:?}, not {want:?}");
    }
}

/// Where the stock of the bar comes from.
#[derive(Clone, Copy)]
enum From {
    Declared,
    /// A model that is a real prism of 32 sides.
    Model,
    /// Setup2 takes the uncut bar of Setup1.
    SetupBefore,
}

/// A hole 10 mm outside of the bar, which lies along Y on Z0, with Clearance
/// `under` mm under its true top.
fn beside_a_lying_bar(dia: f64, turn: f64, under: f64, of_stock: bool, from: From) -> Said {
    let r = dia / 2.0;
    let lay = quat_from_axis_angle(0, -std::f64::consts::FRAC_PI_2);
    let at = Location { pos: Point3::new(0.0, -LENGTH / 2.0, r), rot: quat_mul(lay, quat_from_axis_angle(2, turn.to_radians())) };
    let (w, mut h) = world_with(dia, at);
    match from {
        From::Declared => {}
        From::Model => {
            let facets = cylinder(dia, LENGTH, 32).facets.iter().map(|t| Triangle::new(transform_point(t.a, at.pos, at.rot), transform_point(t.b, at.pos, at.rot), transform_point(t.c, at.pos, at.rot))).collect();
            h.execute(&w, ImportModel::from_mesh("blank", Mesh::from_facets(facets)));
            h.execute(&w, SetStock::new(&w, StockShape::FromModel { source: "blank".into() }, Location::default()).expect("model stock"));
        }
        From::SetupBefore => {
            h.execute(&w, CreateSetup::new(&w, Some("Setup1"), None).expect("Setup1"));
            h.execute(&w, SetStock::new(&w, round(dia), at).expect("stock"));
            h.execute(&w, CreateSetup::new(&w, Some("Setup2"), Some("Setup1")).expect("Setup2"));
            h.execute(&w, SetSetupStockSource::new(&w, "Setup2", StockSource::FromPrevious).expect("carry"));
            h.execute(&w, ActivateSetup::new(&w, Some("Setup2")).expect("activate"));
        }
    }
    h.execute(&w, ImportModel::from_mesh("part", cube(Point3::new(-10.0, -10.0, r - 5.0), Point3::new(10.0, 10.0, r + 5.0))));
    let params = outside(r + 13.0, r, dia - under);
    let src = if of_stock { SrcRef::Stock } else { SrcRef::Entity("part".into()) };
    said(&w, &mut h, "Drill", src, params)
}

/// One 6 mm hole at X `x`, from Z `top` down, with Clearance and Retract at `clearance`.
fn outside(x: f64, top: f64, clearance: f64) -> OpParams {
    let mut params = drill(0.0, clearance, 3.0);
    if let OpParams::Drill { holes, clearance_z, top_z, .. } = &mut params {
        let one = holes[0];
        *holes = vec![camcraft_app::drilling::Hole { xy: Point2::new(x, 0.0), entry_z: top - 2.0, floor_z: top - 4.0, ..one }];
        (*clearance_z, *top_z) = (Height::fixed(clearance), Height::fixed(top));
    }
    params
}

/// The rows of the issue.
#[test]
fn a_clearance_under_the_true_top_of_a_lying_bar_is_held() {
    for dia in [100.0, 300.0] {
        for turn in TURNS {
            for of_stock in [false, true] {
                let what = |under: f64| format!("{dia} mm turned {turn}, of the stock {of_stock}, {under} mm under the top");
                for under in [1.0, 0.6, 0.2, 0.1, 0.05] {
                    let (tops, post) = beside_a_lying_bar(dia, turn, under, of_stock, From::Declared);
                    check(&tops, Some(dia), &what(under));
                    assert!(post.is_some(), "{}: it posts", what(under));
                }
                for under in [0.0, -0.05] {
                    let (tops, post) = beside_a_lying_bar(dia, turn, under, of_stock, From::Declared);
                    check(&tops, None, &what(under));
                    // With the stock as the source, `RapidInStock` holds a rapid
                    // beside the bar also where it is clear (a limit of #9335).
                    if !of_stock {
                        assert_eq!(post, None, "{}", what(under));
                    }
                }
            }
        }
    }
}

/// A bar that the setup before leaves uncut is read at its round too.
#[test]
fn an_uncut_bar_of_the_setup_before_is_held_at_its_round() {
    for (under, want) in [(0.6, Some(300.0)), (0.1, Some(300.0)), (-0.05, None)] {
        let (tops, post) = beside_a_lying_bar(300.0, TURNS[1], under, false, From::SetupBefore);
        check(&tops, want, &format!("carried, {under} mm under"));
        assert_eq!(post.is_some(), want.is_some(), "carried, {under} mm under: {post:?}");
        // With the stock as the source, generate has the box of the round (#9412).
        let (tops, post) = beside_a_lying_bar(300.0, TURNS[1], under, true, From::SetupBefore);
        check(&tops, want, &format!("carried, of the stock, {under} mm under"));
        assert!(want.is_none() || post.is_some(), "carried, of the stock, {under} mm under: it posts");
    }
}

/// A model of 32 flat sides is no round: its top is that of the side.
#[test]
fn a_model_of_flat_sides_keeps_its_own_top() {
    let gap = 150.0 * (1.0 - TURNS[1].to_radians().cos());
    for (under, want) in [(gap - 0.05, None), (gap + 0.05, Some(300.0 - gap))] {
        let (tops, post) = beside_a_lying_bar(300.0, TURNS[1], under, false, From::Model);
        check(&tops, want, &format!("a model, {under} mm under the round"));
        assert_eq!(post.is_some(), want.is_some(), "a model, {under} mm under the round: {post:?}");
    }
}

/// A side plane sees an upright round as a bar that lies. The origin of the plane
/// moves the heights of the user, and the message has them.
#[test]
fn a_clearance_under_the_side_of_an_upright_round_is_held() {
    for r in [50.0, 150.0] {
        for turn in TURNS {
            for (under, want, up) in [(0.6, Some(r), 0.0), (0.1, Some(r), 0.0), (0.1, Some(r + 30.0), 30.0), (-0.05, None, 30.0), (-0.05, None, 0.0)] {
                let (w, mut h) = world_with(2.0 * r, Location { pos: Point3::ZERO, rot: quat_from_axis_angle(2, turn.to_radians()) });
                let mut params = slot(0.0, 6.0);
                if let OpParams::Slot { a, b, clearance_z, top_z, bottom_z, tilt, .. } = &mut params {
                    (*a, *b) = (Point2::new(0.0, 50.0), Point2::new(0.0, 70.0));
                    (*clearance_z, *top_z, *bottom_z) = (Height::fixed(up + r - under), Height::fixed(up + r - 1.0), Height::fixed(up + r - 3.0));
                    *tilt = Some(Tilt { basis_version: 1, a_deg: 90.0, b_deg: 0.0, origin: [0.0, 0.0, up] });
                }
                let (tops, post) = said(&w, &mut h, "Mill", SrcRef::Stock, params);
                let what = format!("radius {r} turned {turn}, {under} mm under the side, origin Z{up}");
                check(&tops, want, &what);
                assert!(want.is_none() || post.is_some(), "{what}: it posts");
            }
        }
    }
}

/// The top of an upright round is flat and exact: its verdicts stay.
#[test]
fn an_upright_round_keeps_its_top() {
    for turn in TURNS {
        for (under, want) in [(0.05, Some(LENGTH)), (0.0, None)] {
            let (w, mut h) = world_with(100.0, Location { pos: Point3::ZERO, rot: quat_from_axis_angle(2, turn.to_radians()) });
            let (tops, _) = said(&w, &mut h, "Drill", SrcRef::Stock, outside(63.0, 60.0, LENGTH - under));
            check(&tops, want, &format!("turned {turn}, {under} mm under"));
        }
    }
}
