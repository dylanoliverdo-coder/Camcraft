## #5548 - UI pixel goldens snapshot cadence

Date: 2026-12-15

**Decided:** Keep `main`'s release-tier cadence for both UI pixel-golden lanes (`docs/process/testing.md`, "Pixel snapshots are release-lane"):

1. **`--lib` snapshot lane** (`crates/ui/src/egui_app/tests.rs`: `egui_app.png`, `egui_app_light.png`, `egui_tool_editor.png`), `#[ignore = "release lane (#255) ..."]`, run as `ui snapshot lane (debug --ignored, cwd crates/ui)` in `xtask/src/plan.rs`.
2. **`gpu_render` snapshot lane** (`crates/ui/tests/gpu_render.rs`: `docs_images_snapshot_match_the_rendered_steps`), run as `ui gpu_render snapshot lane` in `xtask/src/plan.rs`.

The goldens are regenerated on Windows only at the release cut, in one commit on the release branch after human inspection of `.diff.png`.

**Why:** Follows `docs/process/testing.md` and the triage ruling on #5548 (no maintainer order authorizes an off-cut or post-merge schedule). Linux post-merge runners also leave the Windows pixel-snapshot lanes out.

**Considered and dropped:**
- Running the snapshot lanes on every PR: too slow and noisy for PR quick gates.
- Running the snapshot lanes on post-merge runs touching `crates/ui/`: forbidden by `docs/process/testing.md` without a maintainer order, and unsupported on Linux post-merge runners.

**Cost to change later:** Low — one decision-file / process-issue update if the maintainer orders a different schedule.
