//! #1749: the footprint a whole-model 3D Pocket (and its stamped twin,
//! Multi-Axis Rough) clears - the silhouette grown past its open edges
//! (`machining3d::open_sides`), out to the stock's outline (#1774), the
//! setup's other parts kept out.
//!
//! Provenance: the "tool centre on boundary" containment public CAM
//! documentation describes, and the 2D pocket's stock-outline reading
//! (#12); our own design, no vendor material consulted.

use super::*;

/// #1774: neither kind carries a 3+2 index today (`OpParams::tilt` reads
/// `None` for both), so a frame never reaches these arms. Should one
/// ever arrive, the open-side law has not been read in that frame: the
/// op refuses by name rather than keep the footprint that leaves a ridge
/// along every open edge while reading ok.
pub(super) const TILTED_OPEN_SIDE: &str = "a whole-model 3D Pocket on a tilted (3+2) plane cannot yet clear past the model's open edges, \
     and would leave the stock standing along them - pick the area to clear, or cut it untilted";

/// `region` as the ladder reads it: grown past the silhouette, out to
/// `stock` (the setup's stock outline), when it is the model's own
/// source-built silhouette (`source_built`, a whole-model source);
/// otherwise the picked or controlled boundary, exactly as given.
/// `neighbours` are the setup's other parts (`keep_law::neighbour_parts`):
/// the growth never reaches into them. A tilted whole model refuses.
/// Issue #1950: `air` (the Adaptive plain ladder) reaches `stock_band(r,
/// true)` past the stock, so the stock ring is entered from the air.
/// `leave` (the op's stock to leave) widens that band by itself: every
/// level's centre area is the footprint shrunk by `r + leave`, so without
/// it the start ring's disc overlaps the stock by the leave and no level
/// is ever entered from the air. #6124: with the footprint, whether stock
/// stands beside the model ([`stock_beside`]), for [`uncut_beside`].
#[allow(clippy::too_many_arguments)]
pub(super) fn open_footprint(
    region: Region,
    source_built: bool,
    tilted: bool,
    src: &SrcRef,
    neighbours: &[Triangle],
    stock: Option<&Region>,
    r: f64,
    air: bool,
    leave: f64,
) -> Result<(Region, bool), GenError> {
    if !source_built || !matches!(src, SrcRef::Entity(_)) {
        return Ok((region, false));
    }
    if tilted {
        return Err(GenError::Invalid(TILTED_OPEN_SIDE.into()));
    }
    let keep_out = if neighbours.is_empty() {
        Region::empty()
    } else {
        slice::project(neighbours, FOOTPRINT_SAMPLES).map_err(from_slice)?
    };
    let band = machining3d::stock_band(r, air) + if air && leave.is_finite() { leave.max(0.0) } else { 0.0 };
    let footprint = machining3d::open_sides(&region, r, &keep_out, stock, band)?;
    let beside = stock_beside(&region, source_built, src, stock)?;
    Ok((wall_reach(footprint, &region, &keep_out, stock, r, leave)?, beside))
}

/// #6124: a level's cutter centre stands `r + leave` inside the footprint
/// and `r + leave` off the part, so the footprint must reach
/// `2 (r + leave)` (plus [`WALL_REACH_PAD`]) past the silhouette for a
/// centre to fit beside the wall. Where the stock's margin is narrower
/// than that, the band above stops short and every level beside the
/// model is skipped. The footprint is then grown to that reach, only
/// within the same reach of the stock that stands outside the silhouette
/// (in the air past the stock; the setup's other parts kept out). A
/// footprint that already reaches it, or a stock with nothing outside the
/// silhouette, is returned unchanged: a wide margin plans as before.
fn wall_reach(footprint: Region, silhouette: &Region, keep_out: &Region, stock: Option<&Region>, r: f64, leave: f64) -> Result<Region, GenError> {
    let leave = if leave.is_finite() { leave.max(0.0) } else { 0.0 };
    let reach = 2.0 * (r + leave) + WALL_REACH_PAD;
    let Some(stock) = stock.filter(|s| !s.is_empty()) else {
        return Ok(footprint);
    };
    if silhouette.is_empty() || !reach.is_finite() || reach <= 0.0 {
        return Ok(footprint);
    }
    let ring = silhouette.offset(reach)?;
    if ring.difference(&footprint)?.area().abs() <= WALL_REACH_EPS {
        return Ok(footprint);
    }
    // The stock beside the walls; a sliver under the chord sag is none.
    let beside = stock.difference(&silhouette.offset(WALL_STOCK_MIN)?)?;
    if beside.area().abs() <= WALL_REACH_EPS {
        return Ok(footprint);
    }
    let grow = ring.intersect(&beside.offset(reach)?)?.difference(keep_out)?;
    Ok(footprint.union(&grow)?)
}

