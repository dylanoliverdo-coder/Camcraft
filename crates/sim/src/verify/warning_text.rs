//! Wording of a [`super::warning::Warning`]. Provenance: our own names for the verify laws.

use super::types::{FallbackCause, FixturePart};
use super::warning::{EnvelopeUnjudgedWhy, Warning};

impl core::fmt::Display for Warning {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Warning::Crossing { moves } => write!(
                f,
                "feed moves {} and {} cross in XY at shared depth",
                moves[0], moves[1]
            ),
            Warning::Gouge { at } => {
                write!(f, "move {at} cuts past the finish surface")
            }
            Warning::StockChamferGouge { at } => {
                write!(
                    f,
                    "move {at} cuts past the finish surface (stock-source chamfer breaks into a part; chamfer with the part as source)"
                )
            }
            Warning::StockDeburrGouge { at } => {
                write!(f, "move {at} cuts past the finish surface (stock-source deburr breaks into a part; use the part as source)")
            }
            Warning::HolderHit { at, part, short_mm } => write!(
                f,
                "holder body at move {at} rubs the {} - {short_mm:.3} mm short of clearance",
                if *part { "part" } else { "uncut stock" }
            ),
            Warning::ShankHit { at, part } => write!(
                f,
                "shank/holder at move {at} collides with the {}",
                if *part { "part or an island" } else { "uncut stock" }
            ),
            Warning::ShankEnclosure { at, part, over_mm } => write!(
                f,
                "shank/holder at move {at} may meet the {} - an enclosure reading, up to {over_mm:.3} mm past the cylinder",
                if *part { "part or an island" } else { "uncut stock" }
            ),
            Warning::SweepHit { at, part } => write!(
                f,
                "shank swept through the {} mid-turn at move {at}",
                if *part { "part or an island" } else { "uncut stock" }
            ),
            Warning::RapidInStock { at } => {
                write!(f, "rapid move {at} travels through stock (below the clearance plane, or at it below the stock top)")
            }
            Warning::RapidNotJudged { at } => {
                write!(f, "rapid move {at} was not judged (station budget spent)")
            }
            Warning::RapidInPart { at } => {
                write!(f, "tool meets the part on rapid move {at}")
            }
            Warning::FirstTraverseLow { at, height_mm, top_mm, fixture, tilted: false } => write!(
                f,
                "the first rapid (move {at}) comes from an unknown X/Y at the clearance height Z{height_mm:.3}, under the {} \
                 top at Z{top_mm:.3} - raise the clearance height above Z{top_mm:.3}",
                if *fixture { "fixture" } else { "stock" }
            ),
            // #2991: a 3+2 plane measures its heights along the tilted
            // tool axis, so a Z value would not be one the user can find.
            // The raise is the same in each frame.
            Warning::FirstTraverseLow { at, height_mm, top_mm, fixture, tilted: true } => write!(
                f,
                "the first rapid (move {at}) comes from an unknown position at the clearance height {height_mm:.3} \
                 mm, under the {} top at {top_mm:.3} mm (both measured along the tilted tool axis) - raise the clearance height by at least {:.3} mm",
                if *fixture { "fixture" } else { "stock" },
                top_mm - height_mm
            ),
            // #3148: the axis is always tilted here, so the heights are
            // the user's values along it, never a Z value.
            Warning::FirstTraverseUnderTable { at, height_mm, limit_mm } => write!(
                f,
                "the first rapid (move {at}) runs from the tool-change height along a tool axis that points down toward the \
                 machine table; to the clearance plane at {height_mm:.3} mm it can go under the table top - lower the \
                 clearance plane to {limit_mm:.3} mm or under it (both measured along the tilted tool axis)"
            ),
            Warning::FixtureHit { at, fixture_part } => write!(
                f,
                "{} at move {at} strikes a fixture",
                match fixture_part {
                    FixturePart::Shank => "shank",
                    FixturePart::Holder => "holder",
                    FixturePart::Spindle => "spindle housing",
                    FixturePart::Rapid => "rapid",
                    FixturePart::Flute => "flute",
                }
            ),
            Warning::NonFinite { at } => write!(f, "move {at} has a non-finite coordinate or tool axis"),
            Warning::Envelope {
                at,
                gouge_mm,
                rest_mm,
            } => write!(
                f,
                "finish envelope near move {at}: {gouge_mm:.4} mm gouge, {rest_mm:.4} mm rest"
            ),
            Warning::EnvelopeUnjudged { at, why } => write!(
                f,
                "finish envelope NOT JUDGED from move {at}: {} - gouge and rest are unknown",
                match why {
                    EnvelopeUnjudgedWhy::NoModel => "no model to measure against",
                    EnvelopeUnjudgedWhy::NoTolerance => "the operation states no finish tolerance",
                    EnvelopeUnjudgedWhy::ScanRefused => "the envelope scan refused (a model too dense for its budget, or a non-finite input)",
                    EnvelopeUnjudgedWhy::Unjudgeable => "a move or cutter shape that the law cannot measure (an arc, a tilted move)",
                }
            ),
            Warning::RestUnjudged { at, cells: 0, claims: 0 } => write!(f, "flat or bull-nose rest unmeasured from move {at}"),
            Warning::RestUnjudged { at, cells, claims } => write!(
                f,
                "finish envelope from move {at}: hidden rest NOT JUDGED - the scan's budget ran out ({cells} cells, {claims} plane claims); material under an overhang may stand unreported"
            ),
            Warning::RestUnformed { at, mm } => write!(
                f,
                "{mm:.3} mm left near move {at} where the flat or bull-nose cannot form the model (a corner tighter than the cutter)"
            ),
            Warning::Scallop { at, mm, gate_mm } => write!(
                f,
                "scallop {mm:.3} mm over the {gate_mm:.3} mm tolerance at move {at} (surface quality - the post is not held)"
            ),
            Warning::ProbeSearch { at, mm, limit_mm } => write!(
                f,
                "probe distance {mm:.3} mm at move {at}: the search may run that far past the expected contact, beyond the {limit_mm:.3} mm a stylus is trusted to overtravel (the post is not held)"
            ),
            Warning::SinkerFinishOrder { at, finish_mm, rough_mm } => write!(
                f,
                "sinker finish at move {at}: its electrode's undersize {finish_mm:.3} mm per side is not smaller than the rough's {rough_mm:.3} mm - the finish electrode is no larger than the rough and takes nothing off its walls (the post is not held)"
            ),
            Warning::UndercutLift { at } => write!(
                f,
                "move {at} moves the undercut cutter in Z with material in or over its head (it must enter and leave sideways, clear of the stock)"
            ),
            Warning::AvoidHit { at, item, part, short_mm } => write!(
                f,
                "{} at move {at} violates protected 'Do not touch' item #{item} ({short_mm:.3} mm short of clearance)",
                match part {
                    FixturePart::Shank => "shank",
                    FixturePart::Holder => "holder",
                    FixturePart::Spindle => "spindle housing",
                    FixturePart::Rapid => "rapid",
                    FixturePart::Flute => "flute",
                }
            ),
            Warning::DrillUndersize { at, hole_mm, drill_mm } => write!(
                f,
                "undersize hole at move {at}: the hole is {hole_mm:.3} mm, and the {drill_mm:.3} mm drill makes it {drill_mm:.3} mm - use a {hole_mm:.3} mm drill, or follow with a Bore or a reamer (the post is not held: a pilot drill is a valid plan)"
            ),
            Warning::StrategyFallback { at, areas, cause: FallbackCause::Adaptive } => write!(
                f,
                "Adaptive fell back to Offset rings on {areas} area{} from move {at}: the notes name each one and why (the post is not held: the rings are verified)",
                if *areas == 1 { "" } else { "s" }
            ),
            Warning::StrategyFallback { at, areas, cause: FallbackCause::PassStart } => write!(
                f,
                "Pass starts at: the selected start side would leave material uncut in {areas} area{}, so the Auto order was used there instead, from move {at}: the notes name each one (the post is not held: the cut is verified)",
                if *areas == 1 { "" } else { "s" }
            ),
            Warning::FluteShort { at, flute_mm, depth_mm } => write!(
                f,
                "the tool's flute length is {flute_mm:.3} mm, but the cut goes {depth_mm:.3} mm below the stock top from move {at}: \
                 above the flutes, the shank or the holder goes into the cut; the findings after this one name the moves where \
                 it meets material - use a tool with a longer flute, or cut less deep (this finding alone does not hold the post)"
            ),
            Warning::PlungeTooDeep { at, mm, limit_mm } => write!(
                f,
                "feed plunge at move {at} reaches {mm:.3} mm below the floor that no level above cut, deeper than one \
                 stepdown ({limit_mm:.3} mm) - cut the levels above first, or plunge in pecks of one stepdown (the post is \
                 not held: the risk is the tool load)"
            ),
            Warning::EntryNotRecommended { at, entry, inside } => write!(
                f,
                "{}, from move {at} (the post is not held: the cut is verified)",
                super::entry_advice(*entry, *inside)
            ),
            Warning::EntryStandIn { at, entries } => f.write_str(&super::entry_advice::stand_in(*at, *entries)),
            Warning::StandInDive { at, dives } => f.write_str(&super::entry_advice::stand_in_dive(*at, *dives)),
            Warning::CenterCutPlunge { at } => write!(
                f,
                "move {at}: a tool that is not centre-cutting plunges into stock that the cuts before it left standing - \
                 use a ramp or helix entry, or a centre-cutting tool"
            ),
            Warning::PlungeIntoStock { at } => write!(
                f,
                "Pass starts at: the selected Plunge entry plunges into uncut stock where a pass starts in material, \
                 from move {at}: Arc is recommended, because it enters from the air outside the stock where it fits \
                 (the post is not held: the cut is verified)"
            ),
            Warning::EngagementExceeded { at, measured_deg, limit_deg } => write!(
                f,
                "clean-up engagement measured {measured_deg:.1} deg from move {at}, above the {limit_deg:.1} deg limit - \
                 reduce optimal load or increase the engagement limit (the post is not held: the risk is the tool load)"
            ),
            Warning::RestMaterialLeft { at, area_mm2 } => write!(
                f,
                "rest Adaptive leaves {area_mm2:.2} mm2 of rest material near move {at} where no pass holds the optimal \
                 load: a finishing pass takes it (the post is not held)"
            ),
        }
    }
}
