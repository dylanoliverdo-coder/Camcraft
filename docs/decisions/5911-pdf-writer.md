## #5911 - setup sheet as PDF: an in-tree writer, first part

**Decided (unattended, on the maintainer session's approval of the first part):**
- A PDF writer of about 100 lines in `crates/post/src/text_pdf.rs` (`camcraft_post::text_pdf`): A4 pages of plain text in the built-in Courier font, from the file structure of ISO 32000-1. No new crate and no outside program.
- `setup_sheet::pdf::render_pdf(world, detailed_steps)`: one section for each setup (the text sheet as it is), the steps as an option, off by default.
- MCP tool `export_setup_sheet_pdf {path, detailed_steps?}`, a file write like `export_holders`. It is gated as a file write in live mode.
- Steps (`setup_sheet/steps.rs`) come only from the project data: a tool to load (kind, diameter, flute length), the work offset and zero point when the offset is placed, and the operations with their time. A step with no data is left out.
- Rework after the review of head `1abf5260b` (PR #6677):
  - The writer moved from `crates/app/src/setup_sheet/` to `camcraft-post`. It works on strings and bytes only, so it does not belong in `app` (**`app` holds the document, nothing else**). `camcraft-post` was chosen because it already owns the file-output code that knows no document (`atomic_write`, `session_files`) and `app` already depends on it: no new edge between our crates. Its test is in the `post_engine` directory suite. Dropped: `camcraft-tools` (plain tool types and tool tables) and `camcraft-cl` (the motion record); a new crate for one file of 100 lines.
  - The run steps read the active program (`active_program::active`), the same list that posts. They keep the program order: only adjacent operations with the same tool share a step, and a tool that comes back gets a new step. A suppressed operation gets no step, and a tool that only suppressed operations use is not in the load steps. Dropped: the rows of `tool_list::for_setup`, which merge each use of a tool and include suppressed operations. They stay for the inventory table of the sheet, which this PR does not change.
  - The time of a run step is the sum of `op_time::cached` of its operations. It has no tool-change allowance: that allowance belongs to the tool row of the sheet, not to one run.
  - The app tests are in the existing `setup_sheet` directory suite (`crates/app/tests/setup_sheet/pdf.rs`); the separate binary `setup_sheet_pdf` is gone.

**Why:** the issue asks for a PDF path without an outside program. Text pages need none of the font, image or compression code of a PDF crate, and the writer is easy to check byte by byte (header, cross-reference offsets, trailer).

**Dropped or left for later:**
- A PDF crate: a new dependency, and the maintainer decides those.
- Embedded PNG pictures, line drawings, and the pictures of stock, setup, tools and operations: the writer has no image code yet, and the step text needs none.
- The part drawing from SolidCraft: `drawing.export`, `drawing.view.snapshot` and `drawing.dimension.add` are not on `main` (comment on #5911).
- Steps that need data the project does not hold: tool stick-out, jaw height and parallels, probe notes, the between-setups turn. Tool numbers and offsets are not read either.
- A UI button for the PDF: the Export action of the text sheet is not changed.
- Characters outside Latin-1 print as `?`: visible, never dropped.

**Cost to change later:** an image object or a second font adds objects to `build`; the cross-reference code stays the same. A UI button calls `render_pdf`.
