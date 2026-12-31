//! The 3D Finish link certification of #5837: the stock ceiling that
//! `finishing3d::certify_links` reads over the simulated prior stock, and
//! the scoped stamp salt that makes the 3D Finish caches read Stale once.
//! Provenance: our own design (verify's prior-grid rapid check, the #3704
//! staleness law); no vendor material.

use std::hash::Hasher;

use super::OpParams;
use super::drill_prior::PriorCell;
use crate::cl::Toolpath;
use crate::finishing3d::{self, Finish3DParams};
use crate::geo2d::{Point2, Region};
use crate::geometry::Triangle;
use crate::stock_sim::{Columns, Dexel};
use crate::verify::WideBand;

/// Written into the digest of a 3D Finish operation only: its links,
/// plunges and under-plane retracts read the simulated prior stock (#5837),
/// and a link's steep descents take the plunge feed (#8068).
pub(super) const SALT: &[u8] = b"finish3d-links-retract-5837-descent-feed-8068";

/// The salt, for a 3D Finish operation only.
pub(super) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if matches!(params, OpParams::Finish3D { .. }) {
        h.write(SALT);
    }
}

/// The remaining-stock ceiling of one 3D Finish run: the prior grid's
/// columns (none when no prior operation left a grid), the tool radius
/// and the raw stock top.
pub(super) struct LinkCeiling<'a> {
    cols: Option<Columns<'a>>,
    r: f64,
    raw_top_z: f64,
    /// The shank and holder bands wider than the cutter (#8959).
    bands: Vec<WideBand>,
    /// The op's model excess (#864/#904): what verify acquits the bands with.
    excess: f64,
}

impl<'a> LinkCeiling<'a> {
    /// The ceiling reads the SURE grid (#6224), the grid that
    /// `clearance_stock::acquit` judges the rapids on: a centre-sampled
    /// grid hides a ridge narrower than its cell, and a link placed over
    /// it is convicted by the verify law.
    pub(super) fn of(prior: &'a mut PriorCell, r: f64, raw_top_z: f64) -> Self {
        Self::of_grid(prior.sure(), r, raw_top_z)
    }

    fn of_grid(prior: Option<&'a Dexel>, r: f64, raw_top_z: f64) -> Self {
        Self { cols: prior.map(Columns::of_grid), r, raw_top_z, bands: Vec::new(), excess: 0.0 }
    }

    /// The same ceiling under a tool stack with these wide `bands`, acquitting
    /// with the op's model `excess`: a hop keeps the holder over the stock
    /// beside the cutter too (#8959), and over a part feature the prior grid
    /// never saw (#9080).
    pub(super) fn under(self, bands: Vec<WideBand>, excess: f64) -> Self {
        Self { bands, excess, ..self }
    }

    /// The rapid ceiling reads the same capsule as the verify's prior-grid
    /// rapid check: the tool radius padded by one cell diagonal (#5873).
    /// A narrower read gives a low link that verify convicts.
    fn cylinder(&self, q: Point2) -> Option<f64> {
        let c = self.cols.as_ref()?;
        crate::verify::prior_surface(c, q, self.r + c.cell() * std::f64::consts::SQRT_2)
    }

    /// The hop ceiling reads every column under the capsule that the tool
    /// sweeps from `a` to `b`, with the same pad and the same grid as the
    /// verify's traverse re-read (review 6289838464): a rib between two
    /// samples of a sampled read gives a low hop that verify convicts. No
    /// grid reads the raw stock top, a capsule over no column (off the
    /// grid) too; an unreadable capsule is no proof (`None`).
    fn swept(&self, a: Point2, b: Point2) -> Option<f64> {
        let Some(c) = self.cols.as_ref() else { return Some(self.raw_top_z) };
        let tip = crate::verify::prior_capsule_top(c, (a, b), self.r)?;
        let tip = if tip == f64::NEG_INFINITY { self.raw_top_z } else { tip };
        crate::verify::prior_band_ceiling(c, (a, b), &self.bands).map(|z| tip.max(z))
    }

