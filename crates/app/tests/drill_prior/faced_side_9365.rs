//! #9365: Setup1 faces a plate of 80 x 80 x 30 and Setup2 stands it on its edge, so
//! the faced plane is a side of the stock there. The rapid law read that side up to
//! 0.25 mm too short: a drill that went along it at rapid, or down beside it, was in
//! the metal, and the job posted. The drill, its shank and its holder have one
//! diameter, so the cutter alone is in question.
//!
//! Provenance: the job of the issue, our own synthetic fixture; no vendor material.
//!
//! Gate map (#9365): covers app::rest (cut_side, round_rim, highest),
//! app::operation (carried_stock), app::posting (the gate).
//! Lane shape: all tests here run in seconds.

use camcraft_app::cl::{Move, MoveKind};
use camcraft_app::commands::{
    ActivateSetup, AddTool, AlignPartToSetup, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, SetStock,
};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::operation::{CARRIED_OUTSIDE_DECLARED, CARRIED_OUTSIDE_NOTED, Height, OpParams, OpType, SrcRef, seed_params};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::Tool;
use camcraft_app::verify::Warning;
use camcraft_app::{model, posting};
use flecs_ecs::prelude::World;

use super::low_hop_beside_9001::{catalog_tool, drill, long_mill, slot};

/// The height of the hop, and of the plane that the drill rapids down to.
const HOP: f64 = 12.0;

struct Job {
    /// The diameter of the two cutters: the grid cell comes from it.
    cutter: f64,
    /// Setup1 faces to this height; without one it cuts a slot only.
    faced: Option<f64>,
    /// The turn of Setup2 about X, and about Y (degrees). One of them is 0.
    turn: (f64, f64),
}

impl Job {
    fn new(cutter: f64, faced: f64) -> Self {
        Job { cutter, faced: Some(faced), turn: (90.0, 0.0) }
    }

    fn face(to: f64) -> OpParams {
        let mut p = seed_params(OpType::Face.ordinal());
        let OpParams::Face { clearance_z, cut_z, top_z, stepdown, stepover, .. } = &mut p else { panic!("a face") };
        (*clearance_z, *cut_z, *top_z) = (Height::fixed(50.0), Height::fixed(to), Some(Height::fixed(30.0)));
        (*stepdown, *stepover) = (Some(4.0), 3.0);
        p
    }

    /// The two setups, with Setup2 active.
    fn setups(&self) -> (World, History) {
        let w = camcraft_app::world::new_world();
        let mut h = History::default();
        let d = self.cutter;
        h.execute(&w, CreateSetup::new(&w, Some("Setup1"), None).expect("Setup1"));
        h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 80.0, dy: 80.0, dz: 30.0 }, Default::default()).expect("stock"));
        let thin = Tool { diameter: d, flute_len: 50.0, shank_d: d, shank_len: 30.0, holder_d: d, holder_len: 25.0, ..catalog_tool("DR-0600") };
        for (name, tool) in [("Drill", thin), ("Mill", Tool { diameter: d, shank_d: d, ..long_mill() })] {
            h.execute(&w, AddTool::new(&w, name, tool).expect("tool"));
        }
        h.execute(&w, ImportModel::from_mesh("part", cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 6.0))));
        let cut = self.faced.map_or_else(|| slot(0.0, d), Job::face);
        h.execute(&w, CreateOperation::new(&w, "Cut1", "Mill", SrcRef::Stock, cut).expect("cut"));
        h.execute(&w, GenerateOperation::new(&w, "Cut1").expect("cut path"));
        h.execute(&w, CreateSetup::new(&w, Some("Setup2"), Some("Setup1")).expect("Setup2"));
        h.execute(&w, AlignPartToSetup::angles(&w, "Setup2", [self.turn.0, self.turn.1, 0.0]).expect("turn"));
        h.execute(&w, ActivateSetup::new(&w, Some("Setup2")).expect("activate"));

        (w, h)
    }

    /// Does the post refuse the job with the drill `deep` mm in the faced side, and is
    /// the rapid in question named (or the dive refused before there is a path)?
    fn held(&self, deep: f64, dive: bool) -> bool {
        let ((w, mut h), d) = (self.setups(), self.cutter);
        // The part turns about its centre at Z3: the faced plane is this far out.
        let out = self.faced.unwrap_or(30.0) - 3.0 + d / 2.0 - deep;
        let mut params = drill(0.0, HOP, d / 2.0);
        let OpParams::Drill { holes, .. } = &mut params else { panic!("a drill") };
        for (hole, t) in holes.iter_mut().zip([if dive { 0.0 } else { -70.0 }, 70.0]) {
            hole.xy = if self.turn.1 == 0.0 { Point2::new(t, -self.turn.0.signum() * out) } else { Point2::new(self.turn.1.signum() * out, t) };
        }
        if dive {
            holes.truncate(1);
        }
        h.execute(&w, CreateOperation::new(&w, "Drill1", "Drill", SrcRef::Entity("part".into()), params).expect("drill"));
        let refused = |w: &_| posting::post_setup_unwritten(w).is_err();
        match GenerateOperation::new(&w, "Drill1") {
            Ok(path) => h.execute(&w, path),
            // The R plane law reads the same box: this drill gets no path at all.
            Err(e) => {
                let e = format!("{e:?}");
                assert!(dive && e.contains("the rapid down to R would cross uncut stock"), "{e}");
                assert!(refused(&w), "no path, and the job posts");
                return true;
            }
        }
        let tp = model::toolpath_of(&w, &model::find_by_name(&w, "Drill1").expect("op")).expect("path");
        let in_question = |m: &Move| {
            let far = (m.to.x - m.from.x).hypot(m.to.y - m.from.y);
            let way = if dive { far < 1e-9 && m.to.z < m.from.z } else { far > 20.0 };
            m.kind == MoveKind::Rapid && way && (m.from.z.min(m.to.z) - HOP).abs() < 1e-9
        };
        let at = tp.path.moves.iter().position(in_question).expect("the rapid in question");
        let named = tp.warnings.contains(&Warning::RapidInStock { at });
        let post = posting::post_setup_unwritten(&w).map(|_| ()).map_err(|e| format!("{e:?}"));
        assert_eq!(named, post.is_err(), "{deep} mm in it, down: {dive}: {:?}, {post:?}", tp.warnings);
        named
    }

    fn row(&self, in_it: &[f64], clear: &[f64], what: &str) {
        for dive in [false, true] {
            for deep in in_it {
                assert!(self.held(*deep, dive), "{what}: {deep} mm in the faced side, down: {dive}");
            }
            for gap in clear {
                assert!(!self.held(-gap, dive), "{what}: {gap} mm clear of the faced side, down: {dive}");
            }
        }
    }
}

