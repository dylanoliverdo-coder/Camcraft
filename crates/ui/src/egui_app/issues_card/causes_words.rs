//! The words of the findings of an operation (flow design 2.7): one sentence
//! in shop words for each finding in one exhaustive match, the way out of each,
//! and how a length is rounded in a sentence (a maximum never up, a minimum
//! never down). Split from `causes.rs`, which groups them.
//! Provenance: our own words over our own verify laws; no HSMWorks material.

use std::borrow::Cow;

use camcraft_app::model;
use camcraft_app::units::{self, Unit};
use camcraft_app::verify::{self, EnvelopeOver, FallbackCause, FixturePart, Warning};
use camcraft_app::world::{Entity, World};

use super::{CLEARANCE_FIELD, STEPDOWN_FIELD, TOOL_FIELD};

/// How one finding is told.
pub(super) struct Said {
    pub(super) kind: &'static str,
    /// How bad it is beside another finding of its cause.
    pub(super) weight: f64,
    /// The part of the cause that asks for a fix of its own (the hole that a
    /// drill is too small for): findings that differ in it are two causes.
    pub(super) apart: String,
    pub(super) sentence: String,
    pub(super) remedy: Cow<'static, str>,
    pub(super) field: Option<&'static str>,
}

pub(super) fn say(kind: &'static str, sentence: impl Into<String>, remedy: impl Into<Cow<'static, str>>, field: Option<&'static str>) -> Said {
    Said { kind, weight: 0.0, apart: String::new(), sentence: sentence.into(), remedy: remedy.into(), field }
}

impl Said {
    pub(super) fn weighs(self, weight: f64) -> Self {
        Self { weight, ..self }
    }
}

/// How a length is rounded for a sentence.
#[derive(Clone, Copy, PartialEq)]
enum Round {
    /// To the nearest digit: a fact that was measured.
    Near,
    /// Down: a number that the user is told to stay under (a maximum).
    Down,
    /// Up: a number that the user is told to stay over (a minimum).
    Up,
}

/// "15 mm", "0.25 mm", "0.590 in": a length for a sentence. A length that is
/// not zero never reads "0": it has one digit more, or says "under 0.001 mm".
pub(super) fn length(mm: f64, unit: Unit) -> String {
    length_rounded(mm, unit, Round::Near)
}

/// A maximum that the user is told to stay under: it never rounds up, in
/// millimetres and in inches ("at most 0.590 in" is 14.99 mm, not 15.01 mm).
pub(super) fn at_most(mm: f64, unit: Unit) -> String {
    length_rounded(mm, unit, Round::Down)
}

/// A minimum that the user is told to stay over: it never rounds down.
pub(super) fn at_least(mm: f64, unit: Unit) -> String {
    length_rounded(mm, unit, Round::Up)
}

fn length_rounded(mm: f64, unit: Unit, round: Round) -> String {
    let first = if unit == Unit::Millimeters { 2 } else { 1 };
    let suffix = unit.suffix();
    let digits_of = |d: usize| if unit == Unit::Millimeters { d } else { d + 2 };
    for digits in [first, first + 1] {
        let text = rounded_text(mm, unit, digits_of(digits), round);
        if mm == 0.0 || text.bytes().any(|b| (b'1'..=b'9').contains(&b)) {
            let short = if text.contains('.') { text.trim_end_matches('0').trim_end_matches('.') } else { text.as_str() };
            return format!("{short} {suffix}");
        }
    }
    // A minimum that is not zero never reads 0; a maximum under the last
    // digit has no honest short form, so it says how small it is.
    let step = units::len(0.0, unit, first + 1);
    format!("under {}1 {suffix}", step.strip_suffix('0').unwrap_or("0.00"))
}

/// `mm` in `unit` with `places` decimals, rounded in the direction `round`
/// (a tiny allowance keeps a number that is exact in the other unit exact).
fn rounded_text(mm: f64, unit: Unit, places: usize, round: Round) -> String {
    let shown = if unit == Unit::Millimeters { mm } else { mm / units::MM_PER_INCH };
    let scale = 10f64.powi(i32::try_from(places).unwrap_or(3));
    let scaled = shown * scale;
    let whole = match round {
        Round::Near => scaled.round(),
        Round::Down => (scaled + 1e-7).floor(),
        Round::Up => (scaled - 1e-7).ceil(),
    };
    format!("{:.places$}", whole / scale)
}

