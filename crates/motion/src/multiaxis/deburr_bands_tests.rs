//! Pins of #5637: a holder with an outline is swept band by band, each
//! band at its own height, and a refusal that the shank or holder causes
//! names the shank or holder, not the edge pick.

use super::{params, run};
use crate::finishing3d::{DeburrEdges, UnreachableEdges};
use crate::geometry::{cube, Point3, Triangle};
use crate::machining2d::GenError;
use crate::multiaxis::avoid::Shank;
use crate::multiaxis::deburr_axis::AxisDeburrParams;
use crate::multiaxis::deburr_params::SteelBands;
use crate::multiaxis::{multiaxis_deburr, multiaxis_deburr_with_obstacles, DeburrAxisMode, DeburrObstacle};

fn block() -> Vec<Triangle> {
    cube(Point3::ZERO, Point3::new(40.0, 40.0, 15.0)).facets.to_vec()
}

/// A 6 mm chamfer mill, flutes 10 and shank 40 long, in a holder whose
/// foot is 25 above the tip (the shank goes 25 mm into the holder): a
/// D25 nose that grows to D31, then a D63.5 flange from 70. `shank` is
/// the two cylinders that enclose this outline: the shank widened to D31
/// over the whole 10..50, the D63.5 holder on it from 50.
fn held(foot: f64) -> AxisDeburrParams {
    let mut p = params(DeburrAxisMode::Axis5, 60.0);
    p.base.clearance_z = 200.0;
    p.shank = Some(Shank { flute_len: 10.0, shank_r: 15.5, shank_len: 40.0, holder_r: 31.75, holder_len: 52.0 });
    let bands = [
        (10.0, 3.0, foot - 10.0),
        (foot, 12.5, 13.0),
        (foot + 13.0, 14.0, 13.0),
        (foot + 26.0, 15.5, 44.0 - foot),
        (70.0, 31.75, 32.0),
    ];
    p.bands = SteelBands::new(&bands);
    assert!(p.bands.is_some(), "five bands fit");
    p
}

fn vertical_breaks(facets: &[Triangle], p: &AxisDeburrParams) -> usize {
    let path = run(facets, p).expect("the ride runs");
    path.breaks.iter().filter(|b| b.edge.windows(2).all(|w| (w[1].z - w[0].z).abs() > 1e-6)).count()
}

#[test]
fn a_holder_outline_is_swept_at_its_own_heights_not_as_its_enclosing_cylinders() {
    // The before reading of #5637: the enclosing cylinders stand a D31
    // shank on the flutes, and each tilted pose on a vertical corner
    // puts that shank into the block.
    let mut enclosed = held(25.0);
    enclosed.bands = None;
    assert_eq!(vertical_breaks(&block(), &enclosed), 0, "the enclosing cylinders block each vertical corner");
    // The outline itself is clear: the D6 shank stands below the foot.
    let own = held(25.0);
    assert_eq!(vertical_breaks(&block(), &own), 4, "the holder's own outline clears each vertical corner");
    // The same four corners as with no holder at all.
    let mut bare = held(25.0);
    (bare.shank, bare.bands) = (None, None);
    assert_eq!(vertical_breaks(&block(), &bare), 4);
}

#[test]
fn a_band_that_reaches_the_part_blocks_the_pose_and_the_note_names_the_holder() {
    // The same outline with its foot 11 above the tip: the D25 nose is
    // where the enclosing shank stood, and it is in the block.
    let low = held(11.0);
    let path = run(&block(), &low).expect("the level edges still break");
    let vertical = path.breaks.iter().filter(|b| b.edge.windows(2).all(|w| (w[1].z - w[0].z).abs() > 1e-6)).count();
    assert_eq!(vertical, 0, "a band in the part is never passed");
    assert!(
        path.notes.iter().any(|n| n.contains("blocked by the shank or holder alone") && n.contains("check the holder and its projection")),
        "{:?}",
        path.notes
    );
}

#[test]
fn bands_equal_to_the_two_cylinders_give_the_same_ride() {
    let mut p = params(DeburrAxisMode::Axis5, 60.0);
    p.base.clearance_z = 200.0;
    let sh = Shank { flute_len: 8.0, shank_r: 4.0, shank_len: 12.0, holder_r: 8.0, holder_len: 40.0 };
    p.shank = Some(sh);
    let cylinders = run(&block(), &p).expect("the two cylinders ride");
    p.bands = SteelBands::new(&[(8.0, 4.0, 12.0), (20.0, 8.0, 40.0)]);
    let banded = run(&block(), &p).expect("the same bands ride");
    assert_eq!(format!("{:?}", cylinders.moves), format!("{:?}", banded.moves));
    assert_eq!(cylinders.notes, banded.notes);
}

