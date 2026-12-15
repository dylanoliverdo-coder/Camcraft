## #4784 - The stock simulation reads G41/G42 only under a stated D reading

**Decided:** `app::nc_sim` (`NcSimOptions::comp`) and `camcraft-sim check`
(`--comp radius|wear`) fill the cutter radii of `G41`/`G42` only when the caller
states what the program's `D` register holds:

- `radius` (control compensation): `D<n>` holds the radius of `T<n>`; the
  program is the part contour and is offset by that radius. With no `D` word,
  the active tool's radius is used.
- `wear`: the program is already the cutter-centre path; `D<n>` holds a wear
  delta, read as 0. The path is not offset.

The tool radii come from what the run already knows: the document's numbered
tools, the explicit tool map and the numbered library rows (`nc_sim`), or the
`--tools` diameters (`check`). Under the radius reading a compensated contour
whose offset is not the radius of the cutting tool (a `D` word that names a
different tool) is refused on its engage line. A `D` number with no tool stays
unset and the parser refuses it. With no stated reading nothing is filled, and
a `G41`/`G42` program is refused with a message that names the setting.

The shared part (`DReading`, `DReading::radii`, `check_span_tools`) lives in
`camcraft-gcode` (`comp_reading.rs`), the lowest crate both callers use; no new
crate dependency.

**Why:** The two readings cut the same text a full radius apart, and the NC
text does not say which one it was posted for. A guessed reading gives a wrong
stock and a wrong verdict (Prime Directive). The issue asked for a refusal by
default; this takes that safe reading unattended.

**Dropped:** A default reading (control is the common case, but a wear program
read as control is cut a radius undersize with no warning). A wear delta other
than 0 (no source for it in either caller). A `D` register whose number is not
the tool number (a later flag can add an explicit `D` table; today such a
program is refused).

**Cost to change:** Adding a `D` table or a non-zero wear value is one more
option in each caller and one more argument to `DReading::radii`.