    /// #9080: the hop ceiling with the part standing under every wide band.
    /// The prior grid never saw a feature outside the stock outline, and
    /// `verify::bands_clear_part` convicts a hop whose holder rides below
    /// such a feature. The lift is the tip height every band needs over the
    /// part ([`crate::verify::part_band_ceiling`]) plus the model excess the
    /// verify acquits with, over the grid read. No proof on either read
    /// leaves the hop at its grid ceiling.
    fn swept_over_drive(&self, a: Point2, b: Point2, drive: &[Triangle]) -> Option<f64> {
        let base = self.swept(a, b)?;
        let lift = crate::verify::part_band_ceiling(drive, (a, b), &self.bands).map(|z| z + self.excess.max(0.0));
        Some(lift.map_or(base, |z| base.max(z)))
    }

    fn ball(&self, q: Point2) -> Option<f64> {
        crate::verify::prior_ball_surface(self.cols.as_ref()?, q, self.r)
    }

    /// `path` with its links certified against this ceiling.
    pub(super) fn certify(&self, path: Toolpath, drive: &[Triangle], fp: &Finish3DParams, clip: Option<&Region>) -> Toolpath {
        let (cyl, ball, swept) = (|q| self.cylinder(q), |q| self.ball(q), |a, b| self.swept_over_drive(a, b, drive));
        let stock = finishing3d::StockCeiling { cylinder_at: &cyl, swept_at: &swept, ball_at: &ball, raw_top_z: self.raw_top_z };
        finishing3d::certify_links(path, drive, fp, &stock, clip, camcraft_motion::approach::DEFAULT_PLUNGE_HEIGHT)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_salt_is_for_3d_finish_only() {
        let digest = |kind: super::super::OpType| {
            let mut h = std::hash::DefaultHasher::new();
            write(&super::super::seed_params(kind.ordinal()), &mut h);
            h.finish()
        };
        let (mut salted, empty) = (std::hash::DefaultHasher::new(), std::hash::DefaultHasher::new().finish());
        salted.write(SALT);
        assert_eq!(digest(super::super::OpType::Finish3D), salted.finish());
        assert_eq!(digest(super::super::OpType::Contour), empty);
        assert_eq!(digest(super::super::OpType::Drill), empty);
    }

    /// #8068 changed the feed of a link's steep descents, so a cache stamped
    /// with the salt of #5837 alone must read Stale.
    #[test]
    fn a_finish_cache_from_before_the_link_descent_feed_reads_stale() {
        let (mut now, mut before) = (std::hash::DefaultHasher::new(), std::hash::DefaultHasher::new());
        write(&super::super::seed_params(super::super::OpType::Finish3D.ordinal()), &mut now);
        before.write(b"finish3d-links-retract-5837");
        assert_ne!(now.finish(), before.finish());
    }

    #[test]
    fn no_prior_grid_reads_no_ceiling() {
        let mut none = PriorCell::of_grids(None, None);
        let ceil = LinkCeiling::of(&mut none, 3.0, 10.0);
        assert_eq!(ceil.cylinder(Point2::new(0.0, 0.0)), None);
        assert_eq!(ceil.ball(Point2::new(0.0, 0.0)), None);
    }

    /// A block topped at 10 on a 0.25 cell, cut down to 2 for every
    /// column whose centre lies at `x < edge` (a slab cut): a step at
    /// `edge`.
    fn step_at(edge: f64) -> Dexel {
        let mut d = Dexel::block(-10.0, -10.0, 10.0, 10.0, 10.0, 0.25).expect("block");
        let x = edge - 20.0;
        d.cut_chord(crate::geometry::Point3::new(x, -100.0, 2.0), crate::geometry::Point3::new(x, 100.0, 2.0), 20.0);
        d
    }

    /// Review 6272103185: the ceiling's disc is the tool radius padded by
    /// one whole cell diagonal (#5873). The first standing column centre
    /// (3.375, 0.125) is 3.275 from `q` - past the bare radius 3 and past
    /// a half-diagonal pad (3.177), inside the full one (3.354).
    #[test]
    fn the_cylinder_reads_a_step_one_cell_diagonal_past_the_radius() {
        let dex = step_at(3.25);
        let ceil = LinkCeiling::of_grid(Some(&dex), 3.0, 10.0);
        let q = Point2::new(0.1, 0.125);
        let cols = Columns::of_grid(&dex);
        assert!(crate::verify::prior_surface(&cols, q, 3.0).is_some_and(|z| z < 2.5), "the bare disc misses the step");
        let top = ceil.cylinder(q);
        assert!(top.is_some_and(|z| z > 9.5), "the padded disc reads the step: {top:?}");
    }

    /// #6224: the ceiling reads the sure grid that the verify law judges
    /// the links on, not the centre grid.
    #[test]
    fn the_ceiling_reads_the_sure_grid() {
        let (air, stock) = (step_at(20.0), step_at(-20.0));
        let mut prior = PriorCell::of_grids(Some(air), Some(stock));
        let top = LinkCeiling::of(&mut prior, 3.0, 10.0).cylinder(Point2::new(0.0, 0.0));
        assert!(top.is_some_and(|z| z > 9.5), "the sure grid's stock stands under the link: {top:?}");
    }

    /// Review 6289838464: a 0.25 grid faced to 8.5 over a flat part at 8,
    /// but for one 0.5 wide rib at 16 centred on `rib`.
    fn rib_at(rib: f64) -> Dexel {
        let mut d = Dexel::block(-205.0, -5.0, 205.0, 5.0, 16.0, 0.25).expect("block");
        let (left, right) = (rib - 0.26, rib + 0.26);
        use crate::geometry::Point3;
        d.cut_chord(Point3::new(left - 300.0, -100.0, 8.5), Point3::new(left - 300.0, 100.0, 8.5), 300.0);
        d.cut_chord(Point3::new(right + 300.0, -100.0, 8.5), Point3::new(right + 300.0, 100.0, 8.5), 300.0);
        d
    }

    /// Review 6289838464 blocker 1: a 400 mm hop of a 2 mm tool over a rib
    /// that stands between two of its ceiling's samples. The certified hop
    /// rides over the rib (or at the clearance plane), and the verify law's
    /// prior-grid traverse re-read acquits every lateral rapid it keeps.
    #[test]
    fn a_long_hop_rides_over_a_rib_between_samples_and_verify_acquits_it() {
        use crate::cl::{Move, MoveKind};
        use crate::finishing3d::{FinishPattern, GapLink};
        use crate::geometry::Point3 as P;
        let mv = |kind, from: (f64, f64), z0, to: (f64, f64), z1| Move {
            rotary: None,
            kind,
            from: P::new(from.0, from.1, z0),
            to: P::new(to.0, to.1, z1),
            feed: (kind != MoveKind::Rapid).then_some(300.0),
            arc: None,
            axis: None,
        };
        let raw = Toolpath {
            moves: vec![
                mv(MoveKind::Rapid, (-201.0, 0.0), 47.0, (-201.0, 0.0), 47.0),
                mv(MoveKind::Plunge, (-201.0, 0.0), 47.0, (-201.0, 0.0), 8.0),
                mv(MoveKind::Feed, (-201.0, 0.0), 8.0, (-200.0, 0.0), 8.0),
                mv(MoveKind::Feed, (-200.0, 0.0), 8.0, (-200.0, 0.0), 47.0),
                mv(MoveKind::Rapid, (-200.0, 0.0), 47.0, (200.0, 0.0), 47.0),
                mv(MoveKind::Plunge, (200.0, 0.0), 47.0, (200.0, 0.0), 8.0),
                mv(MoveKind::Feed, (200.0, 0.0), 8.0, (201.0, 0.0), 8.0),
                mv(MoveKind::Rapid, (201.0, 0.0), 8.0, (201.0, 0.0), 47.0),
            ],
            ..Default::default()
        };
        let fp = Finish3DParams {
            pattern: FinishPattern::Parallel,
            stepover: Some(0.5),
            tool_diameter: 2.0,
            tolerance: 0.1,
            chord_tolerance: None,
            clearance_z: 47.0,
            retract_z: None,
            top_z: 16.0,
            bottom_z: 8.0,
            feed: 1500.0,
            plunge_feed: 300.0,
            climb: true,
            ramp: false,
            min_step: None,
            ramp_angle: 45.0,
            entry_ramp: false,
            steep_stepover: None,
            pencil_reference: None,
            gap_link: GapLink::Jump,
            waterlines: true,
        };
        let (a, b, c, d) = (P::new(-210.0, -6.0, 8.0), P::new(210.0, -6.0, 8.0), P::new(210.0, 6.0, 8.0), P::new(-210.0, 6.0, 8.0));
        let part = vec![Triangle::new(a, b, c), Triangle::new(a, c, d)];
        // X0 is a sample of the old 64-interval ceiling (6.25 mm apart);
        // every other rib position lies between two samples.
        for rib in [0.0, 0.75, 1.5, 2.25, 3.0, 3.75, 4.5, 5.25] {
            let dex = rib_at(rib);
            let out = LinkCeiling::of_grid(Some(&dex), 1.0, 16.0).certify(raw.clone(), &part, &fp, None);
            let lateral = |m: &Move| m.kind == MoveKind::Rapid && (m.to.x - m.from.x).abs() > 1.0;
            let mut warns: Vec<crate::verify::Warning> = (0..out.moves.len())
                .filter(|&at| lateral(&out.moves[at]))
                .map(|at| crate::verify::Warning::RapidInStock { at })
                .collect();
            let tr = crate::verify::Traverse { part: &part, tool_r: 1.0, clearance_z: 47.0, z_tol: 1e-3, excess: 0.0, under_plane: true, bands: &[] };
            crate::verify::acquit_traverses_by_prior(&out, crate::verify::Mode::Area, &Columns::of_grid(&dex), &tr, &mut warns);
            assert!(warns.is_empty(), "rib at X{rib}: verify convicts the hop: {warns:?} in {:?}", out.moves);
            for m in out.moves.iter().filter(|m| lateral(m)) {
                assert!(m.to.z > 16.0 || m.to.z >= 47.0, "rib at X{rib}: the hop at Z{} runs through the rib", m.to.z);
            }
        }
    }

    /// #8959: a hop along a trench as wide as the cutter. The cutter alone may
    /// ride at the trench floor. A holder that starts 12 mm over the tip lifts
    /// the hop until it clears the walls.
    #[test]
    fn a_hop_keeps_the_holder_over_the_walls_beside_the_cutter() {
        use crate::geometry::Point3;
        let mut dex = Dexel::block(-20.0, -20.0, 20.0, 20.0, 30.0, 0.25).expect("block");
        dex.cut_chord(Point3::new(-30.0, 0.0, 10.0), Point3::new(30.0, 0.0, 10.0), 4.0);
        let (a, b) = (Point2::new(-15.0, 0.0), Point2::new(15.0, 0.0));
        let hop = |bands: Vec<WideBand>| LinkCeiling::of_grid(Some(&dex), 3.0, 30.0).under(bands, 0.0).swept(a, b);
        assert_eq!(hop(vec![]), Some(10.0));
        assert_eq!(hop(vec![(12.0, 10.0)]), Some(18.0), "the walls' top less the holder's height");
        assert_eq!(hop(vec![(25.0, 10.0)]), Some(10.0), "a holder over the walls changes nothing");
        assert_eq!(hop(vec![(f64::NAN, 10.0)]), None, "no proof");
    }

    /// A closed box as twelve facets, outward winding, from two corners.
    fn cube(lo: (f64, f64, f64), hi: (f64, f64, f64)) -> Vec<Triangle> {
        use crate::geometry::Point3 as P;
        let (x0, y0, z0) = lo;
        let (x1, y1, z1) = hi;
        let (a, b, c, d) = (P::new(x0, y0, z0), P::new(x1, y0, z0), P::new(x1, y1, z0), P::new(x0, y1, z0));
        let (e, f, g, h) = (P::new(x0, y0, z1), P::new(x1, y0, z1), P::new(x1, y1, z1), P::new(x0, y1, z1));
        vec![
            Triangle::new(a, c, b), Triangle::new(a, d, c),
            Triangle::new(e, f, g), Triangle::new(e, g, h),
            Triangle::new(a, b, f), Triangle::new(a, f, e),
            Triangle::new(c, d, h), Triangle::new(c, h, g),
            Triangle::new(b, c, g), Triangle::new(b, g, f),
            Triangle::new(d, a, e), Triangle::new(d, e, h),
        ]
    }

    /// #9080's row: no explicit retract, prior stock faced to 10 over
    /// [-20,20]x[-5,5], a part floor at 8, and a lug to 25 that stands
    /// outside the stock outline. A 30 mm hop of a 6 mm tool, one wide band
    /// 12 mm over the tip at radius 10. The prior grid never saw the lug, so
    /// the grid read alone lowers the hop to Z11 and its holder meets the
    /// lug; the certification lifts over the drive under the bands, to Z14:
    /// the holder bottom at Z26 clears the lug, and verify's prior-grid
    /// traverse re-read acquits every lateral rapid it keeps. Without the
    /// lift the hop runs at Z11, verify convicts it with a shank hit, and
    /// this test fails.
    #[test]
    fn a_hop_without_retract_lifts_over_a_lug_outside_the_stock_outline() {
        use crate::cl::{Move, MoveKind};
        use crate::finishing3d::{FinishPattern, GapLink};
        use crate::geometry::Point3 as P;
        let mv = |kind, from: (f64, f64), z0, to: (f64, f64), z1| Move {
            rotary: None,
            kind,
            from: P::new(from.0, from.1, z0),
            to: P::new(to.0, to.1, z1),
            feed: (kind != MoveKind::Rapid).then_some(300.0),
            arc: None,
            axis: None,
        };
        let raw = Toolpath {
            moves: vec![
                mv(MoveKind::Feed, (-19.0, 0.0), 8.0, (-15.0, 0.0), 8.0),
                mv(MoveKind::Feed, (-15.0, 0.0), 8.0, (-15.0, 0.0), 20.0),
                mv(MoveKind::Rapid, (-15.0, 0.0), 20.0, (15.0, 0.0), 20.0),
                mv(MoveKind::Plunge, (15.0, 0.0), 20.0, (15.0, 0.0), 8.0),
            ],
            ..Default::default()
        };
        let fp = Finish3DParams {
            pattern: FinishPattern::Parallel,
            stepover: Some(0.5),
            tool_diameter: 6.0,
            tolerance: 0.1,
            chord_tolerance: None,
            clearance_z: 55.0,
            retract_z: None,
            top_z: 25.0,
            bottom_z: 8.0,
            feed: 1500.0,
            plunge_feed: 300.0,
            climb: true,
            ramp: false,
            min_step: None,
            ramp_angle: 45.0,
            entry_ramp: false,
            steep_stepover: None,
            pencil_reference: None,
            gap_link: GapLink::Jump,
            waterlines: true,
        };
        let (a, b, c, d) = (P::new(-20.0, -5.0, 8.0), P::new(20.0, -5.0, 8.0), P::new(20.0, 5.0, 8.0), P::new(-20.0, 5.0, 8.0));
        let mut part = vec![Triangle::new(a, b, c), Triangle::new(a, c, d)];
        part.extend(cube((-2.0, 6.0, 0.0), (2.0, 8.0, 25.0)));
        let dex = Dexel::block(-20.0, -5.0, 20.0, 5.0, 10.0, 0.25).expect("block");
        let bands = vec![(12.0, 10.0)];
        let out = LinkCeiling::of_grid(Some(&dex), 3.0, 10.0).under(bands.clone(), 0.0).certify(raw, &part, &fp, None);
        let lateral = |m: &Move| m.kind == MoveKind::Rapid && (m.to.x - m.from.x).abs() > 1.0;
        let mut warns: Vec<crate::verify::Warning> = (0..out.moves.len())
            .filter(|&at| lateral(&out.moves[at]))
            .map(|at| crate::verify::Warning::RapidInStock { at })
            .collect();
        let tr = crate::verify::Traverse { part: &part, tool_r: 3.0, clearance_z: 55.0, z_tol: 1e-3, excess: 0.0, under_plane: true, bands: &bands };
        crate::verify::acquit_traverses_by_prior(&out, crate::verify::Mode::Area, &Columns::of_grid(&dex), &tr, &mut warns);
        assert!(warns.is_empty(), "verify convicts the hop: {warns:?} in {:?}", out.moves);
        for m in out.moves.iter().filter(|m| lateral(m)) {
            assert!(m.to.z >= 13.0, "the hop at Z{} runs into the lug at Z25", m.to.z);
            assert!(m.to.z + 12.0 >= 25.0, "the holder bottom at Z{} meets the lug", m.to.z + 12.0);
        }
    }
}
