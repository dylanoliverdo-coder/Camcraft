//! #9414: the stock is five blocks, and the one in the middle has no top but
//! two sides. The closed blocks beside it hid the gap from the edge count, so a
//! Drill went at rapid into the block there and the job posted.
//!
//! Provenance: the job of the issue, our own synthetic meshes; no vendor
//! material.
//!
//! Gate map (#9414, #9477): covers app::setup_stock_open, app::pick (winding),
//! app::posting.

use super::*;

fn block(x: f64, y: f64) -> Vec<Triangle> {
    cube(Point3::new(x, y, 0.0), Point3::new(x + 20.0, y + 20.0, 12.0)).facets.to_vec()
}

fn other_side(facets: &[Triangle]) -> Vec<Triangle> {
    facets.iter().map(|f| Triangle::new(f.a, f.c, f.b)).collect()
}

/// `middle` at X10..30 Y-10..10, with a closed block against each side.
fn five(middle: &[Vec<Triangle>]) -> Vec<Triangle> {
    let around = [(-10.0, -10.0), (30.0, -10.0), (10.0, -30.0), (10.0, 10.0)];
    around.iter().flat_map(|(x, y)| block(*x, *y)).chain(middle.concat()).collect()
}

/// The rows of the issue, and a closed block that also has two sides.
fn rows() -> [(&'static str, Vec<Triangle>, bool); 4] {
    let whole = block(10.0, -10.0);
    let no_top: Vec<Triangle> = whole.iter().filter(|f| [f.a, f.b, f.c].iter().any(|p| p.z < 12.0)).copied().collect();
    [
        ("closed", five(std::slice::from_ref(&whole)), false),
        ("closed, two sides", five(&[whole.clone(), other_side(&whole)]), false),
        ("no top, one side", five(std::slice::from_ref(&no_top)), true),
        ("no top, two sides", five(&[no_top.clone(), other_side(&no_top)]), true),
    ]
}

#[test]
fn a_drill_into_a_sheet_between_closed_blocks_does_not_post() {
    for (what, facets, is_open) in rows() {
        let mut j = Job::new(facets, 1);
        j.drill("First", 13.0, &[(20.0, 20.0)]);
        j.drill("Last", 9.0, &[(20.0, 0.0)]);
        j.h.execute(&j.world, RegenerateProgram::new(&j.world));
        let (posted, lines) = (j.post(), named(&j.world));
        assert!(posted.is_err(), "{what}");
        assert_eq!(lines.len(), usize::from(is_open), "{what}: {lines:?}");
        assert!(lines.iter().all(|l| l.contains("setup 'Setup1'") && l.contains("'blank'")), "{what}: {lines:?}");
    }
}

/// #9433, #9477: more closed bodies below the sheet, or over a part of its gap. The
/// last Drill is in the open part. From Z9 it goes at rapid into the block; from
/// over all bodies it is right, and only the mesh can hold it.
#[test]
fn a_drill_into_a_sheet_at_one_more_body_does_not_post() {
    let body = |lo: [f64; 3], hi: [f64; 3]| cube(Point3::new(lo[0], lo[1], lo[2]), Point3::new(hi[0], hi[1], hi[2])).facets.to_vec();
    let more = [
        ("plate directly below", body([-10.0, -30.0, -10.0], [50.0, 30.0, 0.0]), -7.0),
        ("plate 0.002 mm below", body([-10.0, -30.0, -10.0], [50.0, 30.0, -0.002]), -7.0),
        ("plate 1 mm below", body([-10.0, -30.0, -10.0], [50.0, 30.0, -1.0]), -7.0),
        ("pad", body([14.0, -6.0, -10.0], [26.0, 6.0, 0.0]), -7.0),
        ("lid to Y3.6", body([10.0, -10.0, 12.0], [30.0, 3.6, 16.0]), 6.9),
        ("plate of two layers", [body([-10.0, -30.0, -5.0], [50.0, 30.0, 0.0]), body([-10.0, -30.0, -10.0], [50.0, 30.0, -5.0])].concat(), -7.0),
        ("plate and table", [body([-10.0, -30.0, -10.0], [50.0, 30.0, 0.0]), body([-10.0, -30.0, -40.0], [50.0, 30.0, -20.0])].concat(), -7.0),
    ];
    let whole = block(10.0, -10.0);
    let no_top: Vec<Triangle> = whole.iter().filter(|f| [f.a, f.b, f.c].iter().any(|p| p.z < 12.0)).copied().collect();
    for (what, one, y) in more {
        for (middle, is_open) in [(vec![whole.clone()], false), (vec![no_top.clone(), other_side(&no_top)], true)] {
            for (top, held) in [(9.0, true), (17.0, is_open)] {
                let mut j = Job::new([five(&middle), one.clone()].concat(), 1);
                j.drill("First", 17.0, &[(20.0, 20.0)]);
                j.drill("Last", top, &[(20.0, y)]);
                j.h.execute(&j.world, RegenerateProgram::new(&j.world));
                let (posted, lines) = (j.post(), named(&j.world));
                let row = format!("{what}, open {is_open}, from Z{top}");
                assert_eq!(posted.is_err(), held, "{row}: {posted:?}");
                assert_eq!(lines.len(), usize::from(is_open), "{row}: {lines:?}");
                assert!(lines.iter().all(|l| l.contains("setup 'Setup1'") && l.contains("'blank'")), "{row}: {lines:?}");
            }
        }
    }
}

/// The two holes start over the stock, so only the mesh can hold the job.
#[test]
fn a_right_job_on_closed_blocks_still_posts() {
    for (what, facets, is_open) in rows() {
        let mut j = Job::new(facets, 1);
        j.drill("First", 13.0, &[(20.0, 20.0)]);
        j.drill("Last", 13.0, &[(20.0, 0.0)]);
        j.h.execute(&j.world, RegenerateProgram::new(&j.world));
        let posted = j.post();
        assert_eq!(posted.is_err(), is_open, "{what}: {posted:?}");
    }
}
