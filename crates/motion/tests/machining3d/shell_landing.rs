//! #10184: on Offset shells the helix that stands in for a Ramp lands on the
//! height of a disc wider than the tool's, so it can end over the pass start.
//! The next feed then went down through a full stepdown of solid at up to 89
//! degrees, with no word. A Ramp with no angle takes no such helix (refused by
//! name); each other entry keeps it, and the path note names the drop.
//!
//! The judge is a height map of the stock of its own (`height_judge`).
//!
//! Gate map: covers camcraft_motion::machining3d (descent, descent_ramp,
//! descent_place, shell).
//! Provenance: our own regression from the review of #10221 (a plus-shaped
//! pocket, 32 x 16 and 16 x 32, 10 deep); no vendor material.

use super::height_judge::{HeightMap, judge};

use camcraft_motion::approach::{CENTER_CUT_REFUSAL, NO_RAMP_NO_HELIX};
use camcraft_motion::cl::Toolpath;
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::links::Links;
use camcraft_motion::machining2d::PocketStrategy;
use camcraft_motion::machining3d::{Pocket3DParams, pocket3d, pocket3d_offset, pocket3d_offset_with_rest};

const DEEP: f64 = 10.0;
const HALF: f64 = 21.0;
const DROP: &str = "the helix ends over the pass start";

/// A 42 x 42 block with a plus-shaped pocket, arms 16 wide and 32 long.
fn plus() -> (Vec<Triangle>, Region) {
    let lines = [-HALF, -16.0, -8.0, 8.0, 16.0, HALF];
    let under = -DEEP - 4.0;
    let z = |x: f64, y: f64| {
        let (x, y) = (x.abs(), y.abs());
        if x > HALF || y > HALF {
            under
        } else if (x < 8.0 && y < 16.0) || (x < 16.0 && y < 8.0) {
            -DEEP
        } else {
            0.0
        }
    };
    let mut f = Vec::new();
    let mut quad = |q: [(f64, f64, f64); 4]| {
        let v = q.map(|(x, y, z)| Point3::new(x, y, z));
        f.push(Triangle::new(v[0], v[1], v[2]));
        f.push(Triangle::new(v[0], v[2], v[3]));
    };
    for y in lines.windows(2) {
        for x in lines.windows(2) {
            let ((x0, x1), (y0, y1)) = ((x[0], x[1]), (y[0], y[1]));
            let (cx, cy) = ((x0 + x1) * 0.5, (y0 + y1) * 0.5);
            let top = z(cx, cy);
            quad([(x0, y0, top), (x1, y0, top), (x1, y1, top), (x0, y1, top)]);
            quad([(x0, y0, under), (x0, y1, under), (x1, y1, under), (x1, y0, under)]);
            for (o, a, b) in [
                (z(x1 + 0.1, cy), (x1, y0), (x1, y1)),
                (z(x0 - 0.1, cy), (x0, y1), (x0, y0)),
                (z(cx, y1 + 0.1), (x1, y1), (x0, y1)),
                (z(cx, y0 - 0.1), (x0, y0), (x1, y0)),
            ] {
                if top > o {
                    quad([(a.0, a.1, o), (b.0, b.1, o), (b.0, b.1, top), (a.0, a.1, top)]);
                }
            }
        }
    }
    let sq = [(-HALF, -HALF), (HALF, -HALF), (HALF, HALF), (-HALF, HALF)].map(|(x, y)| Point2::new(x, y));
    (f, Region::new(vec![Loop::new(sq.to_vec()).expect("loop")]).expect("region"))
}

fn job(strategy: PocketStrategy, entry: Entry3D, angle: f64, centre: bool) -> Pocket3DParams {
    let mut links = Links::ROUGH3D;
    links.approach.ramp_angle = angle;
    links.approach.center_cutting = centre;
    Pocket3DParams {
        pass_start: Default::default(),
        tool_diameter: 8.0,
        stepover: 2.4,
        stock_to_leave: 0.0,
        clearance_z: 20.0,
        top_z: 0.0,
        bottom_z: -DEEP,
        stepdown: 3.0,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        strategy,
        retract_z: None,
        entry,
        helix_radius: 2.0,
        optimal_load: camcraft_motion::load::DEFAULT_OPTIMAL_LOAD,
        links,
    }
}

/// The steepest straight feed that goes down into stock, degrees.
fn steepest(t: &Toolpath) -> f64 {
    judge(t, &mut HeightMap::block((-HALF, -HALF, HALF, HALF), 0.0), 4.0).straight
}

const RINGS: [PocketStrategy; 2] = [PocketStrategy::Waterline, PocketStrategy::OffsetRings];

/// The job of the review: refused by name, with and without own rest passes.
/// A tool that is not centre-cutting gets no helix onto a shell at all.
#[test]
fn a_ramp_with_no_angle_takes_no_helix_that_ends_over_the_pass_start() {
    let (facets, fp) = plus();
    for strategy in RINGS {
        for (centre, why, place) in [
            (true, NO_RAMP_NO_HELIX, DROP),
            (false, CENTER_CUT_REFUSAL, "; turn Offset shells off"),
        ] {
            let p = job(strategy, Entry3D::Ramp, 0.0, centre);
            for (rest, got) in [(false, pocket3d_offset(&facets, &fp, &p)), (true, pocket3d_offset_with_rest(&facets, &fp, &p).map(|r| r.0))] {
                let what = format!("{strategy:?}, centre-cutting {centre}, rest {rest}");
                match got {
                    Ok(t) => panic!("{what}: posted with a feed of {:.1} deg into stock; {:?}", steepest(&t), t.notes),
                    Err(e) => assert!(format!("{e:?}").contains(why) && format!("{e:?}").contains(place), "{what}: {e:?}"),
                }
            }
        }
    }
}

/// The way out that the refusal names: with the shells off the same Ramp
/// holds its 3 degrees.
#[test]
fn the_same_ramp_without_the_shells_holds_the_default_angle() {
    let (facets, fp) = plus();
    for strategy in RINGS {
        let t = pocket3d(&facets, &fp, &job(strategy, Entry3D::Ramp, 0.0, true)).expect("the ramp fits");
        let deg = steepest(&t);
        assert!(deg > 0.0 && deg <= 3.0 + 1e-3, "{strategy:?}: {deg}");
    }
}

/// A Helix entry, and a helix that stands in for a Ramp with its angle set
/// (a tool that is not centre-cutting), keep the motion that they had: the
/// drop is there, and the path note names it, with its place.
#[test]
fn each_other_entry_names_the_drop_behind_its_helix() {
    let (facets, fp) = plus();
    for strategy in RINGS {
        for (entry, angle, centre) in [(Entry3D::Helix, 0.0, true), (Entry3D::Ramp, 10.0, false)] {
            let t = pocket3d_offset(&facets, &fp, &job(strategy, entry, angle, centre)).expect("posted");
            assert!(steepest(&t) > 45.0, "the fixture has the drop: {strategy:?} {entry:?}");
            let named = t.notes.iter().filter(|n| n.contains(DROP) && n.contains("into stock at")).count();
            assert!(named > 0, "{strategy:?} {entry:?}: {:?}", t.notes);
        }
    }
}
