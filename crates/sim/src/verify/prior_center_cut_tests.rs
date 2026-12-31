//! Pins of `acquit_center_cut_by_prior` (#7469): the law (d4) conviction
//! of a tool that does not cut at its centre, re-read against the stock
//! the earlier operations left. Our own fixtures: made-up blocks and
//! pockets on a small lattice.

use super::*;
use crate::cl::Move;
use crate::geo2d::Loop;
use crate::geometry::Point3;
use crate::stock_sim::Dexel;

fn feed_dive(z0: f64, z1: f64) -> Toolpath {
    let mv = |kind, a: f64, b: f64| Move {
        rotary: None,
        kind,
        from: Point3::new(0.0, 0.0, a),
        to: Point3::new(0.0, 0.0, b),
        feed: if kind == MoveKind::Rapid { None } else { Some(80.0) },
        arc: None,
        axis: None,
    };
    Toolpath {
        moves: vec![mv(MoveKind::Rapid, 35.0, z0), mv(MoveKind::Plunge, z0, z1)],
        cycles: Vec::new(),
        notes: Vec::new(),
        comps: Vec::new(),
        threads: Vec::new(),
        probes: Vec::new(),
        breaks: Vec::new(),
        plasma: None,
        skipped: 0, lost: Vec::new(),
    }
}

/// A 40 x 40 block, top Z 25, with a 10 x 10 pocket at the origin
/// cleared to Z 15 by an earlier operation.
fn pocketed() -> Dexel {
    let mut d = match Dexel::block(-20.0, -20.0, 20.0, 20.0, 25.0, 0.25) {
        Ok(d) => d,
        Err(e) => panic!("block: {e:?}"),
    };
    for iy in 0..d.ny {
        for ix in 0..d.nx {
            let c = d.center(ix, iy);
            if c.x.abs() < 5.0
                && c.y.abs() < 5.0
                && let Some(k) = d.col(c)
            {
                d.lower(k, 15.0);
            }
        }
    }
    d
}

#[test]
fn a_center_cut_plunge_down_a_hole_the_prior_cleared_is_acquitted() {
    // #7469: the feed plunge of a tool that is not centre-cutting ends
    // at Z 16 over the pocket floor (Z 15) the earlier op left: the
    // whole disc stands over air, and the conviction falls.
    let mut w = vec![Warning::CenterCutPlunge { at: 1 }];
    acquit_center_cut_by_prior(&feed_dive(35.0, 16.0), &Columns::of_grid(&pocketed()), 2.0, 1e-3, None, &mut w);
    assert!(w.is_empty(), "{w:?}");
}

#[test]
fn a_center_cut_plunge_that_ends_below_the_prior_floor_stands() {
    // The tip at Z 14 is below the floor Z 15 the earlier op left:
    // metal stands for a tool with no edge at its centre to cut.
    let mut w = vec![Warning::CenterCutPlunge { at: 1 }];
    acquit_center_cut_by_prior(&feed_dive(35.0, 14.0), &Columns::of_grid(&pocketed()), 2.0, 1e-3, None, &mut w);
    assert_eq!(w, vec![Warning::CenterCutPlunge { at: 1 }]);
}

#[test]
fn a_center_cut_plunge_whole_disc_must_stand_over_air() {
    // #7469, the rim's word: a 12 mm disc over the 10 mm pocket clears
    // its core but not its rim - the rim meets the raw top Z 25, and the
    // conviction stands.
    let mut w = vec![Warning::CenterCutPlunge { at: 1 }];
    acquit_center_cut_by_prior(&feed_dive(35.0, 16.0), &Columns::of_grid(&pocketed()), 6.0, 1e-3, None, &mut w);
    assert_eq!(w, vec![Warning::CenterCutPlunge { at: 1 }]);
}

