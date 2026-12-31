//! The plasma profile operation's stored parameters (#670): what the
//! op keeps, as heights and plain numbers - resolved into the motion
//! crate's `plasma::PlasmaParams` at generation.
//!
//! Provenance: our own parameter set over public plasma practice -
//! Hypertherm's cut-direction guidance, the LinuxCNC Plasma Primer §13
//! small-hole rule, and Tormach's public 1300PL manual / PathPilot post
//! guidelines (feed, pierce height, cut height and delay are optional:
//! blank leaves them to the controller's AutoFS).

use super::height::Height;
use super::waterjet::JetTabsOp;
use crate::path_picks::PathPicks;
use crate::plasma::{LeadPlan, PathRules};

/// Where the kerf offset is made: walked by the computer (the default -
/// the path is the torch centre), or posted as G41/G42 for the control
/// to offset (the CL then carries the part contour beside the centre
/// path, with straight engage / cancel leads longer than the kerf
/// radius - Tormach's PathPilot rule).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PlasmaComp {
    #[default]
    Computer,
    Control,
}

/// The plasma profile's parameters. Every `Option` blank is the
/// controller's decision, never a guessed number.
#[derive(Clone, Debug, PartialEq)]
pub struct PlasmaOp {
    /// The torch-off travel plane.
    pub clearance_z: Height,
    /// The plate's top: the plane the cut rides (plus the cut height,
    /// when stated).
    pub top_z: Height,
    /// The plate's bottom: with the top it states the thickness the
    /// small-hole rule reads. Nothing steps down to it - a plasma cut
    /// goes through in one pass.
    pub bottom_z: Height,
    /// The kerf width override, mm; `None` reads the torch tool's
    /// diameter (its kerf width).
    pub kerf: Option<f64>,
    pub comp: PlasmaComp,
    /// Outer contours counter-clockwise and holes clockwise - the
    /// override of the square-edge-on-the-part default, stated in the
    /// path's notes and its CL header.
    pub reversed: bool,
    /// Lead-in / lead-out length, mm (an arc in computer compensation,
    /// a straight line under G41/G42); 0 = none.
    pub lead_in: f64,
    pub lead_out: f64,
    /// Holes under this diameter (or under 1.5x the plate thickness)
    /// take the small-hole rule, mm.
    pub small_hole_dia: f64,
    /// The small-hole feed factor, (0, 1] - 0.65 by default.
    pub small_hole_feed: f64,
    /// A small hole's overburn past its start, mm; 0 = none.
    pub overburn: f64,
    /// Cut feed, mm/min; `None` = the controller's material table.
    pub feed: Option<f64>,
    /// Pierce height / cut height above the plate, mm, and the pierce
    /// delay, s; `None` = the controller decides.
    pub pierce_height: Option<f64>,
    pub cut_height: Option<f64>,
    pub pierce_delay: Option<f64>,
    /// The operation's start and exit picks (#3339).
    pub picks: PathPicks,
    /// The path rules and action points (#4583): slowdowns, THC locks
    /// and named signals. The default is none.
    pub rules: PathRules,
    /// The holding tabs (#4585): manual positions and automatic tabs by
    /// count or spacing. `None` = no tabs.
    pub tabs: Option<JetTabsOp>,
    /// The lead styles, the corner and edge starts, the lead overrides
    /// of single contours and the manual cut sequence (#4586). The
    /// default is the arc leads, the automatic start and order.
    pub leads: LeadPlan,
    /// Per-chain side and direction overrides for DXF sketch contours (#1870);
    /// empty by default so existing operations stamp identically.
    pub chain_overrides: Vec<super::sel::ChainOverride>,
    /// Corner loops at the sharp outside corners, and the overcut past
    /// the start of each closed contour, mm (#4584).
    pub finish: crate::sheet::ContourFinish,
}

impl PlasmaOp {
    /// The by-name refusal of a pick that the plasma cut does not take
    /// beside another setting (#3334): an exit pick under control
    /// compensation. The generator refuses the same pair; this is the
    /// command door's early word. `None` when the picks are taken.
    #[must_use]
    pub fn pick_refusal(&self) -> Option<String> {
        let exit = self.picks.first(crate::path_picks::PickRole::Exit)?;
        (self.comp == PlasmaComp::Control).then(|| {
            format!(
                "Plasma Profile: exit point ({:.3}, {:.3}): {}",
                exit.xy.x,
                exit.xy.y,
                crate::plasma::EXIT_WITH_CONTROL_COMP
            )
        })
    }

    /// Structural sanity (no world): every number finite and in range.
    /// The motion crate's door repeats the refusals by name at
    /// generation; this is the command door's yes / no.
    #[must_use]
    pub fn is_sane(&self) -> bool {
        let nneg = |v: f64| v.is_finite() && v >= 0.0;
        let opt = |v: Option<f64>| v.is_none_or(nneg);
        self.clearance_z.is_sane()
            && self.top_z.is_sane()
            && self.bottom_z.is_sane()
            && self.kerf.is_none_or(|k| k.is_finite() && k > 0.0)
            && nneg(self.lead_in)
            && nneg(self.lead_out)
            && nneg(self.small_hole_dia)
            && self.small_hole_feed.is_finite()
            && self.small_hole_feed > 0.0
            && self.small_hole_feed <= 1.0
            && nneg(self.overburn)
            && self.feed.is_none_or(|f| f.is_finite() && f > 0.0)
            && opt(self.pierce_height)
            && opt(self.cut_height)
            && opt(self.pierce_delay)
            && self.picks.refusal().is_none()
            && self.finish.refusal().is_none()
            && self.rules_refusal().is_none()
            && self.tabs_refusal().is_none()
            && self.leads_refusal().is_none()
            && super::sel::chain_overrides_sane(&self.chain_overrides)
    }

    /// The by-name refusal of the tabs' numbers (#4585), the same words
    /// the generator's door gives. `None` when they are sane.
    #[must_use]
    pub fn tabs_refusal(&self) -> Option<String> {
        self.tabs.as_ref().and_then(|t| t.refusal(crate::plasma::PLASMA_VOICE))
    }

    /// The by-name refusal of the lead plan's numbers (#4586), the same
    /// words the generator's door gives. `None` when they are sane.
    #[must_use]
    pub fn leads_refusal(&self) -> Option<String> {
        self.leads_refusal_with(None)
    }

    /// [`Self::leads_refusal`] with the mounted torch's diameter: the
    /// kerf when the op states none, so a G41/G42 lead override shorter
    /// than the torch's kerf radius is refused at the command (#4586).
    #[must_use]
    pub fn leads_refusal_with(&self, torch_diameter: Option<f64>) -> Option<String> {
        let kerf = self.kerf.or(torch_diameter);
        let straight_min = (self.comp == PlasmaComp::Control).then_some(kerf).flatten().map(|k| k * 0.5);
        self.leads.door(crate::plasma::PLASMA_VOICE, straight_min).err().map(|e| e.to_string())
    }

    /// The by-name refusal of the path rules' numbers (#4583), the same
    /// words the generator's door gives. `None` when they are sane.
    #[must_use]
    pub fn rules_refusal(&self) -> Option<String> {
        self.rules.door(crate::plasma::PLASMA_VOICE).err().map(|e| e.to_string())
    }
}
