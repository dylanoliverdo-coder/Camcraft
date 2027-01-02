//! A DXF whose outline is broken: which operation refuses it, and where (#9556,
//! #9574, #9580).
//!
//! A whole profile or a picked layer is cut by its closed outlines. An outline
//! that is open would be cut on its line, into the part, and an outline that
//! the chainer could not chain would be missing from the program. Both are
//! refused. A chain that is picked by itself is the user's statement that it is
//! an open run, so it is cut on its line - but not when it is open only because
//! import left out short pieces at its ends, and not when it lost a part there.
//!
//! `Side::Auto` comes from the nesting of the closed chains. It does not know a
//! contour that is not closed, so a hole in one reads as an outside. Thus Auto
//! gives a side only while each contour of the drawing is closed (#9675). If not,
//! the cut asks: close the contour, or state the side.
//!
//! Provenance: our own reading of our own sketch chains; no vendor material.

use std::hash::{DefaultHasher, Hasher};

use flecs_ecs::prelude::World;

use crate::geo2d::Point2;
use crate::geometry::sketch_chains::{outline_faults, smallest_gap, ChainError, ChainId, LeftOut, OutlineFault};
use crate::machining2d::{GenError, Side};
use crate::script::dxf::unit_word;
use crate::sketch_data::SketchData;

use super::dxf_way_out::{self, FRAME, NO_OUTLINE, TOGETHER, TOGETHER_PLASMA};
use super::{dxf_hatch, ChainOverride, ChainSide, FeatureSel, OpParams, SrcRef};

/// An operation that cuts the outlines of a drawing, with what decides if it
/// takes an open run.
#[derive(Clone, Copy)]
pub(super) enum Cut<'a> {
    Plasma,
    /// With its rows: a run with the side Left or Right is stated as a run.
    Contour(&'a [ChainOverride]),
    /// Has no side for each chain: a run is stated by its pick only.
    Laser,
    /// Refuses each open chain itself (`chamfer_sketch`), with [`open_ends`].
    Chamfer,
}

impl<'a> Cut<'a> {
    fn of(params: &'a OpParams) -> Option<Self> {
        match params {
            OpParams::PlasmaProfile(_) => Some(Self::Plasma),
            OpParams::Contour { chain_overrides, .. } => Some(Self::Contour(chain_overrides)),
            OpParams::LaserProfile(_) => Some(Self::Laser),
            OpParams::Chamfer2D { .. } => Some(Self::Chamfer),
            _ => None,
        }
    }

    fn word(self) -> &'static str {
        match self {
            Self::Plasma => "plasma profile",
            Self::Contour(_) => "2D Contour",
            Self::Laser => "laser profile",
            Self::Chamfer => "2D Chamfer",
        }
    }

    /// How `src` takes the geometry of `fault`; `None` when it does not, or
    /// when the fault is an open run that the user stated as one.
    fn takes(self, src: &SrcRef, name: &str, fault: &OutlineFault) -> Option<How> {
        let (layer, chain) = match fault {
            OutlineFault::Lost { layer, .. } => (layer, None),
            OutlineFault::Open { .. } if matches!(self, Self::Chamfer) => return None,
            OutlineFault::Open { layer, chain, .. } => (layer, Some(*chain)),
        };
        let left_out = matches!(fault, OutlineFault::Open { left_out: Some(_), .. });
        if let (Self::Contour(rows), Some(id), false) = (self, chain, left_out)
            && rows.iter().any(|o| o.entity == name && o.chain == id && matches!(o.side, Some(ChainSide::Left | ChainSide::Right)))
        {
            return None;
        }
        let SrcRef::Selection(items) = src else {
            return matches!(src, SrcRef::Entity(_)).then_some(How::Drawing);
        };
        let of_profile = || items.iter().filter(|g| g.entity == name).map(|g| &g.feature);
        if chain.is_some_and(|id| of_profile().any(|f| matches!(f, FeatureSel::SketchChain(c) if *c == id))) {
            return left_out.then_some(How::Picked);
        }
        of_profile().any(|f| matches!(f, FeatureSel::SketchLayer(l) if l == layer)).then_some(How::Drawing)
    }
}