#[test]
fn a_picked_edge_that_only_the_holder_blocks_is_refused_by_the_holder_not_by_the_pick() {
    // One vertical corner is picked. The edge is exposed and kept; the
    // low holder blocks each pose. Before #5637 the refusal said that
    // the picked edges hold no exposed edge.
    let corner = vec![Point3::new(40.0, 0.0, 0.0), Point3::new(40.0, 0.0, 15.0)];
    let include = [corner];
    let edges = DeburrEdges { include: &include, exclude: &[] };
    let err = multiaxis_deburr(&block(), &held(11.0), &edges).expect_err("no pose clears the holder");
    let GenError::Empty(msg) = &err else { panic!("an empty ride, by name: {err:?}") };
    assert!(msg.contains("no pose reaches the picked edges"), "{msg}");
    assert!(msg.contains("of them by the shank or holder alone"), "{msg}");
    assert!(msg.contains("check the holder and its projection"), "{msg}");
    assert!(!msg.contains("no exposed edge"), "{msg}");
    // The holder's own outline at its true foot cuts the same pick.
    let path = multiaxis_deburr(&block(), &held(25.0), &edges).expect("the picked corner breaks");
    assert_eq!(path.breaks.len(), 1);

    // Refuse names the same cause.
    let mut refuse = held(11.0);
    refuse.base.unreachable = UnreachableEdges::Refuse;
    let msg = format!("{:?}", multiaxis_deburr(&block(), &refuse, &edges).expect_err("refused"));
    assert!(msg.contains("blocked by the shank or holder") && msg.contains("of them by the shank or holder alone"), "{msg}");
}

#[test]
fn a_pick_on_no_exposed_edge_keeps_the_pick_refusal() {
    // A chain that lies on no edge of the block: the pick is the cause.
    let off = vec![Point3::new(10.0, 10.0, 5.0), Point3::new(20.0, 10.0, 5.0)];
    let include = [off];
    let err = multiaxis_deburr(&block(), &held(25.0), &DeburrEdges { include: &include, exclude: &[] }).expect_err("nothing picked");
    assert!(format!("{err:?}").contains("the picked edges hold no exposed edge"), "{err:?}");
}

#[test]
fn a_slim_outline_keeps_the_obstacle_check_and_a_fixture_is_not_blamed_on_the_holder() {
    // #5810 re-port: the outline bands judge the part only. The obstacle
    // check still sweeps the stated shank and holder (D16 here), so a
    // clamp 5 mm off the edge stays struck although the outline is D6.
    // A stretch that the clamp blocks is not counted as blocked "by the
    // shank or holder alone".
    let clamp = cube(Point3::new(18.0, -9.0, 0.0), Point3::new(22.0, -5.0, 60.0)).facets.to_vec();
    let obstacles = [DeburrObstacle { name: "front_clamp", facets: &clamp }];
    let mut p = params(DeburrAxisMode::Axis5, 0.0);
    p.base.clearance_z = 70.0;
    p.shank = Some(Shank { flute_len: 8.0, shank_r: 4.0, shank_len: 12.0, holder_r: 8.0, holder_len: 40.0 });
    p.bands = SteelBands::new(&[(8.0, 3.0, 52.0)]);
    let path = multiaxis_deburr_with_obstacles(&block(), &p, &DeburrEdges::default(), &obstacles, &[]).expect("the free edges break");
    assert!(path.notes.iter().any(|n| n.contains("strikes front_clamp")), "{:?}", path.notes);
    assert!(!path.notes.iter().any(|n| n.contains("by the shank or holder alone")), "{:?}", path.notes);
    p.base.unreachable = UnreachableEdges::Refuse;
    let msg = format!("{:?}", multiaxis_deburr_with_obstacles(&block(), &p, &DeburrEdges::default(), &obstacles, &[]).expect_err("refused"));
    assert!(msg.contains("front_clamp") && !msg.contains("alone"), "{msg}");
}

#[test]
fn bands_with_no_shank_and_too_many_bands_are_refused() {
    let mut p = held(25.0);
    p.shank = None;
    let err = run(&block(), &p).expect_err("no flute length for the bands");
    assert!(format!("{err:?}").contains("holder bands need the shank"), "{err:?}");
    assert!(SteelBands::new(&[(10.0, 3.0, 1.0); crate::multiaxis::STEEL_BANDS_CAP + 1]).is_none());
    // A band with a number that is not finite fails closed: no vertical
    // corner is cut on its word.
    let mut bad = held(25.0);
    bad.bands = SteelBands::new(&[(10.0, f64::NAN, 15.0)]);
    assert!(run(&block(), &bad).is_err() || vertical_breaks(&block(), &bad) == 0);
}
