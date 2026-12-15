## #6099 - Geometry pick modifier-click toggle and Select all

**What was decided:**
- Use egui's `Modifiers::command` (`Cmd` on macOS, `Ctrl` on Windows and Linux) as the toggle modifier for geometry picks, matching SolidCraft's selection rule (`modifiers.command` / `How::Toggle`) and CamCraft's existing edge-pick toggle (`edge_pick.rs`).
- A command-click (without double-click) on an already-selected face, edge or vertex removes that item from the operation's `SrcRef::Selection` in one undo step (`SetOperationGeometry`, or `EditOperationLinks` back to `SrcRef::Stock` when removing the last item). A command-click on an unselected item adds it in one undo step.
- Add a `"Select all"` button to the Geometry tab's Selection block (visible in Faces, Edges and Vertices modes) that selects all pickable items of the current mode across visible part bodies (`camcraft_app::pick::all_pickable`) in one undo step. Edge mode selects individual runs (`EdgeUnit::Run`) so a subsequent command-click removes one edge run rather than an entire tangent chain.
- For holes (Drill, Bore and Thread), `"Detect holes"` selects all holes in one undo step, armed `"Pick holes"` toggles any hole in or out on click or command-click in one undo step, and every hole row across Drill, Bore and Thread now exposes a `"Remove N"` button that commits immediately as one undo step when the page draft matches the stored operation (or edits the draft when unapplied edits exist).

**Why:**
- Conforms to SolidCraft's command-modifier toggle convention while preserving Shift+click (add / edge loop) and double-click (tangent faces, #5890) without breaking existing tests.
- Gives keyboard and AccessKit users an equal path for every surface: `"Select all"` + chip `"×"` for faces/edges/vertices, and `"Detect holes"` + `"Remove N"` for Drill, Bore and Thread holes.

**What was considered and dropped:**
- Splitting a picked tangent `Patch` into individual faces on command-click: dropped because #5890's overlap law pins that a face inside a picked tangent band is refused by name rather than silently rewritten. `"Select all"` selects individual faces directly, so every face is removed cleanly on command-click.
- Binding global `Cmd/Ctrl+A` in the viewport: dropped to avoid competing with text-field select-all shortcuts; the explicit `"Select all"` button is keyboard- and AccessKit-accessible without shortcut collisions.

**Cost to change later:**
- Low. Toggle and select-all live in `crates/ui/src/geo_pick_toggle.rs`, `camcraft_app::pick::all_pickable`, and `crates/ui/src/hole_pick.rs::remove_at`, isolated from toolpath generation.
