## #9618 - A leaning rapid at a copy of a pattern folder: no change to the law, a test holds the refusal

**What was decided.** `operation::rapid_stack::judge` still reads a leaning
rapid at the first place only. New tests hold the reason why that is safe: a
path with one leaning move that is a member of a pattern folder does not post,
at no copy and through no door of the post.

**Why.** Each way from a folder to a program was read on `main` at
`97726beb4e`:

| Step | Place | What it does |
|---|---|---|
| Each door (one file, no file, a file for each mount, a file for each operation, the stream) | `posting_preview.rs:51`, `posting_mounts.rs:313`, `posting_per_op.rs:217`, `posting.rs:1168` | calls `posting_streams::prepare` |
| `validate_unit`, before the gate | `posting_streams.rs:116` | calls `path_for` |
| `build_unit`, the one writer of the records of a mill operation | `posting_streams.rs:230` | calls `path_for` again |
| `path_for` | `posting_pattern.rs:40` | calls `copies` for each unit that has a shift |
| `copies` | `transform_copies.rs:46` | refuses a path with a move that is not exactly vertical, for each shift, also for a shift of zero |

- A folder with one copy on that is not the first place has one shift. It goes
  the same way and is refused.
- `path_for` gives the bare path to a unit without a shift. A folder has always
  one: the commands (`commands/pattern_folder.rs:182`) and the project reader
  (`project/pattern_dto.rs:184`) refuse a folder with each copy off.
- The wire stream does not call `path_for`. A wire operation is not milling
  work, so it cannot be a member (`pattern_folder.rs:205`).
- `copies` reads the exact vertical. The laws of the verifier also take a tilt
  under 1e-9 rad as upright. So `copies` is the stricter of the two: no lean
  goes through between them.

**Dropped.** To read the leaning law at each copy now. It would refuse no
program that posts today, it would change the stamps of saved work, and no
posted job could show that it is right.

**Cost of a change later.** Who lets `copies` carry a leaning move sees these
tests go red. The places of the repair are in the comments of #9618.
