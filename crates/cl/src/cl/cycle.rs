//! The drilling intent records: what a hole's cycle is, standing beside
//! the expanded move chain.
//!
//! Provenance: the names carry the RS-274 canned cycles they post to
//! (public standard, general machining practice); the expanded move
//! chain remains the truth for verification, display and simulation,
//! so the two must agree - that agreement is a law with a test, not a
//! hope.

use super::moves::{Move, MoveKind};
use crate::geo2d::Point2;

/// What a drilled hole's cycle is, in the vocabulary the post needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CycleKind {
    /// Shallow conical entry dimple (G81 with dwell at a spot depth).
    Spot,
    /// One straight plunge to depth, rapid retract (G81).
    Drill,
    /// Chip-breaking pecks, each retracted a hair to snap the chip
    /// before continuing (G73).
    Peck,
    /// Deep-hole pecks: every peck fully retracts to R, dwells at the
    /// bottom (G83).
    Deep,
    /// Rigid tapping: feed down and back at pitch·rpm (G84).
    Tap,

    /// Boring: feed in, rapid out (G86's mill-side shape; spindle
    /// orientation is the machine's, M1.7's post word).
    Bore,
    /// Back-boring: feed in AND feed out — the retract must not drag
    /// the already-cut back surface, so no rapid on the way home.
    BackBore,
    /// Tapping with an explicitly selected floating tap holder.
    FloatingTap,
    /// Reaming (#1445): feed in to the bottom and feed back out to R at
    /// the same feed, spindle running, no dwell - RS-274/NGC's G85
    /// (NIST IR 6556, The NIST RS274NGC Interpreter v3, its G85 cycle;
    /// LinuxCNC's G-code reference, G85). A rapid out would score the finished
    /// wall, so the retract is a feed move in the chain too.
    Ream,
    /// Fine boring (#1445, #1479): feed in, dwell, stop the spindle at
    /// its orientation, shift the tip off the wall, rapid out, shift
    /// back at R (Haas Mill Operator's Manual, G76 Fine Boring Canned
    /// Cycle). The shift is the chain's own lateral rapid at the bottom:
    /// a post reads its I and J from that move, so the canned word and
    /// the chain cannot disagree.
    FineBore,
}

/// One hole's machining intent, standing beside the expanded chain:
/// the center, the feed plane it enters at, its bottom, and the cycle's
/// numbers. A post emits one canned block per cycle; re-deriving the
/// cycle from the move chain is exactly what this replaces. Zs are
/// world coordinates, on the same lattice the moves keep.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cycle {
    pub kind: CycleKind,
    pub xy: Point2,
    /// Retract/feed plane: rapids above it, the cycle's feed moves start there.
    pub r_z: f64,
    /// The bottom the cycle cuts to (through holes clear the far wall).
    pub bottom_z: f64,
    /// The material's entry surface at the hole: the plane the tool's
    /// total length may never sink below whole (the reach law's datum).
    pub entry_z: f64,
    /// Depth per peck; 0.0 outside peck cycles.
    pub peck: f64,
    /// Seconds at the bottom; 0.0 means no dwell word.
    pub dwell: f64,
    /// This hole's first move in the chain. Cycle groups are contiguous
    /// in hole order, so `first_move..next.first_move` bounds the moves
    /// that carry the cycle - what the agreement law pins, and what the
    /// reach law's warning points a panel at.
    pub first_move: usize,
    /// The deep-hole pecking numbers that made this hole's chain (#4095);
    /// `None` for every other cycle. The chain is posted as plain moves.
    pub deep: Option<super::deep_peck::DeepPeck>,
}

/// Two lattice numbers are the same point (the chain is on a micrometre lattice).
const SAME: f64 = 1e-6;

/// The opening rapid of a cycle chain (#9651): the zero-length rapid that
/// `PathBuilder::approached` states at the seed when the clearance sits at
/// or below the R plane. It stands at the cycle's anchor - the hole's XY
/// at the R plane - so a reader that looks for the cycle's cut skips it.
/// A posted move record carries the move's end only, and the opening
/// rapid has no length: its end is its start, and one test serves both.
pub fn opening_rapid(kind: MoveKind, x: f64, y: f64, z: f64, anchor: Point2, r_z: f64) -> bool {
    kind == MoveKind::Rapid
        && (x - anchor.x).abs() < SAME
        && (y - anchor.y).abs() < SAME
        && (z - r_z).abs() < SAME
}

