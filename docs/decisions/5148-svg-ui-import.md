## #5148 - SVG in the viewport drop, the Stock page picker and the units prompt

Agent: gh-2219838.tank-fresh · mkinney

### Split into two pull requests (V3, then V4)

**Decided:** #5148 ships as two draft PRs, following the split proposed
for #5142 (V3 and V4 of the step table). qsmits commented on this issue
and asked workers not to take it as one large PR. The dispatcher's order
says the same.
- **V3** (`Refs #5148`): a single `.svg` drop on the viewport and the
  Stock page picker go through `ImportSvg`, with the same no-stock refusal
  as `.dxf`. UI only; `camcraft-app` is not changed.
- **V4** (`Fixes #5148`): a typed units-missing error from `ImportSvg`
  that keeps the extents, and the Millimeters/Inches prompt for a
  unitless SVG. This step touches the units prompt, which is under the
  safety floor.

**Why:** small PRs, each under 400 changed lines, with V4 reviewed alone
under the safety floor.

**Dropped:** one PR for all of the issue.

**Cost to change:** none. The steps are independent apart from their order.

### V3: a unitless SVG is refused, not prompted

**Decided:** until V4 lands, a `.svg` with no physical size is refused on
the status line with `ImportSvg`'s own text ("SVG profile not placed: ...
states no physical size ..."). Nothing is placed, and no unit is guessed.

**Why:** `ImportSvg` reports the missing size as an untyped
`CommandError::Needs`, so the UI cannot read the extents for the prompt.
A visible refusal keeps the Prime Directive. V4 replaces this refusal with
the prompt.

**Dropped:** parsing the message text for the extents (fragile), and
opening the prompt without extents (it would show no size).

### V3: dispatch by file extension in the UI

**Decided:** `DxfSource::is_svg` reads the extension of the file name
(case-insensitive). A `.svg` goes to `ImportSvg`. Every other name goes
to `ImportDxf`, as before. The status lines name the format ("placed SVG
profile ...", "SVG profile not placed: ..."). The public `summary_line`
keeps its DXF text.

**Why:** both commands already refuse a file with the wrong extension
before they read it, so the extension is the same seam that the app uses.
The type names `DxfSource` and `DxfUnitsPrompt` stay the same: renaming
them would add churn that #5146 (the drawing-types move) is meant to do.

**Dropped:** sniffing the file content (it duplicates the readers), and
renaming the types in this PR.

### V4: a new `CommandError::SvgUnitsMissing`, not a shared variant

**Decided:** `ImportSvg` reports a missing physical size as the new typed
`CommandError::SvgUnitsMissing { width, height }`, with the same text as
before. The UI opens the same Millimeters/Inches prompt for it as for
`DxfUnitsMissing`, titled "SVG units" for a `.svg`. This replaces the V3
refusal.

**Why:** the issue allows either a shared `DrawingUnitsMissing` or a
typed path that both commands use. A separate variant keeps each refusal
text exactly as it was. The MCP and script surfaces show the error
through `to_string()`, and `crates/app/tests/mcp/svg.rs` pins that text,
so MCP output does not change. The DXF variant, its text and its callers
are untouched.

**Dropped:** renaming `DxfUnitsMissing` to `DrawingUnitsMissing`. That
would change every DXF caller and either merge the two texts or need a
format field. #5146 (the drawing-types move) is a better place for it.

**Cost to change:** small. Merging the two variants later touches one
match arm in the UI and the two `map_err` lines.
