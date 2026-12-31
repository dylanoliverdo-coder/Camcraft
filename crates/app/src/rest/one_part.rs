//! Does a copy of a pattern folder surely stand on the part of the first place (#9212, #9319)?
//!
//! Two blocks cannot stand in each other. So a shift that is shorter than the uncut block proves one block, as long as nothing cut
//! it before this setup. After an earlier setup it proves nothing: the parts can be narrower. Then the part as the earlier setups left
//! it is laid over itself with the shift, and where it meets itself it is one part. After a turn that tips the part, on its side or by an angle, it can
//! have a hollow that the columns do not show, so there only a body with its exact cuts is a proof (#9331). A turn about Z hides none. One owner for the two readers: the program
//! ahead (`rest::copies`) and the rapids at a copy (`operation::rapid_copies`).
//!
//! Provenance: our own document model of the pattern folders (#3012).

use std::hash::Hasher;

use flecs_ecs::core::EntityViewGet;
use flecs_ecs::prelude::World;

use super::across::{Chain, Segment, carried_body, chain_of};
use super::ahead::{Ahead, digest_of};
use super::copies::{MOST_MOVES, Placing, V, all_places, moved, near, places};
use super::declared_past::{CLOSE_TOL, turned_facets};
use super::plate::{Rect, in_one_block};
use super::stock_state::load_moves;
use crate::pick::winding::closed_bodies;
use crate::stock_sim::{CarryTurn, TiltRead, first_posed};
use crate::stock_sim::carry_overlap::Solid;

pub(crate) enum OnePart {
    /// No earlier setup cut the stock: its uncut shape is the proof, and each reader has it.
    Uncut,
    /// The part as the earlier setups left it, once for each block that the way back starts on: a copy must be on each one. None where one
    /// cannot be read.
    Cut(Option<Vec<Solid>>),
}

impl OnePart {
    /// For a chain with its moves. `taken` gives the moves of an operation at all its copies and counts their number. One operation with
    /// none leaves no proof.
    pub(super) fn laid(world: &World, chain: &Chain, taken: impl Fn(&Ahead, &mut usize) -> Option<Vec<Ahead>>) -> Self {
        if !chain.cut_before() {
            return Self::Uncut;
        }
        let (mut laid, mut work) = (Vec::with_capacity(chain.segments.len()), 0usize);
        for (i, s) in chain.segments.iter().enumerate() {
            let earlier = s.ops.iter().filter(|a| !a.suppressed && i + 1 < chain.segments.len());
            let Some(ops) = earlier.map(|a| taken(a, &mut work)).collect::<Option<Vec<_>>>() else { return Self::Cut(None) };
            laid.push(Segment { setup: s.setup.clone(), turn: s.turn, ops: ops.concat() });
        }
        let chain = &Chain { segments: laid };
        let min_r = chain.ops().map(|a| a.radius).fold(f64::INFINITY, f64::min);
        // The exact read (#9351): a wider body could meet itself where the part does not.
        let body = Some(min_r).filter(|r| r.is_finite()).and_then(|r| carried_body(world, chain, r, false, TiltRead::Exact).ok());
        let tipped = chain.segments.iter().filter_map(|s| s.turn.as_ref()).any(CarryTurn::tips);
        let body = body.filter(|b| !tipped || !b.is_hull());
        let uncut = turned_facets(world, chain, crate::setup::effective(world, chain.origin()).as_deref());
        // Nothing tells where the material of a mesh that is not surely closed is, so it proves nothing.
        let uncut = uncut.ok().and_then(|uncut| closed_bodies(&uncut, CLOSE_TOL));
        Self::Cut(body.zip(uncut).map(|(b, uncut)| vec![Solid::of(&b, &uncut)]))
    }

    /// For the operation `name`; a chain that is refused proves nothing. A setup with its own stock in the same hold starts a chain without
    /// the cuts of the setups before it: they count all the same (#9809).
    pub(crate) fn of(world: &World, name: &str, setup: Option<&str>) -> Self {
        super::on_the_table::part(world, name, setup)
    }

