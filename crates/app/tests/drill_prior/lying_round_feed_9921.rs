//! #9921: the shank and the neck on a feed along the crest of a round bar that
//! lies on its side. The feed laws read the mesh of 32 sides. With a side of the
//! mesh on top, the bar is higher than its mesh: 0.24 mm at 100 mm diameter and
//! 0.72 mm at 300 mm. A band that starts between the two tops went through metal,
//! with no finding, and the program posted. The rows are the table of the issue.
//!
//! Provenance: the jobs of the issue, our own synthetic fixtures; no vendor material.
//!
//! Gate map (#9921): covers app::operation (generate, stock_top_law), sim::verify
//! (true_top, kerf_reach, wide_reach, kerf_stock_top, prior), app::posting (the gate).
//! Lane shape: all tests here run in seconds.

use camcraft_app::commands::{ActivateSetup, AddTool, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, SetSetupStockSource, SetStock};
use camcraft_app::finishing3d::FinishPattern;
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Point3, cube, quat_from_axis_angle, quat_mul};
use camcraft_app::operation::{FeatureSel, GeoSel, Height, OpParams, OpType, SrcRef, seed_params};
use camcraft_app::schema::Location;
use camcraft_app::setup_stock::StockSource;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::Tool;
use camcraft_app::verify::Warning;
use camcraft_app::{model, posting};
use flecs_ecs::prelude::World;

use super::low_hop_beside_9001::{catalog_tool, long_mill, slot};

/// The turn of the bar about its own axis, in degrees: a corner of the mesh on
/// top, or the middle of a side.
const CORNER: f64 = 0.0;
const SIDE: f64 = 5.625;
/// The flute of each tool in question, mm.
const FLUTE: f64 = 8.0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Cut {
    /// A Slot along the crest, of the part in the bar: with a wide shank, or a thin neck.
    Shank,
    Neck,
    /// The same Slot with the stock as its source.
    ShankOfStock,
    NeckOfStock,
    /// A Scallop finish of the part, with a ball that has a thin neck.
    Finish,
    /// The outline of the stock (#9814) with a wide shank: it crosses the crest at each end of the bar.
    Trace,
    Engrave,
    /// The outline of the top face of the part in the bar, with a thin neck (the audit of #9831).
    TraceOfFace,
    EngraveOfFace,
}

#[derive(Clone, Copy, Debug)]
struct Job {
    dia: f64,
    turn: f64,
    cut: Cut,
    /// How far under the true top the band starts, mm. Less than zero is over it.
    under: f64,
    /// Setup2 takes the bar of Setup1, uncut.
    carried: bool,
    /// A Slot across the end of the bar, far from the cut in question, before it.
    cut_ahead: bool,
}

fn job(dia: f64, turn: f64, cut: Cut, under: f64) -> Job {
    Job { dia, turn, cut, under, carried: false, cut_ahead: false }
}

fn top_z_of(p: &mut OpParams) -> &mut Height {
    let (OpParams::Trace { top_z, .. } | OpParams::Engrave { top_z, .. }) = p else { panic!("a Trace or an Engrave") };
    top_z
}

/// The top face of the part.
fn top_face(w: &World) -> SrcRef {
    let features = model::features_of(w, &model::find_by_name(w, "part").expect("part")).expect("features");
    let face = features.faces.iter().find(|f| f.normal[2] > 0.999).expect("the top face");
    SrcRef::Selection(vec![GeoSel { entity: "part".into(), feature: FeatureSel::Face(face.id) }])
}

