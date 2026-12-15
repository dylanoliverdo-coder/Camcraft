## #6559 - A DXF unit conflict refuses by name on the fixture, holder and tool-profile paths

**Decided.** A fixture, holder or tool-profile DXF whose file states a unit
(`$INSUNITS` is a known code) while the call gives a different explicit unit
is refused by name: the text starts with "DXF unit conflict" and names both
units and the file's `$INSUNITS` code. The call's unit stays what #4711 made
it: a fallback for a file that states none. So:

| File states | Call gives | Result |
|---|---|---|
| a unit | a different unit | refused (new) |
| a unit | the same unit | unchanged, byte-identical |
| a unit | nothing | the file unit stands (#4711, unchanged) |
| nothing | a unit | the call unit scales it (#4711, unchanged) |
| nothing | nothing | refused (#4711, unchanged) |

One predicate, `Units::conflict_with`, serves both readers: `dxf_scale`
(`crates/geometry/src/dxf_profile_units.rs`, which the spun and extruded
fixture imports use) and `dxf_to_spun_with_unit`
(`crates/tools/src/tool_profile_dxf.rs`, which the holder and tool-profile
imports use). A holder and a tool profile are the same reader.

**The #4711 pin that changed.** One #4711 assertion said that a file in mm
with a call in inches reads in mm ("the file unit wins"). That is the
behaviour this issue calls a bug, so the pin now asserts the refusal. The
file-wins rule remains for a call that gives no unit.

**What counts as "explicit".** The MCP tools `import_dxf_fixture` and
`import_tool_holder_dxf` pass the optional `units` argument; an absent
argument is `None`. The UI has no DXF unit entry for fixtures or holders and
passes `None`; it never fills in a default "mm". So only a caller that
typed a unit can conflict. A default is never treated as an explicit unit.

**Why.** The measured case: a 20 x 10 rectangle with `$INSUNITS=6` and a call
with units "mm" came out 20000 x 10000, and the fixture check passed it. A
fixture 1000 times too large makes the collision check prove the wrong
thing. The sketch path already lets the caller win, so one file gave two
sizes. A refusal is the safe form: neither side is guessed.

**Dropped.** (1) Let the call win, as the sketch path does: it hides a wrong
unit that the file states, and the file is the better witness. (2) A warning
instead of a refusal: a warning can pass in a headless run, and the Prime
Directive asks for a visible refusal. (3) The neutral unit rule of #5143 and
#5144 (`resolve_units`): it comes later and keeps this refusal.

**Cost to change.** Low: one predicate and two call sites. Loosening it
means a file that states a unit and a differing call unit read in one of
them again, which is the bug.