    /// The two proofs together. One more can only hold more.
    pub(super) fn and(self, other: Self) -> Self {
        match (self, other) {
            (Self::Uncut, one) | (one, Self::Uncut) => one,
            (Self::Cut(a), Self::Cut(b)) => Self::Cut(a.zip(b).map(|(a, b)| a.into_iter().chain(b).collect())),
        }
    }

    pub(crate) fn is_cut(&self) -> bool {
        matches!(self, Self::Cut(_))
    }

    /// The copy at `c` surely stands on the part of the first place; `uncut` is the proof for a stock that nothing cut before.
    pub(crate) fn holds(&self, c: V, uncut: impl FnOnce() -> bool) -> bool {
        match self {
            Self::Uncut => uncut(),
            Self::Cut(part) => c[2] == 0.0 && part.as_ref().is_some_and(|all| all.iter().all(|p| p.meets_itself([c[0], c[1]]))),
        }
    }

    /// Can one of the blocks at `others` stand where an earlier setup cut the first part? This holds more, so it takes each shift as it
    /// is: with a longer one it would hold less (#9402).
    pub(super) fn is_met_in_its_cut(&self, others: &[V], block: Rect) -> bool {
        self.is_cut() && others.iter().any(|v| in_one_block(*v, block, 1.0))
    }
}

/// `a` as the columns follow it, at all its copies. None for an operation that has no moves or no width to read, for a tilted tool, and for
/// too much work.
pub(super) fn followed(world: &World, a: &Ahead, work: &mut usize) -> Option<Vec<Ahead>> {
    let a = as_read(world, a, true);
    let more = work.saturating_add(a.moves.len().saturating_mul(all_places(world, &a.name).len()));
    if a.moves.is_empty() || a.radius.is_nan() || a.radius <= 0.0 || more > MOST_MOVES || first_posed(&a.moves).is_some() {
        return None;
    }
    *work = more;
    at_all_copies(world, &a)
}

/// `a` at each copy of its folder, on or off: so a copy that goes on or off changes no proof, and the part is never larger than it is.
pub(super) fn at_all_copies(world: &World, a: &Ahead) -> Option<Vec<Ahead>> {
    all_places(world, &a.name).into_iter().map(|v| moved(a, v)).collect()
}

/// `a` as the readings at a copy take it. One of a folder with copy 1 off counts for no other reader (#9101), so its path is not in the
/// chain and is put in here. `with_moves`: the moves of such a one too.
fn as_read(world: &World, a: &Ahead, with_moves: bool) -> Ahead {
    let mut a = a.clone();
    if !a.cut {
        a.cut = true;
        a.path = path_of(world, &a.name).0;
        if with_moves {
            load_moves(world, std::slice::from_mut(&mut a));
        }
    }
    a
}

/// The signatures of the path of `name` and of its tool axes.
pub(super) fn path_of(world: &World, name: &str) -> (u64, u64) {
    let sigs = crate::model::find_by_name(world, name).and_then(|e| e.entity_view(world).try_get::<&crate::schema::Toolpath>(|t| (t.path_sig(), t.pose_sig())));
    sigs.unwrap_or((0, 0))
}

fn put(places: Vec<V>, h: &mut std::hash::DefaultHasher) {
    h.write_usize(places.len());
    places.iter().flatten().for_each(|v| h.write_u64(v.to_bits()));
}

/// For a stamp: the cut of `a` at each place of its folder.
pub(super) fn write_cut(world: &World, a: &Ahead, h: &mut std::hash::DefaultHasher) {
    h.write_u64(digest_of(&[as_read(world, a, false)]));
    h.write_u64(path_of(world, &a.name).1);
    put(all_places(world, &a.name), h);
}

