# Roadmap v1: decision notes (2026-12-06)

## The order and why

One area is active at a time (`open_areas = 1`). Eleven areas, in this order:

1. **pathkernel-2d** (active). Everyday 2D/2.5D milling must be right first. The path
   kernel foundation (4023, 4878-4881, 4883) blocks the 3D, lathe, multi-axis and sheet waves.
2. **post-core** (next). Safe G-code from the posts that ship, plus the post read-back
   check (5761-5765), which protects every later area.
3. **sim-verify**. The green verify light must tell the truth: missed rapids and false
   refusals both break trust. It must hold before 3D and multi-axis add harder cases.
4. **workflow-ui**. Import, setup and workspace dead ends. All breadth areas start there.
5. **3d-milling**. The first breadth step for a mill shop. Its kernel wave waits on area 1.
6. **turning**. The second machine family. Its G76 and collet checks are safety items.
7. **sheet-edm**. Plasma, laser, waterjet, nesting and EDM serve a separate set of shops.
8. **multiaxis**. The advanced tier: fewest buyers, hardest checks.
9. **machine-breadth**. New posts for controls that have none. Useful once shipped posts are safe.
10. **mcp-agents**. The agent surface follows what shipped (P5).
11. **release-process**. It serves the team. Red main and broken releases jump the queue.

## What I merged, split or dropped

- Area labels are regrouped: `area:2d` milling to area 1, its sheet, nesting and EDM to
  area 7; `area:post` fixes to area 2, new posts to area 9; `area:geometry` joins `area:ui`.
  - `pathkernel.v2` is not an area. Its foundation is in area 1. Each operation wave is
    the last milestone of the area of its operation.
- Issues labelled `none` are placed by topic (5640 to area 1, 5594 and 5595 to area 2,
  5013 to area 8).
- Milestone 1 of each area is "In review", so fixes that wait on a side branch are marked
  and merged first. Turning and machine-breadth have no in-review issues.
- Moved across areas to keep dependencies in order: 4743 to area 1 (before 4883); 5765 to
  area 2 (before 5761); 5623 to sim m1 (before 5645); 5263 to release m3 (after 3429);
  5437 to area 8 (after 5436); 2222 to sim m5 (after 2219); 4725, 4987 to sheet m4 (after 4579).
- Bundle issues (4659, 4667-4669, 4675, 4661-4663, 4671, 4672, 4660) kept after members.
- **Close (8):** 31 obsolete (a browser build exists); 2251 dup of 5153; 2634 dup of 2635;
  3269 obsolete (superseded by #3254, rest is #3400); 3528 dup of 5370 (the tracking issues
  exist); 4670 bundle dup of 2733; 5203 dup of 5200; 5687 obsolete (v0.30.0 cut list done).
- **Parked: 143 issues.**
  - Reasons are `later`, `needs-research` and `wanted-not-needed`. I added `tracking`
    (5620) and `pinned` (681) for standing issues that are never "done".
  - Parked issues do not count toward the 80% share. Big parked families: nesting extras
    and GPU raster; vendor models and GPU sim; STEP-solid picks (4637-4642); the solidcore
    swap (27, 939, 2922); tapered and form tools; impact analysis; release-gate workers.
- Accepted dependency inversions: in-review or claimed children point at a still-open
  parent (3325->1448, 3753->3752, 4619->4324, 4879/4881->4023, 5502/5504/5506->4245,
  5313->1986, 5587->2467, 5762/5763->5761). The fix exists, so merging it first is correct.

## The 80% rule (exact text, also in roadmap.toml `rule`)

Core issues of an area are the issues that are listed in its milestones (not parked, not in
close) and that carry the label P1, P2, P3 or P4 when the board runs. If an area has fewer
than 10 such issues, each issue listed in its milestones is a core issue. An issue is done
when it is closed on GitHub (completed or not planned).

Area percent = done core issues / all core issues x 100, rounded down.

An area is 80% functional when all three of these hold:

1. Area percent >= `target_percent`.
2. No open issue with the label P1 is listed in its milestones.
3. A person has checked its `exit_criteria` and at most two fail. The result is recorded,
   one pass/fail line per criterion, in the roadmap PR that sets the area to `later` and
   the next area to `active`.

The board computes (1) and (2); step (3) is the only manual step. P labels stand in for
the S/U values of the digest, because S/U is not on GitHub.

## TRIAGE RULE (for docs/process/issues.md; a process change, so it needs the maintainer's order)

1. A new issue gets its `area:*` label as today. The label decides the roadmap area:
   - `area:2d` sheet, nesting and EDM topics go to sheet-edm; other `area:2d` to
     pathkernel-2d.
   - `area:post` for a control with no post yet goes to machine-breadth; other
     `area:post` to post-core.
   - `area:ui` and `area:geometry` go to workflow-ui.
2. The triager adds the number to one milestone or one parked list of that area in
   `docs/roadmap/roadmap.toml`: S to safety, U to user-blocking, Q to quality, kernel work to the
   kernel milestone. No new label: the roadmap file carries the milestone.
3. That edit is a `docs:` PR that touches only the roadmap file. Any agent opens it, one
   counted review merges it, and a batch of new issues can share one PR. Until the merge,
   the issue keeps its P label and is picked as today.
4. Pick order:
   - First, open issues of the active area, by milestone order and then list order.
   - The next area by `order` starts only when the board shows the 80% rule met and the
     status PR has merged.
   - A worker with no free issue in the active area takes in-review merges and blocked PR
     fixes of any area, then the next area's milestone 1.
5. Each P1 (unsafe or wrong output) and each P2 (red main, regression) is taken at once,
   in any area: safety defects still come first. A P1 outside the active area is also
   listed in its own area's safety milestone.
6. The coordinator keeps the file current: status flips, closes and moves. A move between
   areas or a change of area order is the maintainer's decision (ASK).

## Risks

- The P-label proxy: an S issue that has only P6 or P7 does not count as core. The triager
  should check that each S issue in a safety milestone has P1-P3.
- Area 1 is large (160 milestone issues, 35 of them in the kernel milestone m4). The kernel
  switch can hold area 1 open for a long time. If m4 stalls, the maintainer can split it
  into its own area.
- Blocked issues (kernel waves, pattern folders) wait for blockers; most are X without
  P1-P4, so they rarely count as core. Digest bodies were cut, so some deps may be missing.
- Single-area focus leaves defects in posts, sim and 3D waiting unless P1/P2; many S
  issues in areas 2, 3 and 8 are P1 and will still be taken at once.
- Keep `docs/roadmap/roadmap.toml` outside `docs/process/`. Under that folder it becomes a process
  file, and each edit needs `Process change: yes`.

## The 10 issues I was least sure about

1. **5203**, closed as dup of 5200: may be a deliberate machine-file/post split.
2. **31**, closed as obsolete: its body may ask for more than the browser build has now.
3. **4653** (safety code audits): in multiaxis m2 by its label, but it is cross-cutting.
4. **5619** (pocket stepover ignored, labelled mcp): moved to 2D safety; may be MCP-only.
5. **3292** (sketch off the stock top): in 2D safety, not with the sketch import work.
6. **5437** (one program file per hold): moved to multiaxis for its dependency on 5436.
7. **4610 and 4574** (stale Fig8 goldens): kept both; they may be one fault.
8. **896** (form, dovetail, lollipop tools; U): parked `later`; the work is research-sized.
9. **5557** (horizontal machine with B table; U): parked `later`, not in multiaxis m3.
10. **5263** (rotary stock sim 200 s): moved to release m3 for its dependency on 3429.