/// The shank findings of the cut, and if the post is refused. The bar is 120 mm
/// long, along Y, and its true top is at Z = the diameter.
fn held(job: Job) -> (bool, bool) {
    let (w, mut h) = (camcraft_app::world::new_world(), History::default());
    if job.carried {
        h.execute(&w, CreateSetup::new(&w, Some("Setup1"), None).expect("Setup1"));
    }
    let lay = quat_from_axis_angle(0, -std::f64::consts::FRAC_PI_2);
    let at = Location { pos: Point3::new(0.0, -60.0, job.dia / 2.0), rot: quat_mul(lay, quat_from_axis_angle(2, job.turn.to_radians())) };
    h.execute(&w, SetStock::new(&w, StockShape::Cylinder { diameter: job.dia, height: 120.0 }, at).expect("stock"));
    if job.carried {
        h.execute(&w, CreateSetup::new(&w, Some("Setup2"), Some("Setup1")).expect("Setup2"));
        h.execute(&w, SetSetupStockSource::new(&w, "Setup2", StockSource::FromPrevious).expect("carry"));
        h.execute(&w, ActivateSetup::new(&w, Some("Setup2")).expect("activate"));
    }
    // The tip that puts the end of the flute `under` the true top.
    let tip = job.dia - job.under - FLUTE;
    let of_face = matches!(job.cut, Cut::TraceOfFace | Cut::EngraveOfFace);
    let (x, y) = if of_face { (12.0, 8.0) } else { (4.0, 4.0) };
    h.execute(&w, ImportModel::from_mesh("part", cube(Point3::new(-x, -y, tip - 20.0), Point3::new(x, y, tip))));
    let mut add = |name: &str, tool: Tool, src: SrcRef, params: OpParams| {
        h.execute(&w, AddTool::new(&w, format!("T{name}").as_str(), tool).expect("tool"));
        h.execute(&w, CreateOperation::new(&w, name, format!("T{name}").as_str(), src, params).expect("create"));
        h.execute(&w, GenerateOperation::new(&w, name).unwrap_or_else(|e| panic!("{job:?} {name}: {e:?}")));
    };
    let part = || SrcRef::Entity("part".into());
    let along = |from: Point2, to: Point2, bottom: f64| {
        let mut p = slot(0.0, 6.0);
        if let OpParams::Slot { a, b, clearance_z, top_z, bottom_z, stepdown, .. } = &mut p {
            (*a, *b, *stepdown) = (from, to, 20.0);
            (*clearance_z, *top_z, *bottom_z) = (Height::fixed(job.dia + 25.0), Height::fixed(job.dia), Height::fixed(bottom));
        }
        p
    };
    if job.cut_ahead {
        add("Ahead", long_mill(), SrcRef::Stock, along(Point2::new(-10.0, 50.0), Point2::new(10.0, 50.0), job.dia - 4.0));
    }
    let necked = |base: Tool, shank_d: f64| Tool { flute_len: FLUTE, shank_d, shank_len: 40.0, holder_d: 20.0, holder_len: 25.0, ..base };
    let (tool, src, params) = match job.cut {
        Cut::Finish => {
            let mut p = seed_params(OpType::Finish3D.ordinal());
            let OpParams::Finish3D { pattern, stepover, tolerance, clearance_z, retract_z, top_z, bottom_z, .. } = &mut p else { panic!("a 3D Finish") };
            (*pattern, *stepover, *tolerance) = (FinishPattern::Scallop, Some(2.0), 0.05);
            (*clearance_z, *retract_z) = (Height::fixed(job.dia + 30.0), Some(Height::fixed(job.dia + 15.0)));
            (*top_z, *bottom_z) = (Height::fixed(job.dia), Height::fixed(tip));
            (necked(catalog_tool("BN-0600"), 4.0), part(), p)
        }
        Cut::Trace | Cut::Engrave | Cut::TraceOfFace | Cut::EngraveOfFace => {
            let kind = if matches!(job.cut, Cut::Trace | Cut::TraceOfFace) { OpType::Trace } else { OpType::Engrave };
            let mut p = seed_params(kind.ordinal());
            let (OpParams::Trace { clearance_z, retract_z, top_z, bottom_z, stepdown, .. }
            | OpParams::Engrave { clearance_z, retract_z, top_z, bottom_z, stepdown, .. }) = &mut p
            else {
                panic!("a Trace or an Engrave")
            };
            (*clearance_z, *retract_z) = (Height::fixed(job.dia + 30.0), Some(Height::fixed(job.dia + 15.0)));
            // Top must be in the span of the mesh, which ends under the true top. The path thus has a
            // first level at Top, and its kerf is clear: a thin neck is in air there, and a wide shank is not.
            (*top_z, *bottom_z, *stepdown) = (Height::fixed(job.dia - 1.0), Height::fixed(tip), 20.0);
            if of_face {
                // One level, from the true top: the neck is in the metal that the flutes leave.
                *top_z_of(&mut p) = Height::fixed(job.dia);
                (necked(catalog_tool("EM-0600-4FL"), 4.0), top_face(&w), p)
            } else {
                (necked(catalog_tool("EM-0600-4FL"), 10.0), SrcRef::Stock, p)
            }
        }
        cut => {
            let shank = if matches!(cut, Cut::Shank | Cut::ShankOfStock) { 10.0 } else { 4.0 };
            let src = if matches!(cut, Cut::Shank | Cut::Neck) { part() } else { SrcRef::Stock };
            (necked(catalog_tool("EM-0600-4FL"), shank), src, along(Point2::new(0.0, -20.0), Point2::new(0.0, 20.0), tip))
        }
    };
    add("Cut", tool, src, params);
    let tp = model::toolpath_of(&w, &model::find_by_name(&w, "Cut").expect("op")).expect("path");
    let post = posting::post_setup_unwritten(&w).map(|_| ()).map_err(|e| format!("{e:?}"));
    // A failed row shows what held it.
    println!("{job:?}: {:?} {:?}", tp.warnings.first(), post.as_ref().err());
    (tp.warnings.iter().any(|w| matches!(w, Warning::ShankHit { .. })), post.is_err())
}