/// The stock (mm) beside a wall that the wall reach reads as stock: a
/// thinner sliver is the offsets' chord sag, not material.
const WALL_STOCK_MIN: f64 = 0.05;

/// #6124: on a whole model, whether the stock stands beside the model's
/// silhouette (`region`, before [`open_footprint`] grows it), so that a
/// level beside the model the ladder skipped leaves that stock standing.
pub(super) fn stock_beside(region: &Region, source_built: bool, src: &SrcRef, stock: Option<&Region>) -> Result<bool, GenError> {
    let Some(stock) = stock.filter(|s| !s.is_empty()) else {
        return Ok(false);
    };
    if !source_built || !matches!(src, SrcRef::Entity(_)) || region.is_empty() {
        return Ok(false);
    }
    Ok(stock.difference(&region.offset(WALL_STOCK_MIN)?)?.area().abs() > WALL_REACH_EPS)
}

/// #6124: a whole-model run that cut only above the model (the ladder's
/// [`machining3d::NO_LEVEL_ON_MODEL`] note) while stock stands beside it
/// refuses by name: the stock there stays standing, and the op must
/// never read ok. The moves built so far ride the refusal, display-only.
/// Otherwise the path passes through unchanged.
pub(super) fn uncut_beside(path: Toolpath, beside: bool) -> Result<Toolpath, GenError> {
    let Some(note) = path.notes.iter().find(|n| n.starts_with(machining3d::NO_LEVEL_ON_MODEL)).filter(|_| beside) else {
        return Ok(path);
    };
    Err(GenError::Invalid(format!("{note}, so the stock beside the model stays standing - use a smaller tool, or pick the area to clear")).with_ghost(&path))
}

/// The width (mm) of the centre band the wall reach leaves beside the
/// wall: room for one ring at `r + leave` off it, past the offsets' chords.
const WALL_REACH_PAD: f64 = 0.1;

/// The area (mm²) the wall reach must add before the footprint grows:
/// below it the footprint already reaches, up to the offsets' arc chords.
const WALL_REACH_EPS: f64 = 1e-3;

/// Issue #1950: the air band (the footprint outside the stock outline, up
/// to `stock_band(r, true)` past it) is cut, so steel that stands in it is
/// struck. The footprint is widened by the stock to leave for the plan
/// (`open_footprint`); the cutter reaches that less the leave, and that
/// is what is judged. `rings`: the band is the one of a tool that is not
/// centre-cutting on rings started Outside, not the Adaptive's. The generator does not route round it: a
/// fixture box that meets the band in XY and stands above the op's
/// bottom refuses the op by name, before the post. The machine table is
/// not judged here (it stands under the whole stock; the post gate's
/// fixture law judges it on every move). The post gate stays the second
/// line for steel moved after generation.
pub(super) fn air_band_refusal(
    footprint: &Region,
    stock: &Region,
    fixtures: &[(&str, &crate::fixture::FixtureBox)],
    bottom_z: f64,
    leave: f64,
    rings: bool,
) -> Result<(), GenError> {
    if fixtures.is_empty() {
        return Ok(());
    }
    let reach = if leave.is_finite() && leave > 0.0 { footprint.offset(-leave)? } else { footprint.clone() };
    let band = reach.difference(stock)?;
    if band.is_empty() {
        return Ok(());
    }
    for (name, b) in fixtures {
        if *name == crate::fixture::MACHINE_TABLE || b.min.z.max(b.max.z) <= bottom_z {
            continue;
        }
        let t = AIR_BAND_TOL;
        let (x0, x1) = (b.min.x.min(b.max.x) - t, b.max.x.max(b.min.x) + t);
        let (y0, y1) = (b.min.y.min(b.max.y) - t, b.max.y.max(b.min.y) + t);
        if ![x0, x1, y0, y1].iter().all(|v| v.is_finite()) {
            return Err(GenError::Invalid(format!("the fixture '{name}' has a box that cannot be read, so the air band cannot be judged against it")));
        }
        let rect = Region::new(vec![Loop::new(vec![
            Point2::new(x0, y0),
            Point2::new(x1, y0),
            Point2::new(x1, y1),
            Point2::new(x0, y1),
        ])?])?;
        if !band.intersect(&rect)?.is_empty() {
            let (who, way) = if rings {
                ("a tool that is not centre-cutting, on rings started Outside,", "use a centre-cutting tool, or set Pass start to Inside or Auto")
            } else {
                ("the Adaptive strategy", "select the Offset rings strategy")
            };
            return Err(GenError::Invalid(format!("{who} {AIR_BAND_FIXTURE} '{name}' - move the fixture out of that band, or {way}")));
        }
    }
    Ok(())
}

