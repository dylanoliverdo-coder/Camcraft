//! #9335: the cutter on a low hop beside a round bar that lies on its side. The
//! outline that the rapid law read is narrower than the bar: a hop 0.3 mm in a
//! 100 mm bar posted, and 0.5 mm in one of 300 mm. The hop is
//! `deep` mm in the bar at its widest line, 5 mm under the axis. The shank and the
//! holder are as thin as the cutter, so the cutter alone is in question.
//!
//! Provenance: our own synthetic fixtures; no vendor material.
//!
//! Gate map (#9335): covers app::operation (generate, stock_top_law, prior_reread,
//! clearance_stock), sim::verify (rapids, round_bar), app::posting (the gate).
//! Lane shape: all tests here run in seconds.

use camcraft_app::cl::MoveKind;
use camcraft_app::commands::{ActivateSetup, AddTool, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, SetSetupStockSource, SetStock};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Point3, cube, quat_from_axis_angle, quat_mul};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::setup_stock::StockSource;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::Tool;
use camcraft_app::verify::Warning;
use camcraft_app::{model, posting};

use super::low_hop_beside_9001::{catalog_tool, drill, long_mill, slot};

/// The turn of the bar about its own axis, in degrees: a corner of the mesh at
/// the widest line and on top, or the middle of a side there.
const CORNER: f64 = 0.0;
const SIDE: f64 = 5.625;

/// The contact of [`Way::DownHigh`], in degrees over the widest line: the middle
/// of a side at `CORNER`. No other law reads the metal there, and a bar with this
/// turn has a grid of the cuts ahead.
const HIGH: f64 = 28.125;

/// The part of the drill's way that is in question.
#[derive(Clone, Copy, PartialEq)]
enum Way {
    /// The hop along the bar, 5 mm under its axis.
    Beside,
    /// The rapid down beside the bar, to 6 mm under its axis.
    Down,
    /// The rapid down on the round over its axis, at [`HIGH`].
    DownHigh,
    /// The hop across the bar, over its top.
    Over,
    /// The rapid down at X, Y to this height. The ends of the bar are at Y -60 and 60.
    At(f64, f64, f64),
}

struct Job {
    dia: f64,
    turn: f64,
    deep: f64,
    way: Way,
    /// The hop rides at Clearance too, not at Retract alone.
    at_clearance: bool,
    /// A Slot in the top of the bar before the drill, so its cuts are read too.
    cut_ahead: bool,
    /// Setup2 takes the stock of Setup1.
    carried: bool,
    /// The source of the drill is the stock, not the model in it.
    of_stock: bool,
}

fn bar(dia: f64, turn: f64, deep: f64) -> Job {
    Job { dia, turn, deep, way: Way::Beside, at_clearance: false, cut_ahead: false, carried: false, of_stock: false }
}

/// Whether the rapid in question goes across, not down.
fn across(way: Way) -> bool {
    matches!(way, Way::Beside | Way::Over)
}

