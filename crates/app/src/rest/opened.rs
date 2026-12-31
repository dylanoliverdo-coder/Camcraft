//! What a V2 Bore or a V2 Circular may count on of the program ahead (#4889),
//! beside the reader of the copies of a pattern folder (`copies`, `pilots`,
//! #9212), which reads the stock and the drills at each place. This only takes
//! away: a suppressed operation cuts nothing, a move with a pose of its own is
//! not along the axis of an upright hole, a probe that sets the work offset
//! moves all that was cut before it, in an earlier setup too, and a copy whose
//! tool reaches past the edge of the plate of the first place has the raw stock.
//!
//! One function reads the program, `Inputs::of`. The answer and the stamp are
//! both made from it, so nothing drives a path that is not in its stamp.
//!
//! Provenance: our own document model of the program order (#3012).

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::across::chain_of;
use super::ahead::{Ahead, ahead_of, all_ahead, digest_of};
use super::copies::{Placing, V, near};
use super::one_part::path_of;
use super::pilots::{DrillAhead, drills_at_each_place};
use crate::geometry::Point3;
use crate::model;
use crate::operation::OpParams;

/// All that this module reads of the document.
struct Inputs {
    /// The operations ahead in the setup, and for each one if a probe after it sets a work offset.
    ahead: Vec<(Ahead, bool)>,
    /// The stock that was lowered ahead does not count: an operation of the program stands before such a probe, or a cut on record
    /// is suppressed. The setups that the stock is carried through count too.
    raw: bool,
    /// The poses of each cut that is read, one of an earlier setup too: no other signature holds them.
    poses: Vec<u64>,
    /// The copies of the operation and of the ones ahead; none for one place.
    placing: Option<Placing>,
}

impl Inputs {
    fn of(world: &World, name: &str, setup: Option<&str>, with_moves: bool) -> Self {
        let ahead = ahead_of(world, name, setup, with_moves);
        let zero = |a: &Ahead| {
            let op = model::find_by_name(world, &a.name).and_then(|e| model::operation_of(world, &e));
            op.is_some_and(|op| !op.suppressed && matches!(op.params, OpParams::Probe { set_wcs: Some(_), .. }))
        };
        let last_probe = |ops: &[Ahead]| ops.iter().rposition(zero).unwrap_or(0);
        // What was cut does not stand where it was planned, or the program does not cut it.
        let out_of_place = |ops: &[Ahead]| {
            ops[..last_probe(ops)].iter().any(|a| !a.suppressed && !zero(a)) || ops.iter().any(|a| a.cut && a.suppressed)
        };
        let carried = carried_in(world, name, setup);
        let raw = out_of_place(&ahead) || out_of_place(&carried);
        let poses = ahead.iter().chain(&carried).filter(|a| a.cut).map(|a| path_of(world, &a.name).1).collect();
        let last = last_probe(&ahead);
        let ahead = ahead.into_iter().enumerate().map(|(i, a)| (a, i < last)).collect();
        Self { ahead, raw, poses, placing: Placing::of(world, name) }
    }
}

/// The program ahead from the first operation of the setup that the stock starts in, where the stock comes from another setup. The
/// chain itself leaves the probes out. With a carry that is refused, all that is ahead counts.
fn carried_in(world: &World, name: &str, setup: Option<&str>) -> Vec<Ahead> {
    let chain = chain_of(world, name, setup, false);
    if chain.as_ref().is_ok_and(|c| !c.crosses()) {
        return Vec::new();
    }
    let mut all = all_ahead(world, name, false);
    let start = chain.ok().and_then(|c| all.iter().position(|a| a.setup.as_deref() == c.origin())).unwrap_or(0);
    all.split_off(start)
}

/// The program ahead of one operation. The default is no drill.
#[derive(Debug, Clone, Default)]
pub struct Opened {
    /// The drills, one list for each place that the operation is cut at.
    places: Vec<Vec<DrillAhead>>,
    /// The places beside the first one.
    copies: Vec<V>,
    /// The stock that was lowered ahead does not count.
    raw: bool,
}