impl Cycle {
    /// The move index of this cycle's cut (#9651): `first_move`, past the
    /// opening rapid of no length when the chain opens with one. `None`
    /// when the index does not land on a move of `moves` - the record
    /// points past the chain, and no reader may judge a cut there.
    pub fn cut(&self, moves: &[Move]) -> Option<usize> {
        let mut i = self.first_move;
        while moves
            .get(i)
            .is_some_and(|m| opening_rapid(m.kind, m.to.x, m.to.y, m.to.z, self.xy, self.r_z))
        {
            i += 1;
        }
        moves.get(i).map(|_| i)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::Point3;

    fn mv(kind: MoveKind, from: (f64, f64, f64), to: (f64, f64, f64)) -> Move {
        Move {
            kind,
            from: Point3::new(from.0, from.1, from.2),
            to: Point3::new(to.0, to.1, to.2),
            feed: if kind == MoveKind::Rapid { None } else { Some(100.0) },
            arc: None,
            axis: None,
            rotary: None,
        }
    }

    /// One Drill record on the lattice of these pins: the R plane at
    /// Z 25, the bottom at Z 10, the anchor at `(x, y)`.
    fn cycle(first_move: usize, x: f64, y: f64) -> Cycle {
        Cycle {
            kind: CycleKind::Drill,
            xy: Point2::new(x, y),
            r_z: 25.0,
            bottom_z: 10.0,
            entry_z: 25.0,
            peck: 0.0,
            dwell: 0.0,
            first_move,
            deep: None,
        }
    }

    /// At the R plane the chain opens with the zero-length opening rapid
    /// inside the group: `first_move` points at it, and the cut steps
    /// past it to the plunge. The step stops at the plunge - the lift
    /// back to R ends at the anchor too, and it is not opened past.
    #[test]
    fn the_cut_steps_past_the_zero_length_opening_rapid_at_r() {
        let moves = vec![
            mv(MoveKind::Rapid, (0.0, 0.0, 25.0), (0.0, 0.0, 25.0)),
            mv(MoveKind::Plunge, (0.0, 0.0, 25.0), (0.0, 0.0, 10.0)),
            mv(MoveKind::Rapid, (0.0, 0.0, 10.0), (0.0, 0.0, 25.0)),
        ];
        assert_eq!(cycle(0, 0.0, 0.0).cut(&moves), Some(1));
    }

    /// Over the R plane the opening rapid has real length and stands
    /// outside the group: `first_move` is stamped past it, and the cut
    /// is the same plunge.
    #[test]
    fn the_cut_is_the_plunge_when_the_opening_rapid_stands_outside_the_group() {
        let moves = vec![
            mv(MoveKind::Rapid, (0.0, 0.0, 40.0), (0.0, 0.0, 25.0)),
            mv(MoveKind::Plunge, (0.0, 0.0, 25.0), (0.0, 0.0, 10.0)),
            mv(MoveKind::Rapid, (0.0, 0.0, 10.0), (0.0, 0.0, 25.0)),
        ];
        assert_eq!(cycle(1, 0.0, 0.0).cut(&moves), Some(1));
    }

    /// The second hole: the traverse to it ends at its anchor at the R
    /// plane - the record a stale index would point at. The stamped
    /// `first_move` stands past the traverse, and the cut is the second
    /// plunge; the first hole's opening rapid belongs to another anchor
    /// and is never read. A record that points at the traverse itself
    /// still cuts at the plunge: the traverse ends at this hole's
    /// anchor at R, so it reads as part of the opening.
    #[test]
    fn the_cut_of_the_second_hole_names_its_own_plunge() {
        let moves = vec![
            mv(MoveKind::Rapid, (0.0, 0.0, 25.0), (0.0, 0.0, 25.0)),
            mv(MoveKind::Plunge, (0.0, 0.0, 25.0), (0.0, 0.0, 10.0)),
            mv(MoveKind::Rapid, (0.0, 0.0, 10.0), (0.0, 0.0, 25.0)),
            mv(MoveKind::Rapid, (0.0, 0.0, 25.0), (10.0, 0.0, 25.0)),
            mv(MoveKind::Plunge, (10.0, 0.0, 25.0), (10.0, 0.0, 10.0)),
            mv(MoveKind::Rapid, (10.0, 0.0, 10.0), (10.0, 0.0, 25.0)),
        ];
        assert_eq!(cycle(0, 0.0, 0.0).cut(&moves), Some(1));
        assert_eq!(cycle(4, 10.0, 0.0).cut(&moves), Some(4));
        assert_eq!(cycle(3, 10.0, 0.0).cut(&moves), Some(4));
    }

    /// A record that points past the chain names no cut: no reader may
    /// judge a cut where no move stands.
    #[test]
    fn a_record_past_the_chain_names_no_cut() {
        let moves = vec![
            mv(MoveKind::Rapid, (0.0, 0.0, 25.0), (0.0, 0.0, 25.0)),
            mv(MoveKind::Plunge, (0.0, 0.0, 25.0), (0.0, 0.0, 10.0)),
        ];
        assert_eq!(cycle(2, 0.0, 0.0).cut(&moves), None);
        assert_eq!(cycle(9, 0.0, 0.0).cut(&moves), None);
    }
}
