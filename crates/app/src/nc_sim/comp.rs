//! The cutter radii of a simulated `G41`/`G42` program (#4784): the caller's stated D reading
//! ([`NcSimOptions::comp`]) and the radii of the tools the run can map. Provenance: RS-274/NGC
//! (NISTIR 6556 §3.5.16) compensation; CamCraft's own decision
//! (`docs/decisions/4784-stated-d-reading.md`). With no stated reading no radius is filled,
//! and a compensated program is refused by name.

use flecs_ecs::prelude::World;

use camcraft_gcode::{CutterRadii, DReading, GcodeError, ParseOptions, ParsedProgram};

use super::{map_tools, NcSimError, NcSimOptions};

/// The words of the refusal when a compensated program has no stated D reading.
pub const NO_READING: &str = "no D reading is stated - set NcSimOptions::comp to DReading::Radius (the D register holds the cutter radius) or DReading::Wear (the program is the cutter-centre path)";

/// `(T number, cutting radius mm)` of each tool number the run can map: the explicit map, the
/// document's numbered tools and the numbered library rows. A number that does not map, or
/// whose tool states no cutting radius, gets no entry (its radius stays unset).
fn tool_radii(world: &World, opts: &NcSimOptions) -> Result<Vec<(u32, f64)>, NcSimError> {
    let numbered = crate::tool_numbers::numbers(world).map_err(NcSimError::Refused)?;
    let mut numbers: Vec<u32> = opts.tool_map.iter().map(|(n, _)| *n).collect();
    numbers.extend(numbered.iter().map(|(_, n)| *n));
    numbers.extend(opts.library.iter().filter_map(|r| r.number));
    numbers.sort_unstable();
    numbers.dedup();
    let map = map_tools(world, &numbers, opts).map_err(NcSimError::Refused)?;
    Ok(map
        .tools
        .iter()
        .filter_map(|t| crate::operation::tool_law::cutting_radius(&t.tool).ok().map(|r| (t.number, r)))
        .collect())
}

/// Parse `text` with the radii of the stated D reading.
///
/// # Errors
/// The parser's refusal (naming the missing reading for a compensated program with none), a
/// reading stated together with caller radii, and a `D` word of a tool other than the cutting one.
pub(super) fn parse(world: &World, text: &str, parse: &ParseOptions, opts: &NcSimOptions) -> Result<ParsedProgram, NcSimError> {
    let as_parse = |e: GcodeError| NcSimError::Parse(e.to_string());
    let Some(reading) = opts.comp else {
        return camcraft_gcode::parse_with(text, parse).map_err(|e| match e {
            GcodeError::CutterComp { .. } if parse.cutter_radii == CutterRadii::default() => NcSimError::Parse(format!("{e} ({NO_READING})")),
            e => as_parse(e),
        });
    };
    if parse.cutter_radii != CutterRadii::default() {
        return Err(NcSimError::Refused(
            "the D reading is stated and the parse options carry cutter radii too - state one source of the radii".into(),
        ));
    }
    let tools = tool_radii(world, opts)?;
    let options = ParseOptions { cutter_radii: reading.radii(&tools), ..parse.clone() };
    let program = camcraft_gcode::parse_with(text, &options).map_err(as_parse)?;
    if reading == DReading::Radius {
        camcraft_gcode::check_span_tools(&program, &tools).map_err(as_parse)?;
    }
    Ok(program)
}