/// Whether the rapid in question is named as a rapid in stock (or the drill is
/// refused for it), and whether the post is refused. The bar is 120 mm long, along Y, and lies on Z0.
fn held(job: &Job) -> (bool, bool) {
    let r = job.dia / 2.0;
    let w = camcraft_app::world::new_world();
    let mut h = History::default();
    if job.carried {
        h.execute(&w, CreateSetup::new(&w, Some("Setup1"), None).expect("Setup1"));
    }
    let lay = quat_from_axis_angle(0, -std::f64::consts::FRAC_PI_2);
    let at = Location { pos: Point3::new(0.0, -60.0, r), rot: quat_mul(lay, quat_from_axis_angle(2, job.turn.to_radians())) };
    h.execute(&w, SetStock::new(&w, StockShape::Cylinder { diameter: job.dia, height: 120.0 }, at).expect("stock"));
    if job.carried {
        h.execute(&w, CreateSetup::new(&w, Some("Setup2"), Some("Setup1")).expect("Setup2"));
        h.execute(&w, SetSetupStockSource::new(&w, "Setup2", StockSource::FromPrevious).expect("carry"));
        h.execute(&w, ActivateSetup::new(&w, Some("Setup2")).expect("activate"));
    }
    let thin = Tool { diameter: 6.0, flute_len: 30.0, shank_d: 6.0, shank_len: 30.0, holder_d: 6.0, holder_len: 25.0, ..catalog_tool("DR-0600") };
    h.execute(&w, AddTool::new(&w, "Drill", thin).expect("tool"));
    h.execute(&w, AddTool::new(&w, "Mill", long_mill()).expect("tool"));
    h.execute(&w, ImportModel::from_mesh("part", cube(Point3::new(-10.0, -10.0, r - 5.0), Point3::new(10.0, 10.0, r + 5.0))));
    // The refusal of the generator, if any.
    let mut add = |name: &str, tool: &str, src: SrcRef, params: OpParams| -> Option<String> {
        h.execute(&w, CreateOperation::new(&w, name, tool, src, params).unwrap_or_else(|e| panic!("{name}: {e:?}")));
        match GenerateOperation::new(&w, name) {
            Ok(c) => h.execute(&w, c),
            Err(e) => return Some(format!("{e:?}")),
        };
        None
    };
    if job.cut_ahead {
        let mut cut = slot(0.0, 6.0);
        if let OpParams::Slot { clearance_z, top_z, bottom_z, .. } = &mut cut {
            (*clearance_z, *top_z, *bottom_z) = (Height::fixed(job.dia + 25.0), Height::fixed(job.dia), Height::fixed(job.dia - 4.0));
        }
        assert_eq!(add("Slot1", "Mill", SrcRef::Stock, cut), None);
    }
    // The height of the rapid's low end, the plane of the holes, and the holes.
    let high = r * HIGH.to_radians().sin();
    let edge = |up: f64| (r * r - up * up).sqrt() + 3.0 - job.deep;
    let (low, plane, holes) = match job.way {
        Way::Beside => (r - 5.0, r - 6.0, vec![Point2::new(edge(0.0), -80.0), Point2::new(edge(0.0), 80.0)]),
        Way::Down => (r - 6.0, r - 6.0, vec![Point2::new(edge(0.0), 0.0)]),
        Way::DownHigh => (r + high, r + high, vec![Point2::new(edge(high), 0.0)]),
        Way::At(x, y, z) => (z, z, vec![Point2::new(x, y)]),
        // Of the stock, a Top under the bar's own is held for the feed down to it.
        Way::Over => (job.dia - job.deep, if job.of_stock { job.dia - job.deep } else { r - 6.0 }, vec![Point2::new(-r - 10.0, -40.0), Point2::new(r + 10.0, -40.0)]),
    };
    let hop = if across(job.way) { low } else { job.dia + 10.0 };
    let mut params = drill(0.0, hop, 3.0);
    if let OpParams::Drill { holes: list, clearance_z, top_z, .. } = &mut params {
        let one = list[0];
        *list = holes.iter().map(|xy| camcraft_app::drilling::Hole { xy: *xy, entry_z: plane - 2.0, floor_z: plane - 4.0, ..one }).collect();
        *top_z = Height::fixed(plane);
        *clearance_z = Height::fixed(if job.at_clearance { hop } else { job.dia + 25.0 });
    }
    let src = if job.of_stock { SrcRef::Stock } else { SrcRef::Entity("part".into()) };
    if let Some(refusal) = add("Drill1", "Drill", src, params) {
        // The R plane law reads the mesh: where that is in the metal too, there is no path.
        assert!(refusal.contains("would cross uncut stock") && !across(job.way), "{refusal}");
        return (true, true);
    }
    let tp = model::toolpath_of(&w, &model::find_by_name(&w, "Drill1").expect("op")).expect("path");
    let ours = |m: &camcraft_app::cl::Move| {
        let far = (m.to.x - m.from.x).hypot(m.to.y - m.from.y);
        let way = if across(job.way) { far > 20.0 } else { far < 1e-9 && m.to.z < m.from.z };
        m.kind == MoveKind::Rapid && way && (m.from.z.min(m.to.z) - low).abs() < 1e-9
    };
    let at = tp.path.moves.iter().position(ours).expect("the rapid in question");
    let post = posting::post_setup_unwritten(&w);
    // A failed row shows what held it.
    println!("{:?} {:?}", tp.warnings, post.as_ref().err());
    (tp.warnings.contains(&Warning::RapidInStock { at }), post.is_err())
}

/// The rows of the issue.
#[test]
fn a_cutter_in_a_bar_that_lies_is_held_at_each_turn() {
    for dia in [100.0, 300.0] {
        for turn in [CORNER, SIDE] {
            for deep in [0.05, 0.1, 0.2, 0.3, 0.5, 1.0] {
                assert_eq!(held(&bar(dia, turn, deep)), (true, true), "{dia} mm turned {turn}, {deep} mm in it");
            }
            assert_eq!(held(&bar(dia, turn, -0.05)), (false, false), "{dia} mm turned {turn}, clear");
        }
    }
}