/// For the stamp of a member of a folder, and of an operation beside a block of another folder (#9280): all that the readings at its
/// places take from the program ahead and from the stock. Each
/// operation goes in as [`as_read`] gives it, counted by the other readers or not, with each place of its folder and the ones that are on.
pub(crate) fn write_ahead(world: &World, name: &str, setup: Option<&str>, h: &mut std::hash::DefaultHasher) {
    if crate::operation::write_setup_stock(world, setup, h).is_none() {
        h.write(b"no stock to read");
    }
    let behind = super::BehindClip::of(world, name, setup);
    if !behind.is_empty() {
        let cut = super::cut_before(world, name, setup) || super::cuts_behind(world, name, setup);
        behind.write(world, places(world, name).into_iter().chain(super::places_of_others(world, name, setup).unwrap_or_default()), cut, h);
    }
    // Each such path was judged with a lower block there, or with another proof (#9809).
    let all = || places(world, name).into_iter().chain(super::places_of_others(world, name, setup).unwrap_or_default());
    if !block_salt_skipped() && (super::cut_before(world, name, setup) || super::cuts_behind(world, name, setup)) && all().any(|v| !near(v, [0.0; 3])) {
        h.write(b"the-uncut-block-at-a-copy-9809");
    }
    super::on_the_table::write(world, name, setup, h);
    let Ok(chain) = chain_of(world, name, setup, false) else { return h.write(b"the program ahead is refused") };
    let placing = Placing::of_each(world, name);
    write_step(world, &placing, name, setup, &chain, h);
    chain.term(world, h);
    for s in &chain.segments {
        for a in s.ops.iter().filter(|a| !a.suppressed) {
            h.write_u64(digest_of(&[as_read(world, a, false)]));
            h.write_u64(path_of(world, &a.name).1);
            // One of the same folder cuts each copy itself.
            h.write_u8(u8::from(placing.with(a)));
            put(all_places(world, &a.name), h);
            put(places(world, &a.name), h);
        }
        h.write_u8(0xfe);
    }
}