#[test]
fn a_lateral_center_cut_conviction_keeps_its_word() {
    // Only the feed descent's verdict is re-read here.
    let mut p = feed_dive(35.0, 16.0);
    if let Some(m) = p.moves.get_mut(1) {
        m.to.x = 3.0;
    }
    let mut w = vec![Warning::CenterCutPlunge { at: 1 }];
    acquit_center_cut_by_prior(&p, &Columns::of_grid(&pocketed()), 2.0, 1e-3, None, &mut w);
    assert_eq!(w, vec![Warning::CenterCutPlunge { at: 1 }]);
}

#[test]
fn a_center_cut_conviction_off_the_grid_or_past_the_end_stands() {
    // An unknown prior is the raw stock: a disc off the block, and an
    // index past the path's end, acquit nothing.
    let mut off = feed_dive(35.0, 16.0);
    if let Some(m) = off.moves.get_mut(1) {
        m.to.x = 100.0;
        m.to.y = 100.0;
    }
    let mut w = vec![Warning::CenterCutPlunge { at: 1 }];
    acquit_center_cut_by_prior(&off, &Columns::of_grid(&pocketed()), 2.0, 1e-3, None, &mut w);
    assert_eq!(w, vec![Warning::CenterCutPlunge { at: 1 }], "off the grid the prior is the raw stock");
    let mut w = vec![Warning::CenterCutPlunge { at: 99 }];
    acquit_center_cut_by_prior(&feed_dive(35.0, 16.0), &Columns::of_grid(&pocketed()), 2.0, 1e-3, None, &mut w);
    assert_eq!(w, vec![Warning::CenterCutPlunge { at: 99 }], "a move no path holds acquits nothing");
}

#[test]
fn a_full_turn_arc_keeps_its_conviction() {
    // #7469 review: a full-turn helix ends at the XY it started from,
    // so its endpoints read as an axial descent. The plunge law convicts
    // straight descents only; an arc move is not that shape, and the
    // acquittal does not re-read it.
    let mut p = feed_dive(35.0, 16.0);
    if let Some(m) = p.moves.get_mut(1) {
        *m = Move::new(
            MoveKind::Plunge,
            Point3::new(2.0, 0.0, 35.0),
            Point3::new(2.0, 0.0, 16.0),
            Some(80.0),
        )
        .with_arc(Point2::new(0.0, 0.0), true);
    }
    let mut w = vec![Warning::CenterCutPlunge { at: 1 }];
    acquit_center_cut_by_prior(&p, &Columns::of_grid(&pocketed()), 2.0, 1e-3, None, &mut w);
    assert_eq!(w, vec![Warning::CenterCutPlunge { at: 1 }], "an arc move is not the plunge law's shape");
}

#[test]
fn a_dive_standing_on_the_missed_zone_keeps_its_conviction() {
    // #7469 review: the acquittals are the prism footprint's alone - a
    // dive whose disc stands on the missed zone is never acquitted, even
    // where the earlier op cleared everything under it. The block reads
    // the zone's touch alone, not metal above the tip, so the refusal is
    // stricter than main (a low flange below the tip is refused although
    // main posts it); the strict answer stays. The same dive the
    // `None`-zone call above acquits stands here, because the zone
    // covers its centre.
    let region = match Loop::new(vec![
        Point2::new(-5.0, -5.0),
        Point2::new(5.0, -5.0),
        Point2::new(5.0, 5.0),
        Point2::new(-5.0, 5.0),
    ])
    .and_then(|l| Region::new(vec![l]))
    {
        Ok(r) => r,
        Err(e) => panic!("region: {e:?}"),
    };
    let zone = MissedZone { region: &region, disc: 2.0 };
    let mut w = vec![Warning::CenterCutPlunge { at: 1 }];
    acquit_center_cut_by_prior(&feed_dive(35.0, 16.0), &Columns::of_grid(&pocketed()), 2.0, 1e-3, Some(zone), &mut w);
    assert_eq!(w, vec![Warning::CenterCutPlunge { at: 1 }], "the missed zone keeps main's verdict");
}
