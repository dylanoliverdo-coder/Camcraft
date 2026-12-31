//! The path kernel works in CamCraft only (`camcraft_pathkernel::host`): a
//! program that is not CamCraft gets no region and no plan, and CamCraft
//! gets them when it selects the V2 planner.
//!
//! Gate map: covers app::operation (planner_choice), pathkernel::host.
//!
//! One test in a target of its own: the flag belongs to the process, and
//! each other test that starts the V2 planner sets it.

use camcraft_app::operation::planner_choice::Planner;
use camcraft_motion::geo2d::{Point2, Region};
use camcraft_motion::pathkernel::region::EMPTY_CENTER;
use camcraft_motion::pathkernel::{
    Bounds, Chain, ChainRegion, MaterialSide, PlanarRegion, PlannerEngine, Selection, ToolShape, WorkPlane, host, plan::Plan, region as area,
};

const REFUSED: Option<&str> = Some("Error 0; no_usecase - contact maintainer");

/// What each door of the kernel says: a region of chains, a region of an
/// area by its parts (an empty one, so that an open door names that), an
/// area of a picked square, and a plan.
fn doors() -> [Option<&'static str>; 4] {
    let at = |x: f64, y: f64| Point2::new(x, y);
    let plane = || WorkPlane::planar([0.0; 3], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]).expect("a plane");
    let tool = || ToolShape::disc(3.0, 0.0, true, 10.0).expect("a tool");
    let line = Selection::new(vec![Chain::open(vec![at(0.0, 0.0), at(10.0, 0.0)]).expect("a line")]).expect("a selection");
    let square = Selection::face(vec![at(0.0, 0.0), at(40.0, 0.0), at(40.0, 40.0), at(0.0, 40.0)], Vec::new()).expect("a square");
    let bounds = Bounds::new(None, Region::default(), 0.0, -5.0).expect("the bounds");
    let none = Region::default;
    [
        ChainRegion::new(plane(), &line, none(), tool()).err().map(|r| r.reason()),
        PlanarRegion::new(plane(), none(), MaterialSide::Inside, Vec::new(), Vec::new(), none(), none(), tool()).err().map(|r| r.reason()),
        area(&square, MaterialSide::Inside, &bounds, plane(), tool(), 0.0).err().map(|r| r.reason()),
        Plan::new(Vec::new()).err().map(|r| r.reason()),
    ]
}

#[test]
fn a_different_program_gets_no_path() {
    if host::FOR_TESTS {
        println!("skipped: built together with the tests of the kernel, which open it");
        return;
    }
    assert_eq!(doors(), [REFUSED; 4]);
    // The old planner does not open the kernel.
    assert_eq!(Planner { env: None, v2: false }.engine(), PlannerEngine::Old);
    assert_eq!(doors(), [REFUSED; 4]);
    // CamCraft selects the V2 planner.
    assert_eq!(Planner { env: None, v2: true }.engine(), PlannerEngine::New);
    assert_eq!(doors(), [None, Some(EMPTY_CENTER), None, None]);
}
