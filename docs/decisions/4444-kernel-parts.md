## #4444 - the full-width marks of a ring guide as independent work (slice S5)

Date: 2026-12-14. Taken unattended by the qsmits worker for slice S5 of the
reviewed #4444 plan, under the maintainer's answer to M1-M7 on #4444
(accept the recommended option: M2 a small `full_width` extraction, M3
the scheduling in motion, M4 a caller check in long kernel loops, M5 the
kernel stage first as its own serial-equivalence PR).

**What was decided**

1. The full-width marks of the ring planner (`guide/rings.rs`, #3788) are
   split into one work item per ring index (`guide/parts.rs`). The item
   for index `k` reads only the finished rings, the air beyond the stock
   edge and the tool radius. It never reads the marks of another index.
2. The kernel gives the work to a caller-supplied `PartRunner`. The
   runner calls each item in any order and gives the results back in input
   order, with the refusal of the lowest failing item. The kernel folds the
   results in index order, so the marks are in the same order as in the
   serial loop: ring index, then ring position, then stretch.
3. The kernel checks the runner's list: one result per item, each with its
   own item number in input order. Any other list is refused by name
   (`PARTS_OUT_OF_ORDER`). A wrong runner cannot reorder or drop marks
   silently.
4. `PartRunner::check` is the caller's check before each ring of an item
   (M4: for example a cancel flag). Its default never refuses. Its refusal
   stops the item and passes through unchanged.
5. `GuidePlanner::guide` of `RingPlanner` runs `SerialParts`: each item in
   order on the caller's thread. The new entry `RingPlanner::guide_parts`
   takes a runner. The exact circle rings of `helix.rs` stay serial and do
   not use the runner.
6. No thread, pool, global state or new dependency enters
   `camcraft-pathkernel`. The motion runner on `parallel::map_parts_with`
   is slice S6.

**Why**

Option C of the plan: the marks of each ring index are independent, their
count is known, and the split changes no geometric decision. The fold in
index order keeps the output the same as the serial loop. A one-time
record test printed an FNV-1a digest of the `{:?}` text of the guide
result (an f64 prints as the shortest text of its bits) for the nine cases
of `crates/pathkernel/tests/laws/guide_parts.rs`. The digests were the
same before the split (commit e1788ec46) and after it (commit 120f2efe1),
on the same build host. The PR body lists them. The record test was then
removed: a fixed digest would break on each later kernel change.

**Considered and dropped**

- A runner without the item number check: a runner bug then gives wrong
  marks without a diagnostic (Prime Directive).
- Cancel through a `cancel` flag inside the kernel: the kernel keeps no
  global or thread-local state; the caller check is enough (M4).
- The circle rings through the runner: a hole has few rings, and the
  plan keeps the serial caller in `helix.rs`.
- Option B (whole guide requests in motion) and option D (parallel ring
  construction): see the plan. D is deferred (M7).

**Cost to change later**

Small. `PartRunner` has two methods and one caller in the kernel. A
change of the contract changes `parts.rs`, its law tests and the motion
runner of S6.
