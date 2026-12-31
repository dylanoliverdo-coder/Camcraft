//! #9328: the stock of a setup is a model whose mesh is not closed. The
//! simulation has no material under the gap, so after one earlier cut a Drill
//! went at rapid into the block there, and the job posted. The post is held,
//! and the finding names the stock.
//!
//! Provenance: the job of the issue, our own synthetic meshes; no vendor
//! material.
//!
//! Gate map (#9328): covers app::setup_stock_open, app::pick (winding),
//! app::posting.

use camcraft_app::commands::DeleteEntity;
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Triangle};

use super::*;

#[path = "open_own_stock_ways.rs"]
mod ways;
#[path = "open_own_stock_sheet.rs"]
mod sheet;

const DRILL: &str = "DR-0600";
/// The words of the finding of this clause.
const OPEN: &str = "is a model whose mesh is not closed";

/// The rectangle X `x0`..`x1`, Y-40..40 at Z12, seen from +Z.
fn strip(x0: f64, x1: f64) -> [Triangle; 2] {
    let [a, b, c, d] = [(x0, -40.0), (x1, -40.0), (x1, 40.0), (x0, 40.0)].map(|(x, y)| Point3::new(x, y, 12.0));
    [Triangle::new(a, b, c), Triangle::new(a, c, d)]
}

/// The block 80 x 80 x 12 of the issue, with `top` as its top.
fn blank(top: &[[Triangle; 2]]) -> Vec<Triangle> {
    let whole = cube(Point3::new(-40.0, -40.0, 0.0), Point3::new(40.0, 40.0, 12.0));
    let below = |f: &&Triangle| [f.a, f.b, f.c].iter().any(|p| p.z < 12.0);
    whole.facets.iter().filter(below).copied().chain(top.iter().flatten().copied()).collect()
}

fn closed() -> Vec<Triangle> {
    blank(&[strip(-40.0, -20.0), strip(-20.0, 10.0), strip(10.0, 40.0)])
}

/// The top at X10..40 is not there.
fn open() -> Vec<Triangle> {
    blank(&[strip(-40.0, -20.0), strip(-20.0, 10.0)])
}

/// No facet is missing, and the top at X10..40 faces the wrong way. The
/// simulation does not read the direction, so the block is there.
fn turned() -> Vec<Triangle> {
    let top = strip(10.0, 40.0).map(|f| Triangle::new(f.a, f.c, f.b));
    blank(&[strip(-40.0, -20.0), strip(-20.0, 10.0), top])
}

/// The same as [`open`], and its neighbour is there two times.
fn open_twice() -> Vec<Triangle> {
    blank(&[strip(-40.0, -20.0), strip(-20.0, 10.0), strip(-20.0, 10.0)])
}

/// The operation before the Drill in the gap.
#[derive(Clone, Copy, Debug)]
enum Before {
    Nothing,
    Drill,
    Face,
}

struct Job {
    world: World,
    h: History,
}

impl Job {
    /// `setups` setups (0: a document without setups) that state the model
    /// `facets` as their stock. The model is deleted after that. The operations
    /// are in the last setup.
    fn new(facets: Vec<Triangle>, setups: usize) -> Self {
        let world = new_world();
        let mut h = History::default();
        let part = cube(Point3::new(-8.0, -8.0, 0.0), Point3::new(8.0, 8.0, 5.0));
        h.execute(&world, ImportModel::from_mesh("part", part));
        h.execute(&world, ImportModel::from_mesh("blank", Mesh { facets: facets.into(), solids: Default::default() }));
        for name in [TOOL, DRILL] {
            let tool = catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("tool");
            h.execute(&world, AddTool::new(&world, name, tool).expect("add tool"));
        }
        for i in 1..=setups {
            let before = (i > 1).then(|| format!("Setup{}", i - 1));
            let name = format!("Setup{i}");
            h.execute(&world, CreateSetup::new(&world, Some(&name), before.as_deref()).expect("setup"));
            set_stock(&world, &mut h, &name, StockShape::FromModel { source: "blank".into() }, 0.0);
        }
        if setups == 0 {
            // A document without setups has one stock of its own.
            h.execute(&world, SetStock::new(&world, StockShape::FromModel { source: "blank".into() }, Location::default()).expect("stock"));
        }
        h.execute(&world, DeleteEntity::new(&world, "blank").expect("delete"));
        Self { world, h }
    }

