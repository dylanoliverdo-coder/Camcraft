//! Tests of the wide bands in `prior_traverse` (#8959): the shank and the holder over a cutter that travels in air; our own fixtures.

use super::*;
use crate::cl::Move;
use crate::geometry::{Point3, cube};
use crate::stock_sim::Dexel;

const HOP: f64 = 12.0;

/// One lateral rapid along y = 0 at Z 12, from x = -30 to x = 30.
fn hop() -> Toolpath {
    Toolpath::new(vec![Move {
        rotary: None,
        kind: MoveKind::Rapid,
        from: Point3::new(-30.0, 0.0, HOP),
        to: Point3::new(30.0, 0.0, HOP),
        feed: None,
        arc: None,
        axis: None,
    }])
}

/// A 100 x 40 block, top Z 30, with a trench of half width `half` along
/// y = 0, cut down to Z 10 over its whole length.
fn trench(half: f64) -> Dexel {
    let mut d = match Dexel::block(-50.0, -20.0, 50.0, 20.0, 30.0, 0.25) {
        Ok(d) => d,
        Err(e) => panic!("block: {e:?}"),
    };
    for iy in 0..d.ny {
        for ix in 0..d.nx {
            let c = d.center(ix, iy);
            if c.y.abs() < half
                && let Some(k) = d.col(c)
            {
                d.lower(k, 10.0);
            }
        }
    }
    d
}

/// The hop of a 6 mm cutter with `bands` over it, re-read over `dex`.
fn judged(dex: &Dexel, part: &[Triangle], bands: &[WideBand]) -> Vec<Warning> {
    let cx = Traverse { part, tool_r: 3.0, clearance_z: 50.0, z_tol: 1e-3, excess: 0.0, under_plane: true, bands };
    let mut w = vec![Warning::RapidInStock { at: 0 }];
    acquit_traverses_by_prior(&hop(), Mode::Boundary, &Columns::of_grid(dex), &cx, &mut w);
    w
}

fn hit(part: bool) -> Vec<Warning> {
    vec![Warning::ShankHit { at: 0, part, point: None, short_mm: 0.0 }]
}

#[test]
fn a_band_that_meets_the_trench_walls_is_a_shank_hit() {
    let dex = trench(4.0);
    assert!(judged(&dex, &[], &[]).is_empty(), "the cutter alone is in air");
    assert_eq!(judged(&dex, &[], &[(12.0, 10.0)]), hit(false), "a 20 mm holder at Z 24");
    assert_eq!(judged(&dex, &[], &[(8.0, 6.0)]), hit(false), "a 12 mm shank at Z 20");
    assert_eq!(judged(&dex, &[], &[(40.0, 6.0), (8.0, 6.0)]), hit(false), "each band answers for itself");
}

#[test]
fn a_band_over_the_walls_or_between_them_is_air() {
    // The holder's bottom at the walls' top, and 0.01 mm under it.
    assert!(judged(&trench(4.0), &[], &[(18.0, 10.0)]).is_empty());
    assert_eq!(judged(&trench(4.0), &[], &[(17.99, 10.0)]), hit(false));
    // A trench that is wide enough for the holder and the grid's pad.
    assert!(judged(&trench(10.75), &[], &[(12.0, 10.0)]).is_empty());
    assert_eq!(judged(&trench(9.75), &[], &[(12.0, 10.0)]), hit(false));
}

/// The cutter's own conviction keeps its word: it is a rapid in stock.
#[test]
fn a_cutter_in_the_wall_stays_a_rapid_in_stock() {
    assert_eq!(judged(&trench(2.5), &[], &[(12.0, 10.0)]), vec![Warning::RapidInStock { at: 0 }]);
}

/// The part is read apart from the grid, as it is for the cutter: here a
/// post stands beside the trace, and the grid says Z 10 everywhere.
#[test]
fn a_part_under_a_band_is_a_shank_hit_on_the_part() {
    let post = |top: f64| cube(Point3::new(-2.0, 6.0, 0.0), Point3::new(2.0, 8.0, top)).facets;
    let dex = trench(30.0);
    assert_eq!(judged(&dex, &post(25.0), &[(12.0, 10.0)]), hit(true));
    assert!(judged(&dex, &post(24.0), &[(12.0, 10.0)]).is_empty(), "the holder rides over the post");
    assert!(judged(&dex, &post(25.0), &[(12.0, 5.0)]).is_empty(), "a narrow holder passes beside it");
}