/// How the source takes a chain or a piece of the drawing.
#[derive(Clone, Copy, PartialEq, Eq)]
enum How {
    /// With the whole profile, or with its layer.
    Drawing,
    /// As a chain that is picked by itself.
    Picked,
}

/// Salt the stamp `h` of an operation that is refused for a broken outline. Its
/// cache from before the refusal can hold the wrong program, so it reads Stale;
/// each other operation keeps its stamp.
pub(super) fn stamp_salt(world: &World, src: &SrcRef, params: &OpParams, h: &mut DefaultHasher) {
    let Some(cut) = Cut::of(params) else { return };
    if refuse_broken_outline(world, src, cut).is_err() {
        let salt: &[u8] = if matches!(cut, Cut::Plasma) { b"plasma-broken-outline-9556" } else { b"dxf-broken-outline-9574" };
        h.write(salt);
    }
    let unsure = unsure_sides(world, src, params);
    if unsure.outline {
        h.write(b"dxf-unsure-auto-side-9580");
    }
    if unsure.hatch {
        h.write(b"dxf-hatch-auto-side-10168");
    }
}

/// Refuse the first fault of the outlines that `src` takes.
pub(super) fn refuse_broken_outline(world: &World, src: &SrcRef, cut: Cut) -> Result<(), GenError> {
    for name in crate::sketch_model::source_profiles(world, src) {
        let Some((_, sketch)) = crate::sketch::find(world, &name) else {
            continue;
        };
        let data = &sketch.data;
        let faults = outline_faults(data.primitives(), data.chains(), data.join_tolerance())
            .map_err(|e| GenError::Invalid(format!("DXF profile '{name}' cannot be checked for broken outlines: {e}")))?;
        let mut taken = faults.iter().filter_map(|f| Some((f, cut.takes(src, &name, f)?)));
        let Some((fault, how)) = taken.next() else {
            continue;
        };
        let more = match taken.count() {
            0 => String::new(),
            1 => " One more place has a fault.".to_owned(),
            n => format!(" {n} more places have a fault."),
        };
        let text = Place::of(data).text(data, &name, fault, how, cut);
        // With the gap closed, the picks of the operation decide what the cut keeps clear of.
        let with_others = how == How::Drawing && !data.chains().closed.is_empty();
        let together = match cut {
            Cut::Plasma if with_others => format!(" {TOGETHER_PLASMA}"),
            Cut::Contour(_) if with_others => format!(" {TOGETHER}"),
            _ => String::new(),
        };
        return Err(GenError::Invalid(format!("{}: {text}{more}{together} {FRAME}.", cut.word())));
    }
    Ok(())
}

/// Where the open chain `id` of the profile `name` ends, as one sentence.
pub(super) fn open_ends(world: &World, name: &str, id: ChainId) -> Option<String> {
    let (_, sketch) = crate::sketch::find(world, name)?;
    let data = &sketch.data;
    let faults = outline_faults(data.primitives(), data.chains(), data.join_tolerance()).ok()?;
    faults.iter().find_map(|fault| match fault {
        OutlineFault::Open { chain, layer, left_out } if *chain == id => {
            let gap = Place::of(data).gap(data, id, *left_out);
            Some(format!("On layer '{layer}' of DXF profile '{name}', {gap}"))
        }
        _ => None,
    })
}

/// Asks for each drawing if its Auto sides are sure. It keeps the last answer,
/// so a walk of a profile reads its outlines one time.
#[derive(Default)]
pub(super) struct AutoSides(Option<(String, Option<String>)>);

impl AutoSides {
    /// Why the nesting of the closed chains of the profile `name` gives no sure
    /// side; `None` when it does.
    pub(super) fn unsure(&mut self, world: &World, name: &str) -> Option<String> {
        if self.0.as_ref().is_none_or(|(last, _)| last != name) {
            let (_, sketch) = crate::sketch::find(world, name)?;
            self.0 = Some((name.to_owned(), unsure_role(&sketch.data)));
        }
        self.0.as_ref()?.1.clone()
    }