/// The re-reads at Clearance and against the cuts ahead do not clear the metal,
/// and a bar that comes from the setup before is read at its round too.
#[test]
fn a_reread_does_not_clear_the_cutter_in_the_bar() {
    for dia in [100.0, 300.0] {
        for (at_clearance, cut_ahead, carried) in [(true, false, false), (false, true, false), (true, true, false), (false, false, true)] {
            let job = |deep| Job { at_clearance, cut_ahead, carried, ..bar(dia, SIDE, deep) };
            let what = format!("{dia} mm, at Clearance {at_clearance}, a cut ahead {cut_ahead}, carried {carried}");
            for deep in [0.1, 0.5] {
                assert!(held(&job(deep)).0, "{deep} mm in it: {what}");
            }
            assert!(!held(&job(-0.05)).0, "clear: {what}");
        }
    }
}

/// A rapid down, with and without a cut ahead: the grid of the cuts has no column
/// in a contact thinner than its cell, under the axis or over it.
#[test]
fn a_rapid_down_into_the_bar_is_held() {
    for dia in [100.0, 300.0] {
        for (way, cut_ahead) in [(Way::Down, false), (Way::Down, true), (Way::DownHigh, false), (Way::DownHigh, true)] {
            for turn in [CORNER, SIDE] {
                let job = |deep| Job { way, cut_ahead, ..bar(dia, turn, deep) };
                let what = format!("{dia} mm turned {turn}, high {}, a cut ahead {cut_ahead}", way == Way::DownHigh);
                for deep in [0.1, 0.3] {
                    assert!(held(&job(deep)).0, "{deep} mm in it: {what}");
                }
            }
        }
        for cut_ahead in [false, true] {
            assert_eq!(held(&Job { way: Way::Down, cut_ahead, ..bar(dia, SIDE, -0.05) }), (false, false), "{dia} mm, clear, a cut ahead {cut_ahead}");
        }
    }
}

/// Beside an end face, the rim alone meets the bar. The grid of the cuts ahead
/// cleared the rapid down there, 0.16 to 0.42 mm in uncut metal.
#[test]
fn a_rapid_down_past_an_end_face_is_held() {
    let job = |x, y, z| Job { way: Way::At(x, y, z), cut_ahead: true, ..bar(100.0, CORNER, 0.0) };
    for (x, z) in [(49.5, 62.5), (48.0, 67.35), (45.0, 73.95)] {
        for y in [-62.75, 62.75] {
            assert_eq!(held(&job(x, y, z)), (true, true), "X{x} Y{y}, down to Z{z}");
        }
    }
    for y in [-64.0, 64.0] {
        assert_eq!(held(&job(49.5, y, 62.5)), (false, false), "Y{y}, 1 mm clear of the end");
    }
}

/// With a side of the mesh on top, the bar is higher than its mesh.
#[test]
fn a_hop_over_the_top_is_read_at_the_true_top() {
    for dia in [100.0, 300.0] {
        for turn in [CORNER, SIDE] {
            for at_clearance in [false, true] {
                let job = |deep| Job { way: Way::Over, at_clearance, ..bar(dia, turn, deep) };
                assert!(held(&job(0.1)).0, "{dia} mm turned {turn}, at Clearance {at_clearance}: 0.1 mm in it");
                assert!(!held(&job(-0.05)).0, "{dia} mm turned {turn}, at Clearance {at_clearance}: over it");
            }
        }
    }
}

/// Where the stock is the source, no stock is judged beside it, and the re-read
/// at Clearance had the mesh alone: it cleared a hop over the mesh in the bar.
#[test]
fn a_hop_over_the_top_is_held_where_the_stock_is_the_source() {
    for dia in [100.0, 300.0] {
        for turn in [CORNER, SIDE] {
            for at_clearance in [false, true] {
                let job = |deep| Job { way: Way::Over, at_clearance, of_stock: true, ..bar(dia, turn, deep) };
                let what = format!("{dia} mm turned {turn}, at Clearance {at_clearance}");
                for deep in [0.05, 0.1, 0.3, 0.6] {
                    assert_eq!(held(&job(deep)), (true, true), "{deep} mm in it: {what}");
                }
                assert_eq!(held(&job(-0.05)), (false, false), "clear: {what}");
            }
        }
    }
}

/// The grid of the cuts ahead does not clear the metal over the mesh.
#[test]
fn a_cut_ahead_does_not_clear_a_hop_over_the_top() {
    for dia in [100.0, 300.0] {
        for turn in [CORNER, SIDE] {
            for (at_clearance, of_stock) in [(false, false), (true, false), (false, true), (true, true)] {
                let job = |deep| Job { way: Way::Over, at_clearance, of_stock, cut_ahead: true, ..bar(dia, turn, deep) };
                let what = format!("{dia} mm turned {turn}, at Clearance {at_clearance}, of the stock {of_stock}");
                for deep in [0.1, 0.6] {
                    assert!(held(&job(deep)).0, "{deep} mm in it: {what}");
                }
                assert!(!held(&job(-0.05)).0, "clear: {what}");
            }
        }
    }
}