/// A long slope that only starts under the holder is read where the holder
/// is, not at its far top.
#[test]
fn a_slope_is_read_under_the_band_only() {
    let slope = [Triangle::new(Point3::new(-40.0, 5.0, 10.0), Point3::new(40.0, 5.0, 10.0), Point3::new(0.0, 105.0, 110.0))];
    assert!(judged(&trench(30.0), &slope, &[(12.0, 10.0)]).is_empty(), "Z 15 under a holder at Z 24");
    assert_eq!(judged(&trench(30.0), &slope, &[(2.0, 10.0)]), hit(true), "Z 15 over a holder at Z 14");
}

#[test]
fn a_band_that_is_no_number_is_never_air() {
    for band in [(f64::NAN, 10.0), (12.0, f64::NAN), (f64::INFINITY, 10.0), (12.0, f64::INFINITY)] {
        assert_eq!(judged(&trench(30.0), &[], &[band]).len(), 1, "{band:?}");
    }
}

/// One word per move: another law's shank hit is not said again.
#[test]
fn a_move_that_has_a_shank_hit_gets_no_second_one() {
    let bands = [(12.0, 10.0)];
    let cx = Traverse { part: &[], tool_r: 3.0, clearance_z: 50.0, z_tol: 1e-3, excess: 0.0, under_plane: true, bands: &bands };
    let mut w = hit(true);
    w.push(Warning::RapidInStock { at: 0 });
    acquit_traverses_by_prior(&hop(), Mode::Boundary, &Columns::of_grid(&trench(4.0)), &cx, &mut w);
    assert_eq!(w, hit(true));
}

#[test]
fn the_wide_bands_are_those_past_the_cutter() {
    let tool = |shank_d: f64, holder_d: f64, holder_len: f64| ToolGeom {
        radius: 3.0,
        nose_radius: 0.0,
        flute_len: 8.0,
        shank_radius: shank_d / 2.0,
        shank_len: 4.0,
        holder_radius: holder_d / 2.0,
        holder_len,
    };
    assert_eq!(wide_bands(&tool(6.0, 20.0, 25.0), None, 0.0), vec![(12.0, 10.0)]);
    assert_eq!(wide_bands(&tool(12.0, 20.0, 25.0), None, 0.5), vec![(8.0, 6.5), (12.0, 10.5)]);
    assert!(wide_bands(&tool(6.0, 6.0, 25.0), None, 0.0).is_empty(), "no wider than the cutter");
    assert!(wide_bands(&tool(6.0, 20.0, 0.0), None, 0.0).is_empty(), "a band with no length");
    assert_eq!(wide_bands(&tool(6.0, f64::NAN, 25.0), None, 0.0).len(), 1, "an unreadable radius stays");
}

/// A drawn holder is read at its own flange, not as the cylinder around it:
/// a foot as wide as the cutter from 12 over the tip, and a 20 mm flange.
#[test]
fn a_drawn_holder_is_read_at_its_own_flange() {
    use camcraft_tools::holder_profile::{HolderBand, HolderStack};
    let g = ToolGeom { radius: 3.0, nose_radius: 0.0, flute_len: 8.0, shank_radius: 3.0, shank_len: 4.0, holder_radius: 10.0, holder_len: 25.0 };
    let drawn = |flange: f64| {
        let foot = HolderBand { above: 12.0, len: flange - 12.0, r: 3.0 };
        let rim = HolderBand { above: flange, len: 37.0 - flange, r: 10.0 };
        let stack = HolderStack { bands: vec![foot, rim], top: 37.0, neck: Vec::new() };
        wide_bands(&g, Some(Cutter::flat(&g).with_body(&g, &stack)), 0.0)
    };
    assert_eq!((drawn(15.0), drawn(19.0)), (vec![(15.0, 10.0)], vec![(19.0, 10.0)]));
    let dex = trench(4.0);
    assert_eq!(judged(&dex, &[], &drawn(15.0)), hit(false), "the flange at Z 27 is under the walls' top");
    assert!(judged(&dex, &[], &drawn(19.0)).is_empty(), "the flange at Z 31 is over it");
    assert_eq!(judged(&dex, &[], &wide_bands(&g, None, 0.0)), hit(false), "the cylinder around it is not");
}
