//! #7191: the NC simulation re-reads a fixture's box hits against its closed
//! mesh, by the law of the post gate (`fixture_struck`). The mesh only
//! acquits: steel that no mesh can judge keeps the box verdict.
//! Provenance: SYNTHETIC rails, no vendor material consulted.
//!
//! Fixture: the suite's 60x60x20 block between two tall rails at
//! |Y| 35..45, one model, so that its one box spans the whole block.

use super::*;
use camcraft_app::commands::TagFixture;
use camcraft_app::geometry::Triangle;
use camcraft_app::{fixture, model};

/// The lines of [`struck`]'s program that move.
const ALL: [usize; 4] = [3, 4, 5, 6];
const NONE: [usize; 0] = [];

/// Both rails, closed, Z -10..400.
fn rails() -> Vec<Triangle> {
    let rail = |y0: f64, y1: f64| cube(Point3::new(-50.0, y0, -10.0), Point3::new(50.0, y1, 400.0)).facets.to_vec();
    [rail(-45.0, -35.0), rail(35.0, 45.0)].concat()
}

fn world_between(rails: Vec<Triangle>) -> World {
    let world = world();
    let e = model::spawn(&world, "rails");
    model::set_facets(&world, &e, rails.into());
    model::set_rev(&world, &e, 1);
    History::default().execute(&world, TagFixture::new(&world, "rails", None).expect("tagged"));
    assert_eq!(fixture::boxes_for(&world, None).len(), 1, "one model, one box");
    world
}

/// The lines with a fixture finding: rapids on lines 3, 4 and 6 and a feed
/// on line 5, straight down and up at X0 and the given Y.
fn struck(world: &World, y: f64, opts: &NcSimOptions) -> Vec<usize> {
    let text = format!("G21 G90 G54\nT1 M6\nG0 X0 Y{y} Z40\nG0 Z25\nG1 Z10 F300\nG0 Z40\nM30");
    let mut parse = ParseOptions::default();
    parse.dialect.initial_position = Point3::new(0.0, y, 500.0);
    let opts = NcSimOptions { initial_position_known: true, ..opts.clone() };
    let r = simulate_nc_text(world, &text, &parse, &opts).expect("simulates");
    let mut lines: Vec<usize> = r.findings.iter().filter(|f| f.kind == NcFindingKind::Fixture).map(|f| f.line).collect();
    lines.dedup();
    lines
}

#[test]
fn nc_path_between_closed_rails_is_clear_and_in_a_rail_strikes() {
    let world = world_between(rails());
    assert_eq!(struck(&world, 0.0, &NcSimOptions::default()), NONE, "the gap is open");
    assert_eq!(struck(&world, 40.0, &NcSimOptions::default()), ALL, "inside the steel");
}

#[test]
fn nc_open_fixture_mesh_keeps_the_box_verdict() {
    let mut open = rails();
    open.truncate(open.len() - 1);
    let world = world_between(open);
    assert_eq!(struck(&world, 0.0, &NcSimOptions::default()), ALL, "an open mesh acquits nothing");
}

#[test]
fn nc_stated_fixture_boxes_are_judged_as_boxes() {
    // The caller's own boxes are the steel: no document mesh acquits them.
    let world = world_between(rails());
    let opts = NcSimOptions { fixtures: Some(fixture::boxes_for(&world, None)), ..Default::default() };
    assert_eq!(struck(&world, 0.0, &opts), ALL);
}

#[test]
fn nc_spindle_housing_is_judged_against_the_mesh() {
    let world = world_between(rails());
    let with = |d: f64| NcSimOptions {
        machine: Some(Machine { model: "rail mill".into(), spindle_d: Some(d), spindle_len: Some(100.0), ..Default::default() }),
        ..Default::default()
    };
    // The rails stand 35 mm off the axis.
    assert_eq!(struck(&world, 0.0, &with(80.0)), ALL, "an 80 mm housing does not fit");
    assert_eq!(struck(&world, 0.0, &with(60.0)), NONE, "a 60 mm housing fits");
}