/// An angle in degrees with one decimal, rounded as `round` says.
fn degrees(deg: f64, round: Round) -> String {
    let scaled = deg * 10.0;
    let whole = match round {
        Round::Near => scaled.round(),
        Round::Down => (scaled + 1e-7).floor(),
        Round::Up => (scaled - 1e-7).ceil(),
    };
    format!("{}", whole / 10.0)
}

/// The numbers of a finding for its sentence: "up to 2.5 mm" where the cause
/// has findings with other numbers.
pub(super) fn upto(mm: f64, unit: Unit, more: bool) -> String {
    if more { format!("up to {}", length(mm, unit)) } else { length(mm, unit) }
}

fn part_name(part: FixturePart) -> &'static str {
    match part {
        FixturePart::Shank => "shank",
        FixturePart::Holder => "holder",
        FixturePart::Spindle => "spindle housing",
        FixturePart::Rapid => "tool, on a rapid move,",
        FixturePart::Flute => "cutter",
    }
}

const fn material(part: bool) -> &'static str {
    if part { "part" } else { "uncut stock" }
}

/// The ways out of a tool body in material where no single cause is known.
const BODY_OUT: &str = "give the tool a neck, use longer flutes, clear the stock wider first, or cut less deep";
const WIDE_OUT: &str = "give the tool a neck, or clear the stock wider first";
/// Beside the finished part no wider channel helps.
const PART_OUT: &str = "give the tool a neck, or use longer flutes";
const HOLDER_OUT: &str = "use a longer tool, or cut less deep";
/// #9729: on a rapid that turns the axis by 180 degrees or more.
const TURN_OUT: &str = "raise the clearance height: the check reads both ways round of the turn";
/// The kind of the note that the cut is deeper than the flutes. It is a normal
/// way to work (owner, 21 Dec): never a cause, never the lead of a row.
pub(super) const FLUTES: &str = "flute short";
/// The kinds of a tool body in material: beside one the depth and the flutes
/// are a useful fact.
pub(super) const BODY: [&str; 4] = ["shank", "enclosure", "sweep", "holder"];
pub(super) const CLEARANCE: Option<&str> = Some(CLEARANCE_FIELD);

/// The tool of the operation as the sentences name it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Named {
    pub(crate) tool: String,
    /// The depth that the shank covers: the flutes and the shank. A holder
    /// above it cannot be the contact in a cut that is not deeper. `None`: no
    /// holder body, or none whose place is known here.
    pub(crate) holder_from: Option<f64>,
    pub(crate) flutes: f64,
    /// The shank is wider than the cutter.
    pub(crate) wide: bool,
    /// The stepdown of the operation, where its page has the field.
    pub(crate) stepdown: Option<f64>,
}

impl Named {
    /// The tool of the operation `e`.
    pub(crate) fn of(w: &World, e: &Entity) -> Self {
        let tool = crate::egui_app::issues_card::refusal_field::tool_of(w, e);
        let entity = model::find_by_name(w, &tool);
        let def = entity.as_ref().and_then(|t| model::tool_of(w, t));
        // An assembly states where its bodies stand in its own way.
        let assembly = entity.is_some_and(|t| model::tool_attachment_of(w, &t).is_some());
        let holder = def.as_ref().filter(|t| t.holder_d > 0.0 && t.holder_len > 0.0).map(|t| t.flute_len + t.shank_len);
        let stepdown = crate::egui_app::issues_card::refusal_field::field_of(w, e, STEPDOWN_FIELD)
            .and_then(|_| model::operation_of(w, e))
            .and_then(|op| camcraft_app::operation::stepdown_of(&op.params));
        Self {
            tool,
            holder_from: if assembly { Some(0.0) } else { holder },
            flutes: def.as_ref().map_or(0.0, |t| t.flute_len),
            wide: def.is_some_and(|t| t.shank_d > t.diameter + 1e-6),
            stepdown,
        }
    }