    /// Why the closed chain `id` of the profile `name` has no sure side, and what to do about it.
    pub(super) fn unsure_chain(&mut self, world: &World, name: &str, id: ChainId) -> Option<(String, &'static str)> {
        let outline = self.unsure(world, name).map(|why| (why, dxf_way_out::CONTOUR));
        outline.or_else(|| Some((dxf_hatch::unsure_in(world, name, id)?, dxf_way_out::HATCH)))
    }
}

/// Why the nesting of the closed chains of `data` is not sure; `None` when it is
/// (#9675). There is one rule: the nesting knows closed chains only, so it is sure
/// only when the drawing has no other contour. [`outline_faults`] says that, as for
/// each cut of a whole drawing. What an open contour looks like decides nothing.
pub(crate) fn unsure_role(data: &SketchData) -> Option<String> {
    let faults = match outline_faults(data.primitives(), data.chains(), data.join_tolerance()) {
        Ok(faults) => faults,
        Err(e) => return Some(format!("the drawing cannot be checked for open contours: {e}.")),
    };
    // Lost geometry is named first, then the smallest gap. A list with a fault always asks.
    let lost = faults.iter().find(|f| matches!(f, OutlineFault::Lost { .. }));
    let fault = lost.or_else(|| smallest_gap(&faults, data.chains())).or(faults.first())?;
    let place = Place::of(data);
    let what = match fault {
        OutlineFault::Lost { layer, at, error } => {
            format!("on layer '{layer}', at {} (drawing coordinates, {}) {}.", place.at(*at), place.unit, why(error))
        }
        OutlineFault::Open { chain, layer, left_out } => format!("on layer '{layer}', {}", place.gap(data, *chain, *left_out)),
    };
    let more = match faults.len() {
        1 => String::new(),
        2 => " One more contour is not closed.".to_owned(),
        n => format!(" {} more contours are not closed.", n - 1),
    };
    Some(format!("the drawing has a contour that is not closed: {what}{more}"))
}

/// What makes an Auto side that an operation reads not sure.
#[derive(Default)]
struct UnsureSides {
    /// The drawing has a contour that is not closed.
    outline: bool,
    /// The chain stands in a HATCH that no contour draws (#10168).
    hatch: bool,
}

/// Whether an operation reads the Auto side of a chain that has no sure one.
fn unsure_sides(world: &World, src: &SrcRef, params: &OpParams) -> UnsureSides {
    let rows: &[ChainOverride] = match params {
        OpParams::PlasmaProfile(op) => &op.chain_overrides,
        OpParams::Contour { side: Side::Auto, chain_overrides, .. } => chain_overrides,
        OpParams::Chamfer2D { side: Side::Auto, .. } => &[],
        OpParams::LaserProfile(_) => &[],
        _ => return UnsureSides::default(),
    };
    let laser = matches!(params, OpParams::LaserProfile(_));
    // A laser reads the side of each picked ring (`laser_sketch`), and refuses a whole drawing
    // with an open contour. A HATCH counts for both.
    let by_outline = !laser || matches!(src, SrcRef::Selection(_));
    let (mut sides, mut found) = (AutoSides::default(), UnsureSides::default());
    let _ = super::contour_sketch_pick::visit_src_chains(world, src, |name, _, chain, _| {
        let asks = chain.is_closed() && !rows.iter().any(|o| o.entity == name && o.chain == chain.id() && o.side.is_some());
        found.outline = found.outline
            || asks
                && by_outline
                && sides.unsure(world, name).is_some()
                && !(laser && super::laser_sketch::holds_the_picked_runs(world, src, name, chain));
        found.hatch = found.hatch || asks && dxf_hatch::unsure_in(world, name, chain.id()).is_some();
        Ok(())
    });
    found
}

/// Writes places and lengths in the unit of the drawing, so that the user finds
/// them in the program that made it.
pub(super) struct Place {
    unit: String,
    mm: f64,
    decimals: usize,
    tolerance: f64,
}