const CUTS: [Cut; 9] = [Cut::Shank, Cut::Neck, Cut::ShankOfStock, Cut::NeckOfStock, Cut::Finish, Cut::Trace, Cut::Engrave, Cut::TraceOfFace, Cut::EngraveOfFace];

/// The heights of the issue between the two tops.
const BETWEEN: [(f64, f64); 3] = [(300.0, 0.5), (300.0, 0.15), (100.0, 0.15)];

/// The rows of the issue, on the bar of the setup and on one that the setup takes.
#[test]
fn a_band_between_the_mesh_and_the_true_top_holds_the_post() {
    let mut bad = Vec::new();
    for (dia, under) in BETWEEN {
        for cut in CUTS {
            for turn in [CORNER, SIDE] {
                for carried in [false, true] {
                    let job = Job { carried, ..job(dia, turn, cut, under) };
                    if held(job) != (true, true) {
                        bad.push(job);
                    }
                }
            }
        }
    }
    assert!(bad.is_empty(), "{} rows are not held: {bad:#?}", bad.len());
}

/// A band over the true top posts, as before.
#[test]
fn a_band_over_the_true_top_posts() {
    for dia in [100.0, 300.0] {
        for cut in CUTS {
            for turn in [CORNER, SIDE] {
                for carried in [false, true] {
                    let job = Job { carried, ..job(dia, turn, cut, -0.5) };
                    assert_eq!(held(job), (false, false), "{job:?}");
                }
            }
        }
    }
}

/// The grid of a cut ahead that is far from the crest does not clear the metal
/// over the mesh.
#[test]
fn a_cut_ahead_does_not_clear_the_metal_over_the_mesh() {
    for (dia, under) in BETWEEN {
        for cut in CUTS {
            let row = |under| Job { cut_ahead: true, ..job(dia, SIDE, cut, under) };
            assert!(held(row(under)).0, "{:?}", row(under));
            assert!(!held(row(-0.5)).0, "{:?}", row(-0.5));
        }
    }
}