    fn drill(&mut self, name: &str, top: f64, at: &[(f64, f64)]) {
        let hole = |&(x, y): &(f64, f64)| Hole { xy: Point2::new(x, y), radius: 3.0, entry_z: top, floor_z: 6.0, through: false, stepped: false };
        let params = OpParams::Drill {
            clearance_z: Height::fixed(32.0),
            retract_z: Some(Height::fixed(top + 1.0)),
            top_z: Height::fixed(top),
            bottom_z: None,
            cycle: CycleChoice::Drill,
            peck: 0.0,
            dwell: 0.0,
            feed: 300.0,
            plunge_feed: 90.0,
            holes: at.iter().map(hole).collect(),
            cross: vec![],
            break_through: None,
            break_through_from: Default::default(),
            picks: Default::default(),
            deep_peck: None,
        };
        let op = CreateOperation::new(&self.world, name, DRILL, SrcRef::Entity("part".into()), params).expect("drill");
        self.h.execute(&self.world, op);
    }

    /// A Face to Z11 in the last setup, or in the document without setups.
    fn face(&mut self) {
        if let Some(last) = camcraft_app::setup::names(&self.world).pop() {
            face_from(&self.world, &mut self.h, &last, "First", 11.0, 32.0);
            return;
        }
        let mut params = face(11.0);
        if let OpParams::Face { clearance_z, .. } = &mut params {
            *clearance_z = Height::fixed(32.0);
        }
        self.h.execute(&self.world, CreateOperation::new(&self.world, "First", TOOL, SrcRef::Stock, params).expect("face"));
    }

    /// The job of the issue: `before`, then the Drill at X25 from Z9.
    fn cut(mut self, before: Before) -> Self {
        match before {
            Before::Nothing => {}
            Before::Drill => self.drill("First", 13.0, &[(-30.0, 0.0)]),
            Before::Face => self.face(),
        }
        self.drill("Last", 9.0, &[(25.0, -30.0), (25.0, 30.0)]);
        self.h.execute(&self.world, RegenerateProgram::new(&self.world));
        self
    }

    /// A job that is right on a closed block: a Face to Z11, then a Drill from it.
    fn right(mut self) -> Self {
        self.face();
        self.drill("Last", 11.0, &[(25.0, -30.0), (25.0, 30.0)]);
        self.h.execute(&self.world, RegenerateProgram::new(&self.world));
        self
    }

    fn post(&self) -> Result<(), String> {
        posting::post_setup_unwritten(&self.world).map(|_| ()).map_err(|e| e.to_string())
    }
}

/// The findings of this clause.
fn named(world: &World) -> Vec<String> {
    posting::verification_report(world).problems.into_iter().filter(|p| p.contains(OPEN)).collect()
}

/// The table of the issue. Each row is refused; an open mesh is named.
#[test]
fn a_drill_into_the_gap_of_an_open_stock_does_not_post() {
    let mut wrong = Vec::new();
    for (what, facets, is_open) in [
        ("closed", closed(), false),
        ("a part of the top is turned", turned(), false),
        ("open", open(), true),
        ("open, a neighbour two times", open_twice(), true),
    ] {
        for before in [Before::Nothing, Before::Drill, Before::Face] {
            for setups in [0, 1, 3] {
                let j = Job::new(facets.clone(), setups).cut(before);
                let (posted, lines) = (j.post(), named(&j.world));
                if posted.is_ok() || lines.len() != usize::from(is_open) {
                    wrong.push(format!("{what}, {before:?}, {setups} setup(s): posted {}, {lines:?}", posted.is_ok()));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
