//! Which operation kinds carry the level transitions and links (M11.2
//! C/D), and the default each kind starts from - one table the stamp,
//! the project file and the operation page all read. Provenance: our own
//! parameter model over standard CAM link strategies (`camcraft_motion`'s
//! `links.rs` names the sources); no vendor material.

use crate::links::{FeedStart, Link, Links};

use super::params::OpParams;

impl OpParams {
    /// The level transitions and links of a level-ladder kind; `None`
    /// for every kind without a level ladder to link.
    #[must_use]
    pub fn links(&self) -> Option<&Links> {
        match self {
            OpParams::Contour { links, .. }
            | OpParams::Pocket { links, .. }
            | OpParams::Adaptive2D { links, .. }
            | OpParams::Offset2D { links, .. }
            | OpParams::Circular { links, .. }
            | OpParams::Slot { links, .. }
            | OpParams::Bore { links, .. }
            | OpParams::Pocket3D { links, .. }
            | OpParams::RotaryOffset { links, .. }
            | OpParams::MultiAxisRough { links, .. } => Some(links),
            _ => None,
        }
    }

    /// [`Self::links`], for the editor.
    pub fn links_mut(&mut self) -> Option<&mut Links> {
        match self {
            OpParams::Contour { links, .. }
            | OpParams::Pocket { links, .. }
            | OpParams::Adaptive2D { links, .. }
            | OpParams::Offset2D { links, .. }
            | OpParams::Circular { links, .. }
            | OpParams::Slot { links, .. }
            | OpParams::Bore { links, .. }
            | OpParams::Pocket3D { links, .. }
            | OpParams::RotaryOffset { links, .. }
            | OpParams::MultiAxisRough { links, .. } => Some(links),
            _ => None,
        }
    }

    /// Whether this operation kind reads a stated [`FeedStart`] height.
    #[must_use]
    pub(super) fn reads_feed_start(&self) -> bool {
        matches!(self, Self::Contour { .. } | Self::Pocket { .. })
    }

    /// The by-name refusal of a stated [`FeedStart`] on a kind that does
    /// not read it (#5098), or of an invalid feed-start value.
    #[must_use]
    pub(super) fn feed_start_refusal(&self) -> Option<String> {
        let feed_start = self.links()?.approach.feed_start;
        if feed_start != FeedStart::Auto && !self.reads_feed_start() {
            return Some(format!(
                "{}: only 2D Contour and 2D Pocket read the feed-start height - set it to Auto for this operation",
                self.kind().info().label
            ));
        }
        feed_start.validate().err().map(str::to_owned)
    }

    /// Named link and approach refusals used by the command and load doors.
    #[must_use]
    pub(super) fn link_param_refusal(&self) -> Option<String> {
        let links = self.links()?;
        links.approach.approach_distance_refusal()
            .map(str::to_owned)
            .or_else(|| self.feed_start_refusal())
            .or_else(|| match links.level {
                Link::Auto => links.validate().err().map(str::to_owned),
                _ => None,
            })
    }

    /// The load door (#5098): a file saved before the door refused it can
    /// hold a stated [`FeedStart`] on a kind that does not read it. Read
    /// it as `Auto` (generation already did); `true` when it changed.
    pub(crate) fn read_unread_feed_start_as_auto(&mut self) -> bool {
        let reads = self.reads_feed_start();
        match self.links_mut() {
            Some(l) if !reads && l.approach.feed_start != FeedStart::Auto => {
                l.approach.feed_start = FeedStart::Auto;
                true
            }
            _ => false,
        }
    }

    /// Whether the operation's `links` values and feed-start target are sane.
    #[must_use]
    pub(super) fn links_sane(&self) -> bool {
        self.links().is_none_or(|l| l.validate().is_ok() && (l.level != Link::Auto || matches!(self, Self::Contour { .. })))
            && self.feed_start_refusal().is_none()
    }

    /// Only 2D Contour and Pocket apply a stated feed start; only 2D Pocket
    /// applies an explicit vertical retract feed (#4719). Offset and
    /// Adaptive also use the pocket planner, so scope the runtime copy here
    /// for any file loaded past the command door, keeping the saved
    /// approach value intact.
    pub(in crate::operation) fn generation_links(&self) -> Links {
        let mut links = self.links().copied().unwrap_or_else(|| self.default_links());
        if !self.reads_feed_start() {
            links.approach.feed_start = FeedStart::Auto;
        }
        if !matches!(self, Self::Pocket { .. }) {
            links.approach.retract_feed = None;
        }
        // #6548: the Auto level link steps closed 2D Contour rings down in
        // place where proved, and lifts to clearance elsewhere; the
        // generators read Clearance and the flag.
        links.approach.stay_down_closed = links.level == Link::Auto && matches!(self, Self::Contour { .. });
        if links.level == Link::Auto {
            links.level = Link::Clearance;
        }
        links
    }

    /// Whether this op's depth ladder walks equal steps (#2012): the
    /// approach's flag on a kind with links; on Face, Trace, Engrave and
    /// Trochoidal Slot (#2832), which have no links object to hold it,
    /// the flag their `picks` value carries ([`super::LadderPicks`]). `false` on every other kind.
    #[must_use]
    pub fn equal_steps(&self) -> bool {
        match self {
            OpParams::Face { picks, .. }
            | OpParams::Trace { picks, .. }
            | OpParams::Engrave { picks, .. }
            | OpParams::TrochoidalSlot { picks, .. } => picks.equal_steps,
            _ => self.links().is_some_and(|l| l.approach.equal_steps),
        }
    }

    /// The stepdown this op's depth ladder walks between `top` and
    /// `bottom` (#2012): the generator's own reading of the ladder mode,
    /// so a region built at the ladder's planes meets the planes cut. A
    /// kind without the mode keeps `stepdown`.
    #[must_use]
    pub fn ladder_stepdown(&self, top: f64, bottom: f64, stepdown: f64) -> f64 {
        if self.equal_steps() { crate::machining2d::equal_stepdown(top, bottom, stepdown) } else { stepdown }
    }

    /// The links a kind posted before M11.2 - what a file without the
    /// key means and what the stamp and the file leave unwritten: the
    /// 3-D ladder's pass links have always stayed down where proved, the
    /// planar ladders' have always hopped.
    #[must_use]
    pub fn default_links(&self) -> Links {
        match self {
            OpParams::Pocket3D { .. } | OpParams::RotaryOffset { .. } | OpParams::MultiAxisRough { .. } => {
                Links::ROUGH3D
            }
            _ => Links::PLANAR,
        }
    }
}