impl Opened {
    /// The program ahead of `name` in its setup.
    #[must_use]
    pub fn of(world: &World, name: &str, setup: Option<&str>) -> Self {
        let read = Inputs::of(world, name, setup, true);
        let copies = read.placing.iter().flat_map(|p| p.own.iter().map(|(_, c)| *c)).filter(|c| !near(*c, [0.0; 3])).collect();
        let drills = read.ahead.into_iter().filter(|(a, before)| !before && !a.suppressed).map(|(a, _)| a).collect();
        let mut places = drills_at_each_place(read.placing.as_ref(), drills);
        places.iter_mut().flatten().for_each(|d| d.moves.retain(|m| m.axis.is_none() && m.rotary.is_none()));
        Self { places, copies, raw: read.raw }
    }

    /// The grid of the program ahead tells the stock in the box of `reach` round `c` at each place. It has the cells of the plate of
    /// the first place only (`plate`): what a copy has beside them, or past the edge of the plate, is not in it. So the plate must hold
    /// the whole box at each place, and a wider box is never told more than a narrow one.
    #[must_use]
    pub fn told(&self, plate: Option<(Point3, Point3)>, c: [f64; 2], reach: f64) -> bool {
        if self.raw {
            return false;
        }
        let Some((lo, hi)) = plate else { return self.copies.is_empty() };
        let (lo, hi) = ([lo.x, lo.y], [hi.x, hi.y]);
        let inside = |o: &V, i: usize| c[i] + o[i] - reach >= lo[i] && c[i] + o[i] + reach <= hi[i];
        self.copies.iter().all(|o| (0..2).all(|i| inside(&[0.0; 3], i) && inside(o, i)))
    }

    /// The radius that is open at each place, by `read`, the radius that the drills of one place opened there: the smallest one.
    pub fn open(&self, read: impl Fn(&[DrillAhead]) -> Option<f64>) -> f64 {
        self.places.iter().map(|drills| read(drills).unwrap_or(0.0)).reduce(f64::min).unwrap_or(0.0)
    }
}

/// All of [`Inputs`] into the stamp. The digest of an operation ahead has the signature of its path, which is the
/// points of its moves, and the poses go in beside it; one that cut nothing gives nothing to the answer but its share in `raw`.
pub(crate) fn write(world: &World, name: &str, setup: Option<&str>, h: &mut std::hash::DefaultHasher) {
    let read = Inputs::of(world, name, setup, false);
    let put = |places: &[V], h: &mut std::hash::DefaultHasher| {
        h.write_usize(places.len());
        places.iter().flatten().for_each(|v| h.write_u64(v.to_bits()));
    };
    h.write_u8(u8::from(read.raw) + 2 * u8::from(read.placing.is_some()));
    if let Some(p) = &read.placing {
        put(&p.own.iter().map(|(_, c)| *c).collect::<Vec<V>>(), h);
    }
    h.write_usize(read.poses.len());
    read.poses.iter().for_each(|p| h.write_u64(*p));
    for (a, before) in read.ahead.iter().filter(|(a, _)| a.cut) {
        h.write_u64(digest_of(std::slice::from_ref(a)));
        h.write_u8(u8::from(a.suppressed) + 2 * u8::from(*before));
        if let Some(p) = &read.placing {
            h.write_u8(u8::from(p.with(a)));
            put(&p.places(a), h);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A wider tool is never told more: each place holds its whole box, or the raw stock counts.
    #[test]
    fn each_place_must_hold_the_whole_width_of_the_tool() {
        let plate = Some((Point3::new(-50.0, -50.0, 0.0), Point3::new(50.0, 50.0, 26.0)));
        let told = |copies: &[f64], x: f64, reach: f64| {
            let copies = copies.iter().map(|by| [*by, 0.0, 0.0]).collect();
            Opened { copies, ..Opened::default() }.told(plate, [x, 0.0], reach)
        };
        for (by, reach, want) in [(60.0, 8.0, false), (60.0, 18.0, false), (52.0, 8.0, false), (400.0, 18.0, false), (42.0, 8.0, true), (42.0, 8.1, false), (30.0, 18.0, true)] {
            assert_eq!(told(&[by], 0.0, reach), want, "a copy at +{by}, reach {reach}");
        }
        assert!(!told(&[30.0, 60.0], 0.0, 18.0) && !told(&[20.0], -45.0, 8.0), "one place that is not in the plate is enough");
        assert!(told(&[], 45.0, 18.0), "one place: the grid is made for it");
        for by in [10.0, 45.0, 60.0, 110.0] {
            let wide: Vec<bool> = (1..150).map(|r| told(&[by], 0.0, f64::from(r))).collect();
            assert!(wide.windows(2).all(|w| w[0] || !w[1]), "a copy at +{by}: a wider tool is told more");
        }
    }
}
