//! #10184: a tool that is not centre-cutting, Offset shells and a Ramp with
//! no angle. Where the operation was refused before, because the chord of the
//! ramp ended in a plunge or its helix did not fit, a helix let it go: the
//! operation posted, and with it a step between two rings that feeds down
//! into stock at 24 to 49 degrees (#10235). It stays refused, and the text
//! names the way out.
//!
//! The judge is a height map of the stock of its own (`height_judge`).
//!
//! Gate map: covers camcraft_motion::machining3d (descent, descent_ramp,
//! ladder, shell).
//! Provenance: our own regression from the review of #10221 (its tools,
//! strategies and stepdowns, with an island of ours); no vendor material.

use super::height_judge::{HeightMap, judge};

use camcraft_motion::approach::CENTER_CUT_REFUSAL;
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::links::{Link, Links};
use camcraft_motion::machining2d::PocketStrategy::{self, OffsetRings, Waterline};
use camcraft_motion::machining3d::{Pocket3DParams, pocket3d, pocket3d_offset};

struct Job {
    /// Tool, stepdown, stepover, helix radius.
    tool: [f64; 4],
    strategy: PocketStrategy,
    /// Width, length and depth of the pocket.
    size: [f64; 3],
    /// The island, as high as the block: x0, x1, y0, y1.
    isle: [f64; 4],
    links: (Link, Link),
}

const JOBS: [Job; 3] = [
    Job {
        tool: [4.0, 2.44, 1.028, 1.056],
        strategy: Waterline,
        size: [15.786, 32.628, 4.6],
        isle: [-0.639, 0.592, 1.321, 7.129],
        links: (Link::KeepDown, Link::KeepDown),
    },
    Job {
        tool: [8.0, 1.79, 3.328, 1.256],
        strategy: OffsetRings,
        size: [45.784, 31.168, 4.963],
        isle: [0.641, 5.128, -1.948, 4.628],
        links: (Link::Retract, Link::KeepDown),
    },
    Job {
        tool: [8.0, 1.6, 2.16, 1.176],
        strategy: Waterline,
        size: [41.642, 38.308, 9.0],
        isle: [-1.791, 6.059, -0.038, 5.172],
        links: (Link::KeepDown, Link::Retract),
    },
];

/// A closed body on the plane `under`: each cell of the grid as high as
/// `height` says at its middle.
pub fn relief(xs: &[f64], ys: &[f64], under: f64, height: impl Fn(f64, f64) -> f64) -> Vec<Triangle> {
    let mut f = Vec::new();
    let mut quad = |q: [(f64, f64, f64); 4]| {
        let v = q.map(|(x, y, z)| Point3::new(x, y, z));
        f.push(Triangle::new(v[0], v[1], v[2]));
        f.push(Triangle::new(v[0], v[2], v[3]));
    };
    for y in ys.windows(2) {
        for x in xs.windows(2) {
            let ((xa, xb), (ya, yb)) = ((x[0], x[1]), (y[0], y[1]));
            let (cx, cy) = ((xa + xb) * 0.5, (ya + yb) * 0.5);
            let top = height(cx, cy);
            quad([(xa, ya, top), (xb, ya, top), (xb, yb, top), (xa, yb, top)]);
            quad([(xa, ya, under), (xa, yb, under), (xb, yb, under), (xb, ya, under)]);
            for (o, a, b) in [
                (height(xb + 0.1, cy), (xb, ya), (xb, yb)),
                (height(xa - 0.1, cy), (xa, yb), (xa, ya)),
                (height(cx, yb + 0.1), (xb, yb), (xa, yb)),
                (height(cx, ya - 0.1), (xa, ya), (xb, ya)),
            ] {
                if top > o {
                    quad([(a.0, a.1, o), (b.0, b.1, o), (b.0, b.1, top), (a.0, a.1, top)]);
                }
            }
        }
    }
    f
}