/// #9402: one word more, with the factor, where it can change what a reader says of `name`.
pub(super) fn write_step(world: &World, p: &Placing, name: &str, setup: Option<&str>, chain: &Chain, h: &mut std::hash::DefaultHasher) {
    if !skip_step() && super::others::a_step_under_the_width(world, p, name, setup, chain) {
        h.write(b"a-rounding-step-under-the-width-9402");
        h.write_u64(p.rounding.stretch.to_bits());
    }
    if !skip_step() && super::others::a_grid_step_under_the_width(world, p, name, setup, chain) {
        h.write(b"the-steps-of-a-grid-under-the-width-9871");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before #9402 did.
    static SKIP_STEP: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The same for the word of #9809.
    static SKIP_BLOCK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn block_salt_skipped() -> bool {
    SKIP_BLOCK.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn block_salt_skipped() -> bool {
    false
}

#[cfg(test)]
fn skip_step() -> bool {
    SKIP_STEP.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_step() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{AddTool, CreateOperation, CreatePatternFolder, History, SetStock};
    use crate::operation::{OpType, SrcRef, seed_params};
    use crate::schema::{Location, PatternKind};
    use crate::stock::StockShape;

    /// Does the word of #9402 move the digest of "Op"? The folder has `member` in it, 3 copies `pitch` apart along Y, on a stock that
    /// is 40 mm wide there.
    fn moved(shape: StockShape, member: &str, pitch: f64) -> bool {
        moved_with(shape, member, pitch, 3, false)
    }

    fn moved_with(shape: StockShape, member: &str, pitch: f64, count: u32, first_off: bool) -> bool {
        let world = crate::world::new_world();
        let mut h = History::default();
        let mill = crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0800-4FL").map(|(_, t)| t).expect("end mill");
        h.execute(&world, AddTool::new(&world, "EM8", mill).expect("tool"));
        h.execute(&world, SetStock::new(&world, shape, Location::default()).expect("stock"));
        for name in ["Op", "Later"] {
            h.execute(&world, CreateOperation::new(&world, name, "EM8", SrcRef::Stock, seed_params(OpType::Face.ordinal())).expect("operation"));
        }
        let kind = PatternKind::Linear { dir: [0.0, -1.0, 0.0], count, spacing: pitch };
        h.execute(&world, CreatePatternFolder::new(&world, &kind, Default::default(), &[member.to_owned()]).expect("folder"));
        if first_off {
            let key = crate::pattern_folder::folder_of_member(&world, member).expect("a folder").0;
            h.execute(&world, crate::commands::SetPatternInstanceEnabled::new(&world, &key, 1, false).expect("copy 1"));
        }
        moves_the_digest(&world, None)
    }

    fn moves_the_digest(world: &World, setup: Option<&str>) -> bool {
        let digest = |before: bool| {
            SKIP_STEP.with(|c| c.set(before));
            let mut d = std::hash::DefaultHasher::new();
            write_ahead(world, "Op", setup, &mut d);
            SKIP_STEP.with(|c| c.set(false));
            d.finish()
        };
        digest(true) != digest(false)
    }

    /// #9445: Setup2 declares a stock that is 60 mm wide in the hold of Setup1, where the block is 40 mm wide. That block decides too.
    #[test]
    fn a_pitch_a_rounding_step_under_the_block_that_stands_reads_stale_once() {
        use crate::commands::{ActivateSetup, CreateSetup, SetSetupStockSource};
        use crate::setup_stock::{StockSource, effective};
        let block = |dy| StockShape::Box { dx: 100.0, dy, dz: 30.0 };
        for member in ["Op", "Later"] {
            for (pitch, stale) in [(1.5748 * 25.4, true), (39.9, false), (40.0, false)] {
                let world = crate::world::new_world();
                let mut h = History::default();
                let mill = crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0800-4FL").map(|(_, t)| t).expect("end mill");
                h.execute(&world, AddTool::new(&world, "EM8", mill).expect("tool"));
                h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"));
                h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("activate"));
                h.execute(&world, SetStock::new(&world, block(40.0), Location::default()).expect("stock"));
                let face = |name: &str| CreateOperation::new(&world, name, "EM8", SrcRef::Stock, seed_params(OpType::Face.ordinal())).expect("operation");
                h.execute(&world, face("Ahead"));
                h.execute(&world, CreateSetup::new(&world, Some("Setup2"), Some("Setup1")).expect("Setup2"));
                h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate"));
                if effective(&world, "Setup2") != Some(StockSource::Own) {
                    h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::Own).expect("own stock"));
                }
                h.execute(&world, SetStock::new(&world, block(60.0), Location::default()).expect("stock"));
                ["Op", "Later"].into_iter().for_each(|name| h.execute(&world, face(name)));
                let kind = PatternKind::Linear { dir: [0.0, -1.0, 0.0], count: 2, spacing: pitch };
                h.execute(&world, CreatePatternFolder::new(&world, &kind, Default::default(), &[member.to_owned()]).expect("folder"));
                assert_eq!(moves_the_digest(&world, Some("Setup2")), stale, "{member}, {pitch}");
            }
        }
    }

    /// #9809: Setup2 carries what Setup1 left. A path with a second place after a cut was judged with a lower block there, so it reads Stale one
    /// time. With no cut before, or with no second place, each stamp stays.
    #[test]
    fn a_path_with_a_second_place_after_a_cut_reads_stale_once() {
        use crate::commands::{ActivateSetup, CreateSetup, SetSetupStockSource};
        use crate::setup_stock::{StockSource, effective};
        for (cut, member, stale) in [(true, Some("Op"), true), (true, Some("Later"), true), (true, None, false), (false, Some("Op"), false), (false, Some("Later"), false)] {
            let world = crate::world::new_world();
            let mut h = History::default();
            let mill = crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0800-4FL").map(|(_, t)| t).expect("end mill");
            h.execute(&world, AddTool::new(&world, "EM8", mill).expect("tool"));
            let face = |name: &str| CreateOperation::new(&world, name, "EM8", SrcRef::Stock, seed_params(OpType::Face.ordinal())).expect("operation");
            h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"));
            h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("activate"));
            h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 100.0, dy: 40.0, dz: 30.0 }, Location::default()).expect("stock"));
            if cut {
                h.execute(&world, face("Ahead"));
            }
            h.execute(&world, CreateSetup::new(&world, Some("Setup2"), Some("Setup1")).expect("Setup2"));
            h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate"));
            if effective(&world, "Setup2") != Some(StockSource::FromPrevious) {
                h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("carried"));
            }
            ["Op", "Later"].into_iter().for_each(|name| h.execute(&world, face(name)));
            if let Some(member) = member {
                let kind = PatternKind::Linear { dir: [0.0, -1.0, 0.0], count: 2, spacing: 45.0 };
                h.execute(&world, CreatePatternFolder::new(&world, &kind, Default::default(), &[member.to_owned()]).expect("folder"));
            }
            let digest = |before: bool| {
                SKIP_BLOCK.with(|c| c.set(before));
                let mut d = std::hash::DefaultHasher::new();
                write_ahead(&world, "Op", Some("Setup2"), &mut d);
                SKIP_BLOCK.with(|c| c.set(false));
                d.finish()
            };
            assert_eq!(digest(true) != digest(false), stale, "a cut before {cut}, {member:?} in a folder");
        }
    }

    #[test]
    fn a_pitch_a_rounding_step_under_the_width_reads_stale_once() {
        let block = || StockShape::Box { dx: 100.0, dy: 40.0, dz: 30.0 };
        for member in ["Op", "Later"] {
            for (pitch, stale) in [(1.5748 * 25.4, true), (1.574_803 * 25.4, true), (40.0, false), (39.9, false), (20.0, false), (0.787 * 25.4, true)] {
                assert_eq!(moved(block(), member, pitch), stale, "{member}, {pitch}");
            }
        }
        assert!(moved(StockShape::Cylinder { diameter: 40.0, height: 30.0 }, "Op", 20.0), "no proof for a round stock");
    }

    /// #9871: one step along each direction of a grid is 277 mm along X and 40 mm along Y, rounded, on a block of 300 x 40. The factor of
    /// #9402 is too short there, and the steps decide.
    #[test]
    fn a_grid_a_rounding_step_under_the_width_reads_stale_once() {
        for member in ["Op", "Later"] {
            for (s1, s2, stale) in [(7.874 * 25.4, 12.599 * 25.4, true), (200.001, 320.002, false), (199.9, 320.0, false)] {
                let world = crate::world::new_world();
                let mut h = History::default();
                let mill = crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0800-4FL").map(|(_, t)| t).expect("end mill");
                h.execute(&world, AddTool::new(&world, "EM8", mill).expect("tool"));
                h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 300.0, dy: 40.0, dz: 30.0 }, Location::default()).expect("stock"));
                for name in ["Op", "Later"] {
                    h.execute(&world, CreateOperation::new(&world, name, "EM8", SrcRef::Stock, seed_params(OpType::Face.ordinal())).expect("operation"));
                }
                let kind = PatternKind::Grid { dir1: [0.0, 1.0, 0.0], count1: 2, spacing1: s1, dir2: [0.75_f64.sqrt(), -0.5, 0.0], count2: 2, spacing2: s2 };
                h.execute(&world, CreatePatternFolder::new(&world, &kind, Default::default(), &[member.to_owned()]).expect("folder"));
                assert_eq!(moves_the_digest(&world, None), stale, "{member}, {s1}, {s2}");
            }
        }
    }

    /// A block that is a rounding step under the width away still meets the cut of the first part, as before #9402. A part that nothing cut has
    /// no such place.
    #[test]
    fn a_block_a_rounding_step_away_is_met_in_the_cut_of_the_first_part() {
        let block = [-50.0, 50.0, -20.0, 20.0];
        for (y, met) in [(30.0, true), (1.5748 * 25.4, true), (40.0, false)] {
            assert_eq!(OnePart::Cut(None).is_met_in_its_cut(&[[0.0, 60.0, 0.0], [0.0, -y, 0.0]], block), met, "{y}");
            assert!(!OnePart::Uncut.is_met_in_its_cut(&[[0.0, -y, 0.0]], block), "{y}, nothing cut before");
        }
    }

    /// 257 copies with copy 1 off are 256, and each reader of the rapids reads so many one by one.
    #[test]
    fn the_most_copies_that_are_read_count_without_copy_1() {
        let block = || StockShape::Box { dx: 100.0, dy: 40.0, dz: 30.0 };
        for (count, off, stale) in [(256, false, true), (257, true, true), (257, false, false), (258, true, false)] {
            assert_eq!(moved_with(block(), "Op", 1.5748 * 25.4, count, off), stale, "{count}, copy 1 off: {off}");
        }
    }
}
