//! #9289: the cutter on a low hop beside a round stock. The mesh of a round
//! has 32 sides, and the true circle stands outside each of them: 0.24 mm at
//! 100 mm, 0.72 mm at 300 mm. The hop is a tangent of the circle, `deep` mm in
//! it, at the middle of a side or at a corner of the mesh. The shank and the
//! holder are as thin as the cutter, so the cutter alone is in question.
//!
//! Provenance: our own synthetic fixtures; no vendor material.
//!
//! Gate map (#9289): covers app::operation (generate, stock_top_law,
//! clearance_stock), sim::verify (rapids, round_stock), app::posting (the gate).
//! Lane shape: all tests here run in seconds.

use camcraft_app::cl::MoveKind;
use camcraft_app::commands::{AddTool, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, SetSetupStockSource, SetStock};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Point3, Triangle, cube};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::setup_stock::StockSource;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::Tool;
use camcraft_app::verify::Warning;
use camcraft_app::{model, posting};

use super::low_hop_beside_9001::{catalog_tool, drill, long_mill, slot};

/// The middle of a side of the mesh, and two of its corners, in degrees. At
/// `BETWEEN` the contact is in the middle of two rim samples of the cutter.
const SIDE: f64 = 84.375;
const CORNER: f64 = 90.0;
const BETWEEN: f64 = 78.75;

/// One job: a stock 30 mm high, and a drill with two holes on a tangent.
struct Job {
    stock: StockShape,
    /// The diameter of the drill, its shank and its holder.
    cutter: f64,
    /// How far the stock reaches at the contact.
    reach: f64,
    deg: f64,
    deep: f64,
    /// The height of the hop.
    hop: f64,
    /// The hop rides at Clearance too, not at Retract alone.
    at_clearance: bool,
    /// A round part as wide as the stock and 6 mm high, in place of a small box.
    wide_part: bool,
    /// A Slot in the stock before the drill, so its cuts are read too.
    cut_ahead: bool,
    /// Setup2 takes the stock of Setup1.
    carried: bool,
    /// The first hole is at the contact itself: the drill goes down there.
    dive: bool,
    /// The drill has the first hole only, so there is no hop.
    one_hole: bool,
}

fn round(dia: f64, deg: f64, deep: f64) -> Job {
    Job {
        stock: StockShape::Cylinder { diameter: dia, height: 30.0 },
        cutter: 6.0,
        reach: dia / 2.0,
        deg,
        deep,
        hop: 12.0,
        at_clearance: false,
        wide_part: false,
        cut_ahead: false,
        carried: false,
        dive: false,
        one_hole: false,
    }
}

/// A closed disc about the origin, from Z0 to `h`, finer than the mesh of a stock.
fn disc(r: f64, h: f64) -> Mesh {
    const N: usize = 256;
    let at = |k: usize, z: f64| {
        let (s, c) = (std::f64::consts::TAU * (k % N) as f64 / N as f64).sin_cos();
        Point3::new(r * c, r * s, z)
    };
    let mid = |z: f64| Point3::new(0.0, 0.0, z);
    let wedge = |k: usize| {
        let (a, b, c, d) = (at(k, 0.0), at(k + 1, 0.0), at(k + 1, h), at(k, h));
        [Triangle::new(a, b, c), Triangle::new(a, c, d), Triangle::new(mid(0.0), b, a), Triangle::new(mid(h), d, c)]
    };
    Mesh::from_facets((0..N).flat_map(wedge).collect())
}

/// The height of a rapid's low end, if it goes across (`true`) or straight down.
fn rapid(m: &camcraft_app::cl::Move, across: bool) -> Option<f64> {
    let far = (m.to.x - m.from.x).hypot(m.to.y - m.from.y);
    let is = if across { far > 20.0 } else { far < 1e-9 && m.to.z < m.from.z };
    (m.kind == MoveKind::Rapid && is).then(|| m.from.z.min(m.to.z))
}

/// Whether the hop (for a dive: the first rapid down) is named as a rapid in
/// stock, and whether the post is refused.
fn held(job: &Job) -> (bool, bool) {
    let w = camcraft_app::world::new_world();
    let mut h = History::default();
    if job.carried {
        h.execute(&w, CreateSetup::new(&w, Some("Setup1"), None).expect("Setup1"));
    }
    h.execute(&w, SetStock::new(&w, job.stock.clone(), Default::default()).expect("stock"));
    if job.carried {
        h.execute(&w, CreateSetup::new(&w, Some("Setup2"), Some("Setup1")).expect("Setup2"));
        h.execute(&w, SetSetupStockSource::new(&w, "Setup2", StockSource::FromPrevious).expect("carry"));
        h.execute(&w, camcraft_app::commands::ActivateSetup::new(&w, Some("Setup2")).expect("activate"));
    }
    let thin = Tool { diameter: job.cutter, flute_len: 30.0, shank_d: job.cutter, shank_len: 30.0, holder_d: job.cutter, holder_len: 25.0, ..catalog_tool("DR-0600") };
    h.execute(&w, AddTool::new(&w, "Drill", thin).expect("tool"));
    h.execute(&w, AddTool::new(&w, "Mill", long_mill()).expect("tool"));
    let part: Mesh = if job.wide_part {
        disc(job.reach, 6.0)
    } else {
        cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 6.0))
    };
    h.execute(&w, ImportModel::from_mesh("part", part));
    let mut add = |name: &str, tool: &str, src: SrcRef, params: OpParams| {
        h.execute(&w, CreateOperation::new(&w, name, tool, src, params).unwrap_or_else(|e| panic!("{name}: {e:?}")));
        h.execute(&w, GenerateOperation::new(&w, name).unwrap_or_else(|e| panic!("{name}: {e:?}")));
    };
    if job.cut_ahead {
        add("Slot1", "Mill", SrcRef::Stock, slot(0.0, 6.0));
    }
    let mut params = drill(0.0, job.hop, 3.0);
    let (s, c) = job.deg.to_radians().sin_cos();
    let (at, half) = (job.reach + job.cutter / 2.0 - job.deep, job.reach * 1.2);
    if let OpParams::Drill { holes, clearance_z, .. } = &mut params {
        for (hole, t) in holes.iter_mut().zip([if job.dive { 0.0 } else { -half }, half]) {
            hole.xy = Point2::new(c * at + s * t, s * at - c * t);
        }
        if job.one_hole {
            holes.truncate(1);
        }
        if job.at_clearance {
            *clearance_z = Height::fixed(job.hop);
        }
    }
    add("Drill1", "Drill", SrcRef::Entity("part".into()), params);
    let tp = model::toolpath_of(&w, &model::find_by_name(&w, "Drill1").expect("op")).expect("path");
    let at = tp.path.moves.iter().position(|m| rapid(m, !job.dive) == Some(job.hop)).expect("the rapid in question");
    (tp.warnings.contains(&Warning::RapidInStock { at }), posting::post_setup_unwritten(&w).is_err())
}