/// The named refusal of [`air_band_refusal`], after the plan that made the band.
pub const AIR_BAND_FIXTURE: &str = "cuts the stock ring from the air up to 2 tool radii past the stock side, and that band meets the fixture";

/// The XY growth of a fixture box for [`air_band_refusal`] (mm): steel
/// contact is contact.
const AIR_BAND_TOL: f64 = 0.01;

#[cfg(test)]
mod law {
    use super::*;

    fn square(h: f64) -> Region {
        let p = |x: f64, y: f64| Point2::new(x, y);
        Region::new(vec![Loop::new(vec![p(-h, -h), p(h, -h), p(h, h), p(-h, h)]).expect("loop")]).expect("region")
    }

    #[test]
    fn a_tilted_whole_model_refuses_by_name() {
        let src = SrcRef::Entity("part".into());
        let err = open_footprint(square(10.0), true, true, &src, &[], None, 3.0, false, 0.0).map(|(f, _)| f).expect_err("a tilted whole model refuses");
        assert!(err.to_string().contains("tilted (3+2) plane"), "{err}");
        let (picked, _) = open_footprint(square(10.0), false, true, &src, &[], None, 3.0, false, 0.0).expect("a picked region stays as given");
        assert!((picked.area().abs() - 400.0).abs() < 1e-6);
    }

    fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Region {
        let p = |x: f64, y: f64| Point2::new(x, y);
        Region::new(vec![Loop::new(vec![p(x0, y0), p(x1, y0), p(x1, y1), p(x0, y1)]).expect("loop")]).expect("region")
    }

    const R: f64 = 3.0;

    /// The footprint before #6124 (the band alone) and now, for a 20 mm
    /// square silhouette in `stock`, a rings op (not the air band).
    fn old_and_new(stock: &Region, leave: f64) -> (Region, Region) {
        old_and_new_air(stock, leave, false)
    }

    /// `air`: the Adaptive air band (`stock_band(r, true) + leave`).
    fn old_and_new_air(stock: &Region, leave: f64, air: bool) -> (Region, Region) {
        let sil = square(10.0);
        let band = machining3d::stock_band(R, air) + if air { leave } else { 0.0 };
        let old = machining3d::open_sides(&sil, R, &Region::empty(), Some(stock), band).expect("old");
        let src = SrcRef::Entity("part".into());
        let (new, _) = open_footprint(sil, true, false, &src, &[], Some(stock), R, air, leave).expect("new");
        (old, new)
    }

    fn same(a: &Region, b: &Region) -> bool {
        a.difference(b).expect("a - b").area().abs() < 1e-9 && b.difference(a).expect("b - a").area().abs() < 1e-9
    }

    /// The threshold: a margin of at least `r + 0.11 + 2 leave` on every
    /// side keeps the footprint as it was; under it the footprint reaches
    /// `2 (r + leave) + 0.1` past the silhouette.
    #[test]
    fn a_margin_under_the_wall_reach_grows_the_footprint_and_a_wide_one_keeps_it() {
        for m in [3.12, 4.0, 20.0] {
            let (old, new) = old_and_new(&square(10.0 + m), 0.0);
            assert!(same(&old, &new), "a margin of {m} keeps the footprint");
        }
        for m in [1.0, 2.5, 3.05] {
            let (old, new) = old_and_new(&square(10.0 + m), 0.0);
            assert!(new.area().abs() > old.area().abs() + 1e-3, "a margin of {m} grows the footprint");
            let reach = square(10.0).offset(2.0 * R + 0.1 - 1e-3).expect("reach");
            assert!(reach.difference(&new).expect("reach - new").area().abs() < 1e-6, "a margin of {m} reaches 2r + 0.1 past the wall");
            let past = new.difference(&square(10.0).offset(2.0 * R + 0.1 + 1e-3).expect("ring")).expect("past");
            assert!(past.difference(&old).expect("past - old").area().abs() < 1e-6, "a margin of {m}: the growth stays within the reach");
        }
    }

