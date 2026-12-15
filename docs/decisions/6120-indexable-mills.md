## #6120 - Built-in indexable mills, creation UI, and CAM operation guards

**What was decided**

1. Store derived indexable cutter facts (`IndexableFacts`) as an optional additive field on `Tool` (omitted when `None` in `.camproj` and `.camtools` JSON) and extend `MillingBody` with optional `max_ramp_angle_deg`, `body_material` (`BodyMaterial`), and `engaged_edges_per_insert`, and `InsertRunning` with optional `insert_grade`.
2. Provide four clean-room starter indexable milling families in `camcraft_tools::indexable_catalog` (90-degree square-shoulder APMT 1135, 45-degree face mill SEKT/SEHT 1204, 15-degree high-feed WNMU 0604, and round-insert RPMT 1204), each with three common ISO 1832 inserts, exposed through `component_library::builtins()`.
3. Enforce indexable cutter limits at one operation-generation gate (`crates/app/src/operation/indexable_gate.rs`) called from `collect_job`: lead angle refusal on 2D square-wall operations, `APMX` stepdown refusal, non-center-cutting `Plunge` refusal, and `max_ramp_angle_deg` refusal on `Ramp` / `Helix` entries.
4. Expose a `"New indexable mill…"` button in the Tool Library header that opens a modal dialog (`tool_library_dialog::indexable_mill`) backed by one undoable command (`CreateIndexableMill`) and `derive_seats` for group assignment, optional per-seat overrides, and named refusals for incomplete or incompatible seats.

**Why**

- Carrying `IndexableFacts` on `Tool` keeps nominal diameter (`DC`), maximum swept diameter, cutting diameter basis, lead angle, `APMX`, max ramp angle, body material, insert grade, and effective teeth directly readable by operation gates, operation staleness stamps, and the UI without extra ECS lookups, while keeping existing solid-tool files and digests byte-identical.
- Enforcing the four safety checks in `collect_job` refuses unsafe programs before toolpath generation runs and names the tool and violated limit consistently across operations.
- Reusing the existing `#3646` component library, `MillingBody`, `ToolAssembly`, and `derive` pipeline avoids a parallel tool model and keeps tool definition, assembled physical instance, and machine tool number separate.

**What was considered and dropped**

- Reading `MillingBody` only by joining `ToolAssembly` and `DocumentComponents` during operation generation was dropped because clearing an assembly or stamping `max_ramp_angle_deg` edits would then drift from `ToolDef`.
- Adding a separate `ToolKind::IndexableMill` variant was dropped because `#3646` already maps indexable cutters onto `EndMill` / `BullNose` / `BallNose` so existing 3D toolpaths, rest-machining, and verification envelopes automatically read the insert corner radius.

**Cost to change later**

- Low. `IndexableFacts`, `MillingDto` additions, and `RunningDto.insert_grade` are additive optional fields. A future GTC / ISO 13399 importer can construct `LibraryComponent` rows with `MillingBody` and `InsertRunning` directly.
