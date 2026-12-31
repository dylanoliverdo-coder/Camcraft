//! Which depth-aware law each 2D kind's path answers to beyond its flat
//! region (the silent-gouge fix, Prime Directive), split out of
//! `generate.rs` (#6509 review, the 400-line law).
//!
//! Provenance: our own design notes (#1595, #1603, #1607, #6509); no
//! vendor material consulted.

use super::*;

/// Which depth-aware law a 2D kind's path answers to beyond its flat
/// region (the silent-gouge fix, Prime Directive).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::operation) enum DepthLaw {
    /// Nothing beyond the kind's own laws: the 3D kinds (they pass the
    /// model already), stock sources, and the kinds whose source IS the
    /// material they remove or whose cut enters the part by design
    /// with a depth that is derived, not typed (2D Chamfer).
    None,
    /// The keep law (#1603, `keep_law`): the pocket family on a whole
    /// model. The part's sections are islands the rings stand outside
    /// of, so tangency to them is the promise and the section laws
    /// have nothing to add - but an area offset or extension can move
    /// the boundary into the part. The solid law alone, nothing
    /// excused: a stack entering the part anywhere is a gouge.
    Keep,
    /// The mark law (Engrave, Trace; #1595, `mark_law`): the cut enters
    /// the part by design, so tangency and the sections stand down -
    /// but only as a mark. The solid law runs against the part lowered
    /// by the mark budget (the lesser of Top - Bottom and the cutter
    /// radius): a cutter standing deeper than that under the part's
    /// surface, or in a wall beside the line, is a gouge.
    Mark,
    /// The full model law: the gouge tangency and containment checked
    /// against the part's section at every move's deepest plane, and
    /// the reach laws reading those sections as islands - plus the
    /// solid law (b2): the tool stack swept along every move against
    /// the part's solid, which no plane section can stand in for.
    Section,
    /// The solid law only (drill, bore, thread mill): their regions
    /// carry exact rims for the mesh's tessellated hole walls, so
    /// tangency to the facets would convict a matched tool - the solid
    /// law excuses exactly those rims, and a stack entering the part
    /// anywhere else (a plunge past or through a blind floor, a lip
    /// over the hole) is a gouge.
    Contain,
}

/// The depth law per kind and source. Only a finished-part source (see
/// `GenJob::part_solid`) can be gouged:
/// - Contour and Face trim/skim the part itself: `Section`.
/// - The pocket family cuts picked part features (`Section`). A whole-
///   model source there is cleared AROUND (#12: the part's sections are
///   islands), and the part itself is kept: `Keep` (#1603), the solid
///   law alone - an area offset or extension that carries the boundary
///   into the part gouges it. With no stock set up the model stays the
///   volume to remove, and `run_job` stands the law down (`around_part`).
///   (On a stock source the same law reads the
///   setup's parts, `keep_law::parts_in_stock`; that is not a
///   `part_solid` job and does not come through here. #1607: every kind
///   below that carries a part law takes it there too - the solid law,
///   or the mark law for Engrave and Trace.)
/// - Circular, Slot and Trochoidal slot cut geometry typed by hand into
///   their source: [`authored_law`]. `Section` whenever the source is
///   the finished part - picked (Slot #1504, Circular #1550, Trochoidal
///   slot #1593: a ring or channel typed below the picked floor gouges
///   it) or the whole model (Slot #1537, Circular #1543, Trochoidal slot
///   #1593: a circle or slot typed through the part's wall gouges what
///   the job keeps). A Stock source is not part-solid: its typed
///   geometry answers to the setup's parts instead (#1607,
///   `keep_law::parts_in_stock`).
/// - Trace and Engrave enter the part by design, as a mark: `Mark`
///   (#1595), whole model or pick - the part's surface under the
///   cutter may give way by the mark budget and no more, so the verdict
///   is the operation's own wherever the program sim cannot judge.
/// - 2D Chamfer enters the part by design (the broken edge) with a
///   depth derived from its width and angle; its mode stands the gouge
///   law down for exactly that reason. Off the stock it breaks the
///   stock's edge, not the part's: the setup's parts take the solid
///   law there (#1631, `keep_law::parts_in_stock`).
/// - Drill (Z holes), Bore, Thread: `Contain` - and off the stock the
///   same law against the setup's parts (#1631).
pub(in crate::operation) fn depth_law_of(params: &OpParams, src: &SrcRef, part_solid: bool) -> DepthLaw {
    if !part_solid {
        return DepthLaw::None;
    }
    match params {
        OpParams::Contour { .. } | OpParams::Face { .. } => DepthLaw::Section,
        // #1504 / #1537 / #1543 / #1550 / #1593: a Slot, Trochoidal
        // slot or Circular on the finished part (picked or whole model)
        // keeps the part around it; only Stock is cut unjudged.
        OpParams::Slot { .. } | OpParams::TrochoidalSlot { .. } | OpParams::Circular { .. } => authored_law(src),
        OpParams::Pocket { .. } | OpParams::Adaptive2D { .. } | OpParams::Offset2D { .. }
            if matches!(src, SrcRef::Selection(_)) =>
        {
            DepthLaw::Section
        }
        // #1603: a whole model is kept, whatever the area controls say.
        OpParams::Pocket { .. } | OpParams::Adaptive2D { .. } | OpParams::Offset2D { .. } => DepthLaw::Keep,
        OpParams::Drill { cross, .. } if cross.is_empty() => DepthLaw::Contain,
        OpParams::Bore { .. } | OpParams::Thread { .. } => DepthLaw::Contain,
        // #1595: a centreline cut on the finished part is a mark.
        // #1443: the V-carve enters the part the same way.
        // #6509: an edge follow is no mark - its cut answers to the
        // part's solid, nothing excused (the keep law).
        OpParams::Trace { edge: Some(_), .. } => DepthLaw::Keep,
        OpParams::Engrave { .. } | OpParams::Trace { .. } | OpParams::VCarve { .. } => DepthLaw::Mark,
        _ => DepthLaw::None,
    }
}

/// The one law of the kinds that cut geometry typed by hand - Circular's
/// centre and radius, the Slot's and the Trochoidal slot's endpoints and
/// width - into a finished-part source (#1504, #1537, #1543, #1550,
/// #1593; Prime Directive). Nothing
/// about typed geometry says it stays inside the part's own hole or
/// above its own floor, so the path answers to the part's sections and
/// solid (`Section`) whether the source is the whole model or a pick:
/// a circle typed through a wall, or a ring typed below the picked
/// floor, is a blocking Gouge; a circle inside the modeled hole stays
/// clean. A Stock source is the material to remove and never reaches
/// here (`part_solid` is false, `depth_law_of`'s early return); its arm
/// reads `None` - the parts standing in that stock are kept by
/// `keep_law::parts_in_stock` instead (#1607).
pub(in crate::operation) fn authored_law(src: &SrcRef) -> DepthLaw {
    match src {
        SrcRef::Entity(_) | SrcRef::Selection(_) => DepthLaw::Section,
        SrcRef::Stock => DepthLaw::None,
    }
}