    /// The ways out of a shank in material and the field that has the first
    /// one, by its cause (measured, 21 Dec: a step deeper than the flutes is
    /// refused with any shank; a wider shank also with small steps). `depth`:
    /// how deep the path cuts, where that is deeper than the flutes.
    pub(super) fn ways_out(&self, part: bool, depth: Option<f64>, u: Unit) -> (Cow<'static, str>, &'static str) {
        let deep_step = depth.is_some() && self.flutes > 0.0 && self.stepdown.is_some_and(|s| s > self.flutes + 1e-6);
        if deep_step {
            let steps = format!("take steps of at most {}, or use longer flutes", at_most(self.flutes, u));
            let then = if self.wide { format!("; then {}", if part { PART_OUT } else { WIDE_OUT }) } else { String::new() };
            return (Cow::Owned(steps + &then), STEPDOWN_FIELD);
        }
        let words = if self.wide {
            if part { PART_OUT } else { WIDE_OUT }
        } else if self.holder_from.zip(depth).is_some_and(|(from, d)| d > from) {
            HOLDER_OUT
        } else if part {
            PART_OUT
        } else {
            BODY_OUT
        };
        (Cow::Borrowed(words), TOOL_FIELD)
    }

    /// The shank law judges the holder too, and its finding does not say which
    /// of the two met the material: name both unless the holder is out of the
    /// cut, which is `depth` deep at most.
    pub(super) fn body(&self, depth: Option<f64>) -> String {
        let both = self.holder_from.is_some_and(|from| depth.is_none_or(|d| d > from));
        format!("the shank{} of {}", if both { " or the holder" } else { "" }, self.tool)
    }
}

const fn into(part: bool) -> &'static str {
    if part { "the part" } else { "uncut stock" }
}

/// The words of a tool body in stock on a rapid that a machine can turn either way round
/// (#9729): a cause of its own, because its way out is the clearance and not the tool.
pub(super) fn said_on_a_turn(tool: &Named) -> Said {
    let said = say("shank stock", format!("{} goes into uncut stock on a half turn or more", tool.body(None)), TURN_OUT, CLEARANCE);
    Said { apart: "turn".to_owned(), ..said }
}