impl Place {
    pub(super) fn of(data: &SketchData) -> Self {
        let unit = data.units().applied;
        let mm = unit.millimeters_per_unit();
        // About a micron in each unit: 3 decimals of a millimetre, 4 of an inch.
        let decimals = (mm.log10().round() + 3.0).clamp(0.0, 9.0) as usize;
        Self { unit: unit_word(unit), mm, decimals, tolerance: data.join_tolerance() }
    }

    fn number(&self, mm: f64) -> String {
        let text = format!("{:.*}", self.decimals, mm / self.mm);
        // A rounded -0 is 0.
        match text.strip_prefix('-') {
            Some(rest) if rest.chars().all(|c| matches!(c, '0' | '.')) => rest.to_owned(),
            _ => text,
        }
    }

    fn at(&self, p: Point2) -> String {
        format!("X{} Y{}", self.number(p.x), self.number(p.y))
    }

    /// Two points of the drawing, with its unit.
    pub(super) fn span(&self, from: Point2, to: Point2) -> String {
        format!("from {} to {} (drawing coordinates, {})", self.at(from), self.at(to), self.unit)
    }

    fn pieces(&self, n: usize) -> String {
        let (word, are) = if n == 1 { ("piece", "is") } else { ("pieces", "are") };
        format!("Import left out {n} {word} there that {are} shorter than the join tolerance ({:.3} mm)", self.tolerance)
    }

    /// Where the open chain `id` is open: at the pieces that import left out,
    /// else at the nearest other end.
    fn gap(&self, data: &SketchData, id: ChainId, left_out: Option<LeftOut>) -> String {
        let between = left_out.filter(|l| l.between);
        let Some((from, to)) = between.map(|l| (l.from, l.to)).or_else(|| data.chains().gap_of(id)) else {
            return "it is open.".to_owned();
        };
        let gap = (from.x - to.x).hypot(from.y - to.y);
        let left_out = between.map(|l| format!(" {}.", self.pieces(l.pieces))).unwrap_or_default();
        format!("it is open {}, a gap of {} {} ({gap:.3} mm).{left_out}", self.span(from, to), self.number(gap), self.unit)
    }

    fn text(&self, data: &SketchData, name: &str, fault: &OutlineFault, how: How, cut: Cut) -> String {
        match fault {
            OutlineFault::Lost { layer, at, error } => format!(
                "DXF profile '{name}' has an outline on layer '{layer}' that cannot be cut, and the program would leave it out: \
                 at {} (drawing coordinates, {}) {}. Repair the drawing there.",
                self.at(*at),
                self.unit,
                why(error)
            ),
            OutlineFault::Open { layer, left_out: Some(l), .. } if how == How::Picked && !l.between => format!(
                "DXF profile '{name}' has an open run on layer '{layer}' that lost a part at its end, {}. {}, and the program \
                 would leave that part out. Draw that part as one line, or delete these pieces.",
                self.span(l.from, l.to),
                self.pieces(l.pieces)
            ),
            OutlineFault::Open { chain, layer, left_out } => {
                let way_out = match (how, cut) {
                    (How::Picked, _) => String::new(),
                    (How::Drawing, _) if left_out.is_some() => String::new(),
                    // The rings give the laser its sides, so they are picked too. A hole beside a
                    // picked run asks (`laser_sketch::holds_the_picked_runs`).
                    (How::Drawing, Cut::Laser) => {
                        " If it is a slit or a line to cut or mark that stands inside a part without holes, pick each such run by itself, \
                         and pick the outline of the part. A part with holes and such lines, or a line that touches the outline, needs a \
                         drawing without the lines."
                            .to_owned()
                    }
                    // A run knows no other contour: its lead and its line can cross one. Alone, it can cross none.
                    (How::Drawing, _) if alone(data) => " If it is a line to cut along and no outline, pick it by itself.".to_owned(),
                    (How::Drawing, _) => format!(" {NO_OUTLINE}"),
                };
                format!(
                    "DXF profile '{name}' has a line or an outline on layer '{layer}' that is not closed: {} \
                     The cut would go along the line, into the part. Close the gap in the drawing.{way_out}",
                    self.gap(data, *chain, *left_out),
                )
            }
        }
    }
}

