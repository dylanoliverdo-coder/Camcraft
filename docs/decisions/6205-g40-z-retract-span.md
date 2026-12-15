## #6205 - Omit `CompSpan` when `G40` is a Z-only retract before program end

- **What was decided:** When `comp_end` flushes a `G40` Z-only retract (`cancel == None`) at `M30`, `M2`, or EOF, `lay_down` emits the cutter-centre moves and records an explicit `toolpath.notes` entry (`compensation: G40 on a Z-only retract before program end has no XY cancel move - programmed contour span omitted`) instead of constructing an unchained `CompSpan` for `push_comp` to drop.
- **Why:** By `CompSpan::is_sane`, a `CompSpan` must chain onto its surrounding cutter-centre moves (`p1.to == c1.to`). Without an XY cancel move after `G40`, the cutter centre ends at the offset XY while the programmed contour ends at the programmed XY. Fabricating an XY cancel move would invent machine motion that is not in the NC program, and weakening `is_sane` would let unchained spans reach downstream consumers (`post`, `stitch`).
- **What was considered and dropped:**
  1. Synthesizing a zero-motion or fake XY cancel move in `programmed` or `centre` — rejected because it corrupts either the simulated centre path or the programmed contour.
  2. Relaxing `CompSpan::is_sane` for trailing spans — rejected because downstream post/stitch code relies on `p1.to == c1.to`.
- **Cost to change later:** Low; isolated to `crates/gcode/src/comp.rs::lay_down` and `crates/cl/src/cl/comp.rs::CompSpan::is_sane` if open-ended spans are ever modelled explicitly.