/// The words of one finding. `more`: other findings of the same cause have
/// smaller numbers. Exhaustive on purpose: a new finding does not
/// compile until it says its cause in shop words.
pub(super) fn said(w: &Warning, tool: &Named, depth: Option<f64>, u: Unit, more: bool) -> Said {
    let tool_field = Some(TOOL_FIELD);
    match w {
        Warning::Crossing { .. } => say("crossing", "the path crosses itself at one depth", "", None),
        // #5566: advisory - the checks run with the real groove tool.
        Warning::GrooveThreadPattern { .. } => say("groove thread", "the thread is cut with a groove tool, not a thread insert", "", None),
        Warning::Gouge { .. } => say("gouge", "the tool cuts into the finished part", "", None),
        Warning::StockChamferGouge { .. } => say("chamfer", "the chamfer cuts into the part", "take the part as the source, not the stock", None),
        Warning::StockDeburrGouge { .. } => say("deburr", "the deburr cut goes into the part", "take the part as the source, not the stock", None),
        Warning::ThreadBreakThroughGouge { .. } => say(
            "break-through",
            "the through-hole break-through cuts into a feature below the exit",
            "set Break-through to 0, or mark the hole blind",
            None,
        ),
        Warning::ShankHit { part, .. } => {
            let (remedy, field) = tool.ways_out(*part, depth, u);
            say(if *part { "shank part" } else { "shank stock" }, format!("{} goes into {}", tool.body(depth), into(*part)), remedy, Some(field))
        }
        Warning::ShankEnclosure { part, .. } => say(
            if *part { "enclosure part" } else { "enclosure stock" },
            format!("the shank can touch the {}, and the check could not tell", material(*part)),
            "",
            None,
        ),
        Warning::SweepHit { part, .. } => say(
            if *part { "sweep part" } else { "sweep stock" },
            format!("the shank goes through the {} while the tool axis turns", material(*part)),
            "",
            None,
        ),
        Warning::HolderHit { part, .. } => say(
            if *part { "holder part" } else { "holder stock" },
            format!("the holder touches the {}", material(*part)),
            "use a longer or a slimmer holder",
            tool_field,
        ),
        Warning::RapidInStock { .. } => say("rapid stock", "a rapid move goes through the stock", "raise the clearance or the retract height", CLEARANCE),
        Warning::RapidInPart { .. } => say("rapid part", "the tool meets the part on a rapid move", "raise the clearance or the retract height", CLEARANCE),
        Warning::RapidNotJudged { .. } => say("rapid unjudged", "a rapid move was not checked", "", None),
        Warning::FirstTraverseLow { fixture, height_mm, top_mm, tilted, lathe, .. } => {
            let what = if *fixture { "fixture" } else { "stock" };
            // #9272: on the top, the same height again is no remedy.
            let on = verify::is_on_top(*height_mm, *top_mm);
            let (place, clear) = if on { ("on", *top_mm + verify::STEP_OVER_TOP) } else { ("under", *top_mm) };
            if *lathe {
                // A cause of its own: its remedy is the R plane, not the clearance.
                say(
                    if *fixture { "first r fixture" } else { "first r stock" },
                    format!("the first rapid goes straight to X0 with Z at {}, {place} the {what} top at {}", length(*height_mm, u), length(*top_mm, u)),
                    format!("raise the R plane to {} or over", at_least(clear, u)),
                    None,
                )
            } else {
                let along = if *tilted { " (along the tool axis)" } else { "" };
                say(
                    if *fixture { "first fixture" } else { "first stock" },
                    format!("the first rapid comes in at {}, {place} the {what} top at {}{along}", length(*height_mm, u), length(*top_mm, u)),
                    format!("raise the clearance height to {} or over", at_least(clear, u)),
                    CLEARANCE,
                )
            }
        }
        Warning::FirstTraverseUnderTable { height_mm, limit_mm, .. } => say(
            "first table",
            format!("the first rapid can go under the table: clearance plane at {}", length(*height_mm, u)),
            format!("lower the clearance plane to {} or under", at_most(*limit_mm, u)),
            CLEARANCE,
        ),
        Warning::HeadTurnHit { fixture, clear_mm, .. } => say(
            if *fixture { "head turn fixture" } else { "head turn stock" },
            format!("the first rapid turns the head, and the tool can go through the {}", if *fixture { "fixture" } else { "stock" }),
            clear_mm.map_or_else(|| "use a different setup or tool".into(), |z| format!("raise the clearance height to {}", at_least(z, u))),
            CLEARANCE,
        ),
        Warning::NoseInStock { short_mm, near, .. } => super::way_up::nose(*near, at_least(short_mm.max(0.1), u), tool_field).weighs(*short_mm),
        Warning::TiltedRetract { what, tilt_deg, raise_clears, .. } => super::way_up::said(*what, *tilt_deg, *raise_clears),
        Warning::FixtureHit { fixture_part, .. } => say(
            match fixture_part {
                FixturePart::Shank => "fixture shank",
                FixturePart::Holder => "fixture holder",
                FixturePart::Spindle => "fixture spindle",
                FixturePart::Rapid => "fixture rapid",
                FixturePart::Flute => "fixture flute",
            },
            format!("the {} strikes a fixture", part_name(*fixture_part)),
            "move the fixture, or change the path",
            None,
        ),
        Warning::AvoidHit { .. } => say("avoid", "the tool comes too close to a face that must not be touched", "", None),
        Warning::NonFinite { .. } => say("non finite", "a move has no valid position", "", None),
        Warning::Envelope { rest_mm, over: Some(EnvelopeOver::Rest { .. }), .. } => {
            say("envelope rest", format!("the finish leaves {} of material", upto(*rest_mm, u, more)), "", None).weighs(*rest_mm)
        }
        Warning::Envelope { gouge_mm, rest_mm, .. } => say(
            "envelope",
            match (*gouge_mm > 0.0, *rest_mm > 0.0) {
                (true, false) => format!("the finish misses the model: {} too deep", upto(*gouge_mm, u, more)),
                (false, true) => format!("the finish misses the model: {} left", upto(*rest_mm, u, more)),
                _ => format!("the finish misses the model: {} too deep, {} left", upto(*gouge_mm, u, more), upto(*rest_mm, u, more)),
            },
            "",
            None,
        )
        .weighs(*gouge_mm),
        Warning::EnvelopeUnjudged { .. } => say("envelope unjudged", "the finish could not be checked against the model", "", None),
        Warning::SectionUnjudged { .. } => say("section unjudged", "the model could not be cut at one depth, so the path was not checked", "", None),
        Warning::RestUnjudged { .. } => say("rest unjudged", "the material left by the finish could not be measured", "", None),
        Warning::RestUnformed { mm, .. } => say(
            "rest unformed",
            format!("a corner is tighter than the cutter, and keeps {} of material", upto(*mm, u, more)),
            "use a smaller tool",
            tool_field,
        )
        .weighs(*mm),
        Warning::CenterCutPlunge { .. } => say(
            "centre cut",
            "a tool that does not cut at its centre plunges into the stock",
            "use a centre-cutting tool, or a pre-drilled hole",
            tool_field,
        ),
        Warning::UndercutLift { .. } => say("undercut", "the undercut cutter moves up or down inside the material", "it must go in and out sideways", None),
        Warning::ProbeReach { .. } => say("probe reach", "the probe cannot reach a wall of the bore", "", None),
        Warning::ProbeSearch { mm, limit_mm, .. } => say(
            "probe search",
            format!("the probe can travel {} past the touch; keep it to {}", upto(*mm, u, more), at_most(*limit_mm, u)),
            "set a smaller probe distance on the page",
            None,
        )
        .weighs(*mm),
        Warning::BeyondReach { mm, .. } => {
            say("beyond reach", format!("the finish leaves {} that no upright pose reaches", upto(*mm, u, more)), "cut it from another setup", None).weighs(*mm)
        }
        Warning::Scallop { mm, .. } => say("scallop", format!("the finish leaves ridges of {}", upto(*mm, u, more)), "use a smaller stepover", None).weighs(*mm),
        Warning::SinkerFinishOrder { .. } => say("sinker order", "the finish electrode is no larger than the rough one", "", None),
        // Each size of hole needs a drill of its own, so each is a cause.
        Warning::DrillUndersize { hole_mm, drill_mm, .. } => {
            let sentence = format!("a {} hole is drilled with a {} drill", length(*hole_mm, u), length(*drill_mm, u));
            let said = say("drill undersize", sentence, "use a larger drill, or bore or ream it after", tool_field);
            // Two holes that print alike in inches are still two causes.
            Said { apart: format!("{hole_mm:.4}/{drill_mm:.4}"), ..said }.weighs(hole_mm - drill_mm)
        }
        Warning::StrategyFallback { cause: FallbackCause::Adaptive, .. } => {
            say("fallback adaptive", "Adaptive did not fit in some areas, and offset rings cut them", "", None)
        }
        Warning::StrategyFallback { cause: FallbackCause::PassStart, .. } => {
            say("fallback start", "the chosen start side did not fit in some areas, and the Auto order cut them", "", None)
        }
        Warning::FluteShort { flute_mm, depth_mm, .. } => say(
            FLUTES,
            format!("flutes {}, the cut is {} deep", at_most(*flute_mm, u), upto(*depth_mm, u, more)),
            "",
            None,
        )
        .weighs(depth_mm - flute_mm),
        Warning::PlungeTooDeep { mm, limit_mm, .. } => say(
            "plunge deep",
            format!("a plunge cuts {} in one bite, more than the stepdown of {}", upto(*mm, u, more), at_most(*limit_mm, u)),
            "cut the levels above first",
            Some(STEPDOWN_FIELD),
        )
        .weighs(mm - limit_mm),
        // #5447: advisory, the risk is the tool. The limit is a maximum, so it never rounds up.
        Warning::RampTooSteep { deg, limit_deg, .. } => say(
            "ramp steep",
            format!("a ramp goes down at {}{} degrees, over the limit of {} degrees", if more { "up to " } else { "" }, degrees(*deg, Round::Near), degrees(*limit_deg, Round::Down)),
            "use a smaller ramp or helix angle",
            None,
        )
        .weighs(deg - limit_deg),
        Warning::EntryNotRecommended { .. } => say("entry advice", "another lead in is recommended for this start side", "", None),
        Warning::EntryStandIn { .. } => say("entry stand-in", "the lead in did not fit at some starts, and another entry was used", "", None),
        Warning::StandInDive { .. } => say("entry dive", "the lead in did not fit at some levels, and the tool plunges there", "", None),
        Warning::PlungeNotJudged { .. } => say("plunge unjudged", "a feed down into stock was not judged", "", None),
        Warning::PlungeIntoStock { .. } => say("plunge stock", "the tool plunges into uncut stock where a pass starts", "", None),
        Warning::EngagementExceeded { .. } => say("engagement", "a clean-up pass takes a wider cut than the limit", "reduce the optimal load", None),
        // #9123: advisory, the picked face is the user's choice.
        Warning::CarvesRoundRecess { .. } => {
            say("carve round", "the V-Carve goes round a shape that is lower than the picked face", "pick the edges of the shape to carve it", None)
        }
        Warning::RestMaterialLeft { .. } => say("rest left", "some rest material is left for a finishing pass", "", None),
    }
}