/// Whether the drawing is one open run and nothing else.
fn alone(data: &SketchData) -> bool {
    let chains = data.chains();
    chains.open.len() == 1 && chains.closed.is_empty() && chains.rejected.is_empty()
}

/// What stands at the place of lost geometry.
fn why(error: &ChainError) -> String {
    match error {
        ChainError::Branch { degree, .. } => format!("{degree} curve ends meet, and an outline cannot branch"),
        ChainError::SelfCrossing { .. } => "the outline crosses or touches itself".to_owned(),
        ChainError::ZeroArea => "the outline encloses no area".to_owned(),
        ChainError::DegenerateSegment { .. } => "all the pieces are shorter than the join tolerance".to_owned(),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    //! The stamp entry of an unsure side. A cache that was made before the entry has none, so an
    //! operation that reads no unsure side must get none, or its good program reads Stale.
    use super::*;
    use crate::commands::{Command, DxfOptions, ImportDxf, SetStock};
    use crate::operation::{seed_params, GeoSel, OpType};
    use crate::schema::Location;
    use crate::stock::StockShape;

    fn has_unsure_side(world: &World, src: &SrcRef, params: &OpParams) -> bool {
        unsure_sides(world, src, params).outline
    }

    #[test]
    fn a_stated_side_has_no_entry_for_an_unsure_side() {
        let world = crate::world::new_world();
        SetStock::new(&world, StockShape::Box { dx: 200.0, dy: 200.0, dz: 10.0 }, Location::default()).expect("stock").apply(&world);
        // A ring that is open at the top, and a hole in it.
        let dxf = b"0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nARC\n8\nouter\n10\n50\n20\n50\n40\n40\n50\n100\n51\n80\n\
                    0\nCIRCLE\n8\nholes\n10\n50\n20\n50\n40\n10\n0\nENDSEC\n0\nEOF\n";
        ImportDxf::from_bytes(&world, None, "ring.dxf", dxf, &DxfOptions::default()).expect("dxf").apply(&world);
        let (_, sketch) = crate::sketch::find(&world, "ring").expect("the profile");
        let id = sketch.data.chains().closed[0].id;
        let src = SrcRef::Selection(vec![GeoSel { entity: "ring".into(), feature: FeatureSel::SketchLayer("holes".into()) }]);
        let row = |side| vec![ChainOverride { entity: "ring".into(), chain: id, side, reverse: false }];
        let contour = |rows: Vec<ChainOverride>| {
            let mut params = seed_params(OpType::Contour.ordinal());
            if let OpParams::Contour { chain_overrides, .. } = &mut params {
                *chain_overrides = rows;
            }
            params
        };
        for rows in [Vec::new(), row(None)] {
            assert!(has_unsure_side(&world, &src, &contour(rows)), "the hole reads its Auto side");
        }
        let stated = contour(row(Some(ChainSide::Inside)));
        assert!(!has_unsure_side(&world, &src, &stated));
        let digest = |params: &OpParams| {
            let mut h = DefaultHasher::new();
            stamp_salt(&world, &src, params, &mut h);
            h.finish()
        };
        assert_eq!(digest(&stated), DefaultHasher::new().finish(), "no entry at all");
        // #9675: a laser reads the side of a picked ring, and refuses it. Its old program must read Stale.
        let laser = seed_params(OpType::LaserProfile.ordinal());
        assert!(has_unsure_side(&world, &src, &laser), "the picked hole of a laser cut");
        assert_ne!(digest(&laser), DefaultHasher::new().finish());
        assert!(!has_unsure_side(&world, &SrcRef::Entity("ring".into()), &laser), "a whole drawing has no picked ring");
        // The ring in the open contour is still unsure when that contour is picked as a run.
        let run = GeoSel { entity: "ring".into(), feature: FeatureSel::SketchChain(sketch.data.chains().open[0].id) };
        let SrcRef::Selection(holes) = &src else { unreachable!() };
        assert!(has_unsure_side(&world, &SrcRef::Selection(vec![holes[0].clone(), run]), &laser));
    }
}