/// The four rows of the issue that posted.
#[test]
fn a_rapid_into_a_faced_side_is_held() {
    for (cutter, faced) in [(12.0, 28.0), (12.0, 29.5), (6.0, 29.0), (6.0, 27.9)] {
        Job::new(cutter, faced).row(&[0.05, 0.1, 0.2], &[0.05, 0.8], &format!("{cutter} mm to Z{faced}"));
    }
}

#[test]
fn the_faced_side_is_held_at_each_turn_on_an_edge() {
    for turn in [(-90.0, 0.0), (0.0, 90.0), (0.0, -90.0)] {
        Job { turn, ..Job::new(12.0, 28.0) }.row(&[0.2], &[0.05], &format!("turned {turn:?}"));
    }
}

/// These rows did not change: a side that nothing cut.
#[test]
fn an_uncut_side_reads_as_before() {
    Job { faced: None, ..Job::new(12.0, 30.0) }.row(&[0.05], &[0.05], "a slot, no face");
}

/// Setup2 declares a box of its own. The metal between its side and the true face is
/// in no column of the grid, and a drill feeds down through it: the post is refused.
/// With the declared side at the face, nothing stands outside.
#[test]
fn a_feed_in_the_faced_side_beside_the_declared_stock_is_refused() {
    let carried = |side: f64| {
        let (w, mut h) = Job::new(12.0, 28.0).setups();
        // The stock stands from Y-25 to Y3 and from Z-37 to Z43.
        let at = Location { pos: Point3::new(0.0, (side + 3.0) / 2.0, -37.0), ..Default::default() };
        h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 80.0, dy: 3.0 - side, dz: 80.0 }, at).expect("declared stock"));
        // 0.1 mm of the drill is in the metal, and it starts over the stock.
        let mut params = drill(0.0, 46.0, 6.0);
        let OpParams::Drill { holes, top_z, .. } = &mut params else { panic!("a drill") };
        *top_z = Height::fixed(45.0);
        holes.truncate(1);
        holes[0].xy = Point2::new(0.0, -25.0 - 6.0 + 0.1);
        h.execute(&w, CreateOperation::new(&w, "Drill1", "Drill", SrcRef::Entity("part".into()), params).expect("drill"));
        h.execute(&w, GenerateOperation::new(&w, "Drill1").expect("path"));
        let tp = model::toolpath_of(&w, &model::find_by_name(&w, "Drill1").expect("op")).expect("path");
        let said = |head: &str| tp.path.notes.iter().any(|n| n.starts_with(head));
        let post = posting::post_setup_unwritten(&w).map(|_| ()).map_err(|e| format!("{e:?}"));
        (said(CARRIED_OUTSIDE_DECLARED), said(CARRIED_OUTSIDE_NOTED), post, format!("{:?} {:?}", tp.path.notes, tp.warnings))
    };
    let (refused, noted, post, all) = carried(-24.8);
    assert!(refused && !noted, "{post:?} {all}");
    assert!(post.expect_err("refused").contains(CARRIED_OUTSIDE_DECLARED));
    let (refused, noted, post, all) = carried(-25.0);
    assert!(!refused && !noted && post.is_ok(), "at the face: {post:?} {all}");
}