/// The rows of the issue: 0.05 mm in the true round is held at each angle, and
/// a cutter that is clear posts, also at a corner of the mesh.
#[test]
fn a_cutter_in_the_true_round_is_held_at_each_angle() {
    for (dia, most) in [(100.0, 0.2), (300.0, 0.7)] {
        for deg in [SIDE, CORNER, BETWEEN] {
            for deep in [0.05, 0.1, most] {
                assert_eq!(held(&round(dia, deg, deep)), (true, true), "{dia} mm at {deg}, {deep} mm in it");
            }
            assert_eq!(held(&round(dia, deg, -0.05)), (false, false), "{dia} mm at {deg}, clear");
        }
    }
}

/// A wide cutter went almost 0.5 mm into the round between two rim samples.
#[test]
fn a_wide_cutter_is_held_between_two_rim_samples() {
    for cutter in [20.0, 50.0] {
        let job = |deep| Job { cutter, ..round(100.0, BETWEEN, deep) };
        for deep in [0.05, 0.3] {
            assert_eq!(held(&job(deep)), (true, true), "{cutter} mm cutter, {deep} mm in it");
        }
        assert_eq!(held(&job(-0.05)), (false, false), "{cutter} mm cutter, clear");
    }
}

#[test]
fn a_box_reads_as_before() {
    let job = |deep| Job { stock: StockShape::Box { dx: 100.0, dy: 100.0, dz: 30.0 }, ..round(100.0, CORNER, deep) };
    assert_eq!(held(&job(0.05)), (true, true), "in the box");
    assert_eq!(held(&job(-0.05)), (false, false), "beside the box");
}

/// The re-reads that clear a rapid by the solids under the tool: with a low
/// part there and no facet of the stock's mesh, they read the rapid as clear.
#[test]
fn a_low_part_under_the_tool_does_not_clear_the_round() {
    for at_clearance in [false, true] {
        let job = |deep| Job { wide_part: true, at_clearance, ..round(100.0, SIDE, deep) };
        assert!(held(&job(0.1)).0, "at Clearance: {at_clearance}");
        assert!(!held(&job(-0.05)).0, "clear, at Clearance: {at_clearance}");
    }
}

/// The re-read against the cuts ahead does not clear the sliver, and a round
/// that comes from the setup before is read at its circle too.
#[test]
fn a_round_with_a_cut_ahead_or_from_the_setup_before_is_held() {
    for dia in [100.0, 300.0] {
        for (cut_ahead, carried) in [(true, false), (false, true)] {
            let job = |deep| Job { cut_ahead, carried, ..round(dia, SIDE, deep) };
            assert!(held(&job(0.1)).0, "{dia} mm, a cut ahead {cut_ahead}, carried {carried}");
            assert!(!held(&job(-0.05)).0, "clear: {dia} mm, a cut ahead {cut_ahead}, carried {carried}");
        }
    }
}

#[test]
fn a_rapid_down_into_the_true_round_is_held() {
    let job = |deep| Job { dive: true, ..round(100.0, SIDE, deep) };
    assert!(held(&job(0.1)).0, "down through the sliver");
    assert!(!held(&job(-0.05)).0, "down beside it");
}

/// The grid of the cuts ahead has no column in a sliver thinner than its cell,
/// so the re-read of a rapid down cleared it, and a drill with this one hole
/// posted with no finding.
#[test]
fn a_cut_ahead_does_not_clear_a_rapid_down_into_the_round() {
    for dia in [100.0, 300.0] {
        for deg in [SIDE, 50.625] {
            let job = |deep| Job { dive: true, one_hole: true, cut_ahead: true, ..round(dia, deg, deep) };
            for deep in [0.05, 0.1, 0.2] {
                assert_eq!(held(&job(deep)), (true, true), "{dia} mm at {deg}, {deep} mm in it");
            }
            assert_eq!(held(&job(-0.05)), (false, false), "{dia} mm at {deg}, clear");
        }
    }
}

/// The error of the mesh is sideways only: a hop level with the flat top is
/// clear, as before.
#[test]
fn a_hop_over_the_flat_top_posts() {
    let over = Job { hop: 30.0, ..round(100.0, SIDE, 20.0) };
    assert!(!held(&over).0, "level with the top");
    let under = Job { hop: 29.9, ..round(100.0, SIDE, 20.0) };
    assert!(held(&under).0, "0.1 mm under the top");
}
