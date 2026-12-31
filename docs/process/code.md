# Code - a layer of AGENTS.md

This file is a layer of `AGENTS.md` (**Process layers**). Its rules moved
here from `AGENTS.md` without a change of words. Where the text says "this
file", it means `AGENTS.md` and all its layers in `docs/process/`. If a
skill and this layer disagree, this layer is correct.

## Everything Is a Command

A UI state change is a command with entity references, not a direct write to
a field. Undo (Ctrl+Z) and redo (Ctrl+Y) go through the command history and
invert it. The history is the single source of truth for undo and redo. Each
change from the UI goes through it, parameter edits in the operation
property panel included.

- `CreateOperation` / `DeleteOperation`: operation entities.
- `ChangeTool` / `EditOperationParams`: operations and setups whose tool,
  stock or depth changed. Write the new value when the command is created,
  not in a system. Undo must restore the previous value.
- `SelectEntity`: the selection.
- `ActivateSetup`: the active setup.
- Ephemeral UI state (hover, drag previews, simulation playback position) is
  immediate-mode only and cannot be undone.

Systems and UI never write these fields directly. If a UI change has no
command, that is a bug: add the command.

**Commands ship with an MCP tool** (#128, #356). A PR that adds a
user-facing command also adds its MCP tool (and script verb where
applicable) in `crates/app/src/mcp/`. Alternatively it files a `source:agent`
follow-up issue `MCP: <command>` and names it in the PR body. MCP tools call
the same undoable commands as the GUI. Each MCP issue has `area:mcp`. Owed
agent-surface work is `P5`. A defect in MCP code is `P1`-`P3` by severity.

Components are registered automatically: declare them in
`crates/app/src/schema.rs`, and the startup hook
(`flecs_bits::register_schema`) does the rest in each binary. Components are
Rust-owned types (`Vec`/`Box` fields), freed by the delete hooks that
flecs_ecs registers. The invariant: when an entity is deleted, all its
resources are freed (for example the cached toolpath and rest-material meshes
of a deleted operation). If a type adopts C-style `raw_data` storage, it must
use a per-type arena, never a global allocator, and it must have a delete
hook that frees all that it owns.

## Assets

UI work also obeys `crates/ui/AGENTS.md` (the UI steering document).

`assets/ui/` holds PNGs for toolbar and tree icons. `assets/ui/fonts/` holds
the fonts. The UI must render them: each panel's draw code must use them.

- Icon sources: free sets that need no attribution to end users (MIT, ISC,
  Apache-2.0, BSL). The primary set is
  [Tabler Icons](https://tabler-icons.io) (MIT). Never the free tier of
  icons8. Do not pay for a set without need.
- 32x32 PNGs, drawn at 16 px.
- Keep the copyright and license texts of each bundled set in
  `assets/ui/LICENSES.md`. Third-party notices (for example the BSL text of
  clipper2-rust) go there too. Retention is a license condition.
- Draw an original glyph for an operation when no generic set has one.
- All icons are referenced from `crates/ui/src/egui_app/icons.rs`.
- Icons and post-processor templates are original, or licensed without
  attribution. Never adapt them from HSMWorks material.

## Dependencies

- Layers are strict: ui → app → flecs. UI panels, widgets and dialogs do not
  use `sys_*` or world-level calls. Only app-layer systems and commands use
  raw Flecs calls.
- Schema components (`#[derive(Component)]` structs and their CPOD decls)
  are in `crates/app/src/schema.rs`. Other app modules declare no
  components.
- Geometry parts are components (`app::model::Part`). Traverse them with
  `model::child_parts` / `model::child_parts_of`, in UI and in systems.
  Components do not reference each other. `Part` stores `child: Entity` (not
  the parent). Systems query directly. `decompose` stores facets directly
  into `Part`.
- Check only the touched crates, with `-p` for each: `camcraft-ui`,
  `camcraft-app`, `camcraft-motion`, `camcraft-pathkernel`, `camcraft-sim`,
  `camcraft-post`, `camcraft-tools`, `camcraft-cl`, `camcraft-geometry`. Do
  not build the full workspace: that rebuilds flecs.

## Code shape

- **400-line files.** No source file grows past about 400 lines. Split it
  along the domain seam. Exempt: post-processor scripts
  (`assets/posts/*.cps`). One post script is one file for one machine
  dialect; review it for correctness, not for length.
- **One concern per subcrate.** Motion types, operations, tool management,
  heights/offsets, movement and simulation are isolated subcrates. A call
  between domains goes through the crate API, not through a private helper of
  the other domain.
- **`app` holds the document, nothing else.** New code goes in
  `crates/app/src` only if it reads or writes one of these five: the ECS
  world, the project file, a command, MCP, the CLI. Code that works only on
  domain values (cl, geometry, tools, post, sim, motion types) goes in the
  crate that owns them, and `app` re-exports it. The reviewer checks the
  `use` lines of a new file: if none names one of the five, the file is in
  the wrong crate.
- **No new dependency between our crates without a decision.** A new
  `camcraft-*` entry in `[dependencies]` or `[dev-dependencies]` of a
  `crates/*/Cargo.toml` needs a `docs/decisions/` entry in the same PR. The
  entry lists the imported items, says why the caller cannot pass the value
  in (a parameter, a closure, a recorded file), and names what rebuilds when
  the dependency changes. Do not add an edge for fewer than five items: the
  caller passes the value in. (The maintainer has still to confirm the
  wording of the five-item clause.)
- **Tests join a directory suite.** A new integration test goes into an
  existing directory suite. The rule is in "Testing" (**New tests join a
  directory suite**).
- **Stays buildable everywhere.** No platform-specific assumptions in core
  code. Windows, Linux and macOS build from the same source.
- **Neutral naming.** The product name is camcraft. No string, comment or
  identifier has the old name hsmworks. True statements about Autodesk's
  product ("a clean-room implementation of HSMWorks", "no HSMWorks material
  consulted") stay.
- **Two programs.** CamCraft and SolidCraft look and feel alike, and they
  share building blocks (UI kit, look, windows, viewport, solidcore) and file
  formats. More of that is welcome. They do not become one application: no
  program contains the other. The path planning of CamCraft (toolpaths,
  simulation, posts) runs in CamCraft only. A plugin of SolidCraft may ask
  CamCraft and show its answer. A test holds the list
  `xtask/two-programs.txt`. A PR that changes the list, also `guard = off`,
  gets `needs-maintainer` and waits for the word of the maintainer.

## Knowledge Graph

`graphify-out/` holds a graphify knowledge graph of this repository. It is
generated output: never edit it by hand, never commit it.

For a structural question, query it before you grep:

- `graphify query "<question>"`: how X works, what calls Y, a flow.
- `graphify path "A" "B"`: the shortest connection between two concepts.
- `graphify explain "X"`: a summary of a node and its neighbours.
- `graphify affected "X" --relation calls`: what breaks when X changes.

Keep it current:

- Code-only change: `graphify update` (AST only, no LLM) at the end of a
  task.
- `AGENTS.md` or icon change: `/graphify . --update`.
- Renames or refactors that move many files: a full `/graphify .` rebuild.
  The shrink guard refuses a smaller graph without `--force`.
- Ignore the warning that reads `tests/golden/*.cl` as Common Lisp.

Each edge is EXTRACTED (read from source), INFERRED (0.55-0.95) or AMBIGUOUS
(0.1-0.3). Check an INFERRED edge against the code before you act on it.
Never act on an AMBIGUOUS edge.