/// The block round the pocket, one tool diameter wider on each side.
fn part(j: &Job) -> (Vec<Triangle>, Region, (f64, f64)) {
    let ([w, l, deep], [x0, x1, y0, y1], rim) = (j.size, j.isle, j.tool[0]);
    let (hx, hy, under) = (w * 0.5, l * 0.5, -deep - 4.0);
    let (ox, oy) = (hx + rim, hy + rim);
    let height = |x: f64, y: f64| {
        if x.abs() > ox || y.abs() > oy {
            under
        } else if x.abs() < hx && y.abs() < hy && !(x > x0 && x < x1 && y > y0 && y < y1) {
            -deep
        } else {
            0.0
        }
    };
    let f = relief(&[-ox, -hx, x0, x1, hx, ox], &[-oy, -hy, y0, y1, hy, oy], under, height);
    let ring = [(-ox, -oy), (ox, -oy), (ox, oy), (-ox, oy)].map(|(x, y)| Point2::new(x, y));
    (f, Region::new(vec![Loop::new(ring.to_vec()).expect("loop")]).expect("region"), (ox, oy))
}

fn params(j: &Job) -> Pocket3DParams {
    let [tool_diameter, stepdown, stepover, helix_radius] = j.tool;
    let mut links = Links::ROUGH3D;
    (links.level, links.pass) = j.links;
    links.approach.ramp_angle = 0.0;
    links.approach.center_cutting = false;
    links.approach.plunge_height = 2.0;
    Pocket3DParams {
        pass_start: Default::default(),
        tool_diameter,
        stepover,
        stock_to_leave: 0.0,
        clearance_z: 20.0,
        top_z: 0.0,
        bottom_z: -j.size[2],
        stepdown,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        strategy: j.strategy,
        retract_z: None,
        entry: Entry3D::Ramp,
        helix_radius,
        optimal_load: camcraft_motion::load::DEFAULT_OPTIMAL_LOAD,
        links,
    }
}

/// Each job stays refused by the centre-cutting law, with its way out. The
/// first is held by the place where a keep-down link takes the tool, the
/// other two by the last part of the chord.
#[test]
fn a_shell_that_was_refused_without_centre_cutting_gets_no_helix() {
    let mut bad = Vec::new();
    for (i, j) in JOBS.iter().enumerate() {
        let (facets, fp, (ox, oy)) = part(j);
        match pocket3d_offset(&facets, &fp, &params(j)) {
            Ok(t) => {
                let got = judge(&t, &mut HeightMap::block((-ox, -oy, ox, oy), 0.0), j.tool[0] * 0.5);
                bad.push(format!("job {i}: posted with a feed of {:.1} deg into stock", got.straight));
            }
            Err(e) => {
                let said = format!("{e:?}");
                if !(said.contains(CENTER_CUT_REFUSAL) && said.contains("; turn Offset shells off")) {
                    bad.push(format!("job {i}: {said}"));
                }
            }
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

/// The way out holds: with the shells off the same tool goes down at 3
/// degrees or less, and never straight into stock.
#[test]
fn the_same_tool_without_the_shells_holds_the_default_angle() {
    for (i, j) in JOBS.iter().enumerate() {
        let (facets, fp, (ox, oy)) = part(j);
        let t = pocket3d(&facets, &fp, &params(j)).expect("the ramp fits");
        let got = judge(&t, &mut HeightMap::block((-ox, -oy, ox, oy), 0.0), j.tool[0] * 0.5);
        assert!(got.straight <= 3.0 + 1e-3 && got.dive <= 0.02, "job {i}: {} deg, dive {}", got.straight, got.dive);
    }
}

/// The refusal at the end of the ladder names the way out too. The helix
/// ends over the pass start here.
#[test]
fn no_helix_and_no_ramp_on_a_shell_names_the_way_out() {
    let j = Job {
        tool: [4.0, 2.44, 1.628, 1.188],
        strategy: Waterline,
        size: [15.786, 32.628, 4.6],
        isle: [0.655, 1.807, -2.675, 3.785],
        links: (Link::Retract, Link::Clearance),
    };
    let (facets, fp, _) = part(&j);
    let said = format!("{:?}", pocket3d_offset(&facets, &fp, &params(&j)).expect_err("no way in"));
    assert!(said.contains(CENTER_CUT_REFUSAL), "{said}");
    assert!(said.contains("and no helix or ramp fits onto Z -2.440; turn Offset shells off"), "{said}");
}