    /// The stock to leave moves the threshold by twice the leave.
    #[test]
    fn the_stock_to_leave_moves_the_threshold() {
        let (old, new) = old_and_new(&square(13.5), 0.0);
        assert!(same(&old, &new), "a 3.5 mm margin, no leave: kept");
        let (old, new) = old_and_new(&square(13.5), 0.5);
        assert!(new.area().abs() > old.area().abs() + 1e-3, "a 3.5 mm margin, 0.5 mm leave: grows");
    }

    /// A stock equal to the part has nothing beside the walls: no growth.
    #[test]
    fn a_stock_equal_to_the_part_keeps_the_footprint() {
        let (old, new) = old_and_new(&square(10.0), 0.0);
        assert!(same(&old, &new));
    }

    /// One face flush with the stock, a wide margin elsewhere: the growth
    /// reaches past the flush face only near its corners, within the reach
    /// of the stock beside the other faces - never along the whole face.
    #[test]
    fn a_flush_face_grows_only_near_its_corners() {
        let (old, new) = old_and_new(&rect(-10.0, -15.0, 15.0, 15.0), 0.0);
        let at = |x: f64, y: f64| Point2::new(x, y);
        assert!(!old.contains(at(-14.0, 12.0)) && new.contains(at(-14.0, 12.0)), "a corner of the flush face grows");
        assert!(!new.contains(at(-15.5, 0.0)), "the middle of the flush face does not grow");
        assert!(old.difference(&new).expect("old - new").area().abs() < 1e-9, "the growth only adds");
    }
    /// The Adaptive air band already reaches `2r + 0.01 + leave` past the
    /// stock: it keeps its footprint from a margin of about `0.09 + leave`,
    /// and grows only under that.
    #[test]
    fn the_air_band_keeps_its_footprint_above_a_tenth_of_a_millimetre() {
        for (m, leave) in [(0.2, 0.0), (1.0, 0.0), (0.7, 0.5)] {
            let (old, new) = old_and_new_air(&square(10.0 + m), leave, true);
            assert!(same(&old, &new), "air band, margin {m}, leave {leave}: kept");
        }
        for (m, leave) in [(0.08, 0.0), (0.5, 0.5)] {
            let (old, new) = old_and_new_air(&square(10.0 + m), leave, true);
            assert!(new.area().abs() > old.area().abs() + 1e-4, "air band, margin {m}, leave {leave}: grows");
        }
    }

    /// Stock stands beside a whole model's silhouette only: a stock equal
    /// to the part, a picked area and another source read none.
    #[test]
    fn stock_beside_reads_a_whole_model_with_stock_outside_it_only() {
        let part = SrcRef::Entity("part".into());
        let beside = |region: Region, built: bool, src: &SrcRef, stock: Option<&Region>| stock_beside(&region, built, src, stock).expect("beside");
        assert!(beside(square(10.0), true, &part, Some(&square(11.0))), "1 mm beside a whole model");
        assert!(!beside(square(10.0), true, &part, Some(&square(10.0))), "stock equal to the part");
        assert!(!beside(square(10.0), true, &part, Some(&square(10.04))), "a sliver under the chord sag");
        assert!(!beside(square(10.0), false, &part, Some(&square(11.0))), "a picked or controlled area");
        assert!(!beside(square(10.0), true, &SrcRef::Stock, Some(&square(11.0))), "another source");
        assert!(!beside(square(10.0), true, &part, None), "no stock");
    }

    /// The refusal needs both the ladder's note and stock beside the model.
    #[test]
    fn the_uncut_note_refuses_only_with_stock_beside() {
        let mut path = Toolpath::default();
        assert!(uncut_beside(path.clone(), true).is_ok(), "no note: ok");
        path.notes.push(format!("{}: test", machining3d::NO_LEVEL_ON_MODEL));
        let kept = uncut_beside(path.clone(), false).expect("the note alone, no stock beside: ok with the note");
        assert_eq!(kept, path, "the path passes through unchanged");
        let err = uncut_beside(path, true).expect_err("the note and stock beside refuse");
        assert!(err.to_string().contains("stock beside the model stays standing"), "{err}");
    }
}
