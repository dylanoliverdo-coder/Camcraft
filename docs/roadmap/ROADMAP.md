<!-- Written from roadmap.toml by a tool. Edit the TOML, not this file. -->

# CamCraft roadmap

Each cut has a label, such as `v0.35.0`, on its issues and pull requests, and the label decides what is in it. Each cut is divided into merge trains, planned ahead: they are its order of work, and `Train 35-01` merges before `Train 35-02`. A pull request that is not ready does not hold its train, it goes with a later one. No entry stands before an open one that it needs, and pull requests that collide are not in the same train, except where its name says `in this order`: those merge one by one. The issue numbers of each train are in [roadmap.toml](roadmap.toml), the reasons in [DECISIONS.md](DECISIONS.md), and what is good enough for each subject in [SUBJECTS.md](SUBJECTS.md). An open P1 or P2 is always picked first.

| Cut | Status | Entries | What it brings |
|---|---|---|---|
| [Cut 0.35.0](https://github.com/NeoTech/Camcraft/issues?q=label%3Av0.35.0) | active | 372 | The open P1 and P2 defects, the pull requests that are already written, the P3 defects of wrong paths and missed checks, and 2D Contour complete on Pathplanner V2. |
| [Cut 0.36.0](https://github.com/NeoTech/Camcraft/issues?q=label%3Av0.36.0) | next | 258 | Pathplanner V2 for all 2D operations (2D Pocket, 2D Adaptive, 2D Offset and the other kinds), the P2 and P3 defects that are left, and safe G-code for the common controls. The defects of the old path planner are one group: what V2 replaces can be closed. |
| [Cut 0.37.0](https://github.com/NeoTech/Camcraft/issues?q=label%3Av0.37.0) | later | 214 | Simulation and verify, import, setup and workspace, 3D quality, one command path for the app (Session API), and Pathplanner V2 for drilling, probing and sheet profiles. |
| [Cut 0.38.0](https://github.com/NeoTech/Camcraft/issues?q=label%3Av0.38.0) | later | 208 | Pathplanner V2 for turning, 3D Finish, EDM and multi-axis, then turning and mill-turn, sheet cutting and nesting, multi-axis, MCP, build and process. |
| [Cut 0.39.0](https://github.com/NeoTech/Camcraft/issues?q=label%3Av0.39.0) | later | 69 | The defects of wrong or refused paths that are left, everyday 2D milling and drilling (Peck cycle, entries, Face and Contour passes, Do not touch), a verify that holds only a real strike, the check of a G-code file, and faster test gates. |
| [Cut 0.40.0](https://github.com/NeoTech/Camcraft/issues?q=label%3Av0.40.0) | later | 67 | A whole job in the app: help at each field, clearer pages, autosave, project files that open from the file manager, operation folders, patterns and mirror, the setup sheet, and a Post Editor for a user's own post. |
| [Cut 0.41.0](https://github.com/NeoTech/Camcraft/issues?q=label%3Av0.41.0) | later | 56 | Your machine and your tools: the shipped posts checked on real Fanuc, Sinumerik, Heidenhain and Haas controls, the first new machines that users own (Okuma, Brother, Hurco, routers), taper and form cutters, surface inspection with the probe, and simulation on the graphics card. |
| [Cut 0.42.0](https://github.com/NeoTech/Camcraft/issues?q=label%3Av0.42.0) | later | 5 | Turning: a 2-axis lathe job from bar to part. Insert shapes, thread forms and starts, the direction of a roughing pass, lathe posts that run without a manual edit, and a simulation that shows the insert. |
| [Cut 0.43.0](https://github.com/NeoTech/Camcraft/issues?q=label%3Av0.43.0) | later | 17 | Sheet cutting and nesting: many parts with quantities on sheets and remnants, a faster nest search, cut order and pierce data for plasma, laser and waterjet, marking before the cut, and wire EDM with taper. |
| [Cut 0.44.0](https://github.com/NeoTech/Camcraft/issues?q=label%3Av0.44.0) | later | 16 | Multi-axis: 4-axis rotary work complete (Rotary Flow, Rotary Guided, Rotary Parallel), 3+2 on each machine that its machine file describes, and 5-axis programs played on the moving machine with a collision check. |
| [Cut 0.45.0](https://github.com/NeoTech/Camcraft/issues?q=label%3Av0.45.0) | later | 3 | Mill-turn: lathes with driven tools. Milling with the C and Y axis on a turned part, a tilting B head, a second spindle with part transfer, and two turrets. |
| [Cut 0.46.0](https://github.com/NeoTech/Camcraft/issues?q=label%3Av0.46.0) | later | 47 | More machines: a post and a machine file for each common control that has none (lathes, mills, routers, plasma, laser and waterjet tables, EDM), each with its support tier and an air-cut test. |
| [Cut 0.47.0](https://github.com/NeoTech/Camcraft/issues?q=label%3Av0.47.0) | later | 2 | MCP and scripting: each command of the app as an MCP tool, scripts that drive the open window, a script mode that needs fewer calls, and external agents behind a switch that the user sets. |
| [Cut 0.48.0](https://github.com/NeoTech/Camcraft/issues?q=label%3Av0.48.0) | later | 7 | Release and process: packages that install on each platform, a cut that takes hours from cut line to tag, the architecture migration closed, and the list of what is left before 1.0. |

## Cut 0.35.0

Safety first, then the work that is already written, so that the number of open pull requests goes down.

- Train 35-01 (safety): P1: unsafe or wrong output [3D, simulation, other, turning, 2D, G-code, MCP] (41)
- Train 35-02 (safety): P1: unsafe or wrong output [simulation, 2D, G-code, multi-axis, build] (31)
- Train 35-03 (safety): P1: unsafe or wrong output [simulation, 2D, G-code, multi-axis] (26)
- Train 35-04 (safety): P1: unsafe or wrong output [simulation, G-code, 3D, 2D, other, multi-axis, turning] (26)
- Train 35-05 (safety): P1: unsafe or wrong output [2D, other, simulation, multi-axis, G-code] (21)
- Train 35-06 (safety): P2: main broken, or a regression with no workaround [simulation, G-code, multi-axis, 2D, MCP, app] (25)
- Train 35-07 (safety): P2: main broken, or a regression with no workaround [2D, simulation] (4)
- Train 35-08: P2: main broken, or a regression with no workaround [build, app, other] (8)
- Train 35-09 (safety): Open pull requests [simulation] (5)
- Train 35-10 (safety): Open pull requests [simulation, G-code, multi-axis] (6)
- Train 35-11 (safety): Open pull requests [multi-axis, 3D, G-code] (7)
- Train 35-12 (safety): Open pull requests [2D] (6)
- Train 35-13 (safety): Open pull requests [2D] (6)
- Train 35-14 (safety): Open pull requests [2D] (7)
- Train 35-15 (safety): Open pull requests [2D] (8)
- Train 35-16: The next UI pages, in this order: setup, vise, speeds and feeds, card groups [app] (5)
- Train 35-17: Open pull requests [app, MCP, build] (10)
- Train 35-18: Open pull requests [other, app] (9)
- Train 35-19: Open pull requests [other] (8)
- Train 35-20 (safety): Bugs without a pull request: wrong path, missed check, stale result [simulation] (8)
- Train 35-21 (safety): Bugs without a pull request: wrong path, missed check, stale result [simulation, G-code] (7)
- Train 35-22 (safety): Bugs without a pull request: wrong path, missed check, stale result [2D] (8)
- Train 35-23 (safety): Bugs without a pull request: wrong path, missed check, stale result [2D] (4)
- Train 35-24 (safety): Bugs without a pull request: a correct job is refused, does not end, or cannot be set up [simulation] (8)
- Train 35-25 (safety): Bugs without a pull request: a correct job is refused, does not end, or cannot be set up [G-code, multi-axis, 3D, 2D] (7)
- Train 35-26 (safety): Bugs without a pull request: a correct job is refused, does not end, or cannot be set up [2D] (3)
- Train 35-27: Bugs without a pull request: a correct job is refused, does not end, or cannot be set up [app, MCP] (7)
- Train 35-28 (safety): V2 path planner: complete 2D Contour [2D] (4)
- Train 35-29 (safety): Added after the plan [simulation, other] (11)
- Train 35-30: Added after the plan [other, simulation, app] (12)
- Train 35-31 (safety): Added after the plan [G-code, simulation, build, 2D, app, other] (8)
- Train 35-32: Added after the plan [other] (11)
- Train 35-33 (safety): Added after the plan [G-code] (7)
- Train 35-34 (safety): Added after the plan [multi-axis] (7)
- Train 35-35 (safety): Added after the plan [simulation] (1)

## Cut 0.36.0

The 2D operations are the most used ones, and V2 (#4023) blocks the 3D, turning and multi-axis work.

- Train 36-01 (safety): V2 path planner: 2D Pocket, 2D Adaptive, 2D Offset and the other 2D kinds (steps 1 to 5) [2D, G-code, 3D, build] (8)
- Train 36-02 (safety): V2 path planner: 2D Pocket, 2D Adaptive, 2D Offset and the other 2D kinds (steps 1 to 5) [2D] (8)
- Train 36-03 (safety): V2 path planner: 2D Pocket, 2D Adaptive, 2D Offset and the other 2D kinds (steps 1 to 5) [2D] (8)
- Train 36-04 (safety): V2 path planner: 2D Pocket, 2D Adaptive, 2D Offset and the other 2D kinds (steps 1 to 5) [2D] (8)
- Train 36-05 (safety): V2 path planner: 2D Pocket, 2D Adaptive, 2D Offset and the other 2D kinds (steps 1 to 5) [2D] (8)
- Train 36-06 (safety): V2 path planner: 2D Pocket, 2D Adaptive, 2D Offset and the other 2D kinds (steps 1 to 5) [2D] (8)
- Train 36-07 (safety): V2 path planner: 2D Pocket, 2D Adaptive, 2D Offset and the other 2D kinds (steps 1 to 5) [2D, build] (3)
- Train 36-09 (safety): Safety gaps, other P2 and P3 work [build, 3D, 2D, simulation] (7)
- Train 36-10 (safety): Safety gaps, other P2 and P3 work [simulation] (4)
- Train 36-11 (safety): Safety gaps, other P2 and P3 work [simulation] (5)
- Train 36-12 (safety): Safety gaps, other P2 and P3 work [simulation, G-code, turning, multi-axis] (3)
- Train 36-13 (safety): Safety gaps, other P2 and P3 work [multi-axis, 3D] (5)
- Train 36-14 (safety): Safety gaps, other P2 and P3 work [3D, 2D] (4)
- Train 36-15 (safety): Safety gaps, other P2 and P3 work [2D, geometry] (5)
- Train 36-16: Safety gaps, other P2 and P3 work [app] (5)
- Train 36-17: Safety gaps, other P2 and P3 work [build] (3)
- Train 36-19 (safety): Safe G-code for the common controls [G-code] (2)
- Train 36-20 (safety): 2D quality [2D] (4)
- Train 36-21 (safety): 2D quality [2D] (2)
- Train 36-22 (safety): Old path planner: drop what V2 replaces [2D, 3D] (3)
- Train 36-26: More of the UI of #8719, one by one in this order [app] (9)
- Train 36-27 (safety): Added after the plan [simulation] (11)
- Train 36-28 (safety): Added after the plan [simulation, G-code, 2D, app, MCP, build] (9)
- Train 36-29 (safety): Added after the plan [simulation] (8)
- Train 36-30 (safety): Added after the plan [G-code, multi-axis, 2D] (8)
- Train 36-31: Added after the plan [other] (12)
- Train 36-32 (safety): P3: wrong or refused 2D paths and imports [2D, geometry] (1)
- Train 36-33: P3: wrong or refused 2D paths and imports [app] (1)
- Train 36-34 (safety): P3: verify holds a job that is clear [simulation] (2)
- Train 36-35 (safety): P3: rotary paths and posts, 3D Finish at 99%, app defects [G-code, multi-axis, 3D] (2)
- Train 36-36: P3: rotary paths and posts, 3D Finish at 99%, app defects [app] (3)
- Train 36-37 (safety): V2 path kernel: rows and load limit [2D] (3)
- Train 36-39 (safety): Added after the plan (P1) [2D, multi-axis, 3D, simulation] (8)
- Train 36-40 (safety): Added after the plan (P1) [simulation, multi-axis, 2D, G-code] (8)
- Train 36-41 (safety): Added after the plan (P3, P4) [2D, simulation, multi-axis] (8)
- Train 36-42 (safety): Added after the plan (P1, P2) [simulation, 2D, multi-axis, turning, 3D, app] (21)
- Train 36-43 (safety): Added after the plan (P3, P6) [app, geometry, G-code, simulation, 2D, MCP] (9)
- Train 36-44 (safety): Added after the plan [simulation, multi-axis] (8)
- Train 36-45 (safety): Added after the plan [turning] (3)
- Train 36-46 (safety): Added after the plan [simulation, 3D] (5)
- Train 36-47 (safety): Added after the plan [simulation, multi-axis] (2)
- Train 36-48: Added after the plan [app, build, other] (10)
- Train 36-49 (safety): Added after the plan [2D] (2)
- Train 36-50 (safety): Added after the plan [simulation] (2)

## Cut 0.37.0

With correct 2D paths and safe G-code, a user must next be able to trust the simulation and finish a job in the app.

- Train 37-01 (safety): V2 path planner: drilling, probing and sheet profiles (step 6) [2D] (7)
- Train 37-02 (safety): V2 path planner: drilling, probing and sheet profiles (step 6) [2D] (6)
- Train 37-03 (safety): Simulation and verify [simulation, G-code] (8)
- Train 37-04 (safety): Simulation and verify [simulation] (8)
- Train 37-05 (safety): Simulation and verify [simulation] (5)
- Train 37-06: Simulation and verify [MCP] (1)
- Train 37-07 (safety): Import, setup and workspace [simulation, 3D, 2D] (8)
- Train 37-08 (safety): Import, setup and workspace [2D, geometry] (6)
- Train 37-09: Import, setup and workspace [app] (12)
- Train 37-10: Import, setup and workspace [app] (12)
- Train 37-11: Import, setup and workspace [app] (3)
- Train 37-12 (safety): 3D quality [simulation, 3D] (8)
- Train 37-13 (safety): 3D quality [3D] (6)
- Train 37-14 (safety): One command path for the app (Session API) [app, MCP] (5)
- Train 37-15 (safety): Asked for by the maintainer, not on the roadmap yet [simulation, G-code, multi-axis] (8)
- Train 37-16 (safety): Asked for by the maintainer, not on the roadmap yet [2D] (2)
- Train 37-17: Asked for by the maintainer, not on the roadmap yet [app, build, other] (9)
- Train 37-18 (safety): Surface and tooling, not on the roadmap yet [simulation, G-code, 2D] (8)
- Train 37-19 (safety): Surface and tooling, not on the roadmap yet [2D, geometry, 3D] (4)
- Train 37-20: Surface and tooling, not on the roadmap yet [app] (12)
- Train 37-21: Surface and tooling, not on the roadmap yet [app, MCP, build] (12)
- Train 37-22: Surface and tooling, not on the roadmap yet [build] (8)
- Train 37-23: The rest of the UI of #8719, one by one in this order [app] (8)
- Train 37-24: The later UI drafts of #8719, one by one in this order [app] (10)
- Train 37-25: The last UI drafts of #8719, one by one in this order [app] (3)
- Train 37-26 (safety): Added after the plan [G-code] (8)
- Train 37-27: Added after the plan [other, G-code] (11)
- Train 37-28: Added after the plan [other] (5)
- Train 37-29 (safety): Added after the plan [simulation, G-code] (8)
- Train 37-30 (safety): Added after the plan [G-code, 2D] (3)

## Cut 0.38.0

These need the kernel stages of the cuts before.

- Train 38-01 (safety): V2 path planner: steps 7 to 10 [2D, turning] (8)
- Train 38-02 (safety): V2 path planner: steps 7 to 10 [turning, multi-axis] (8)
- Train 38-03 (safety): V2 path planner: steps 7 to 10 [multi-axis] (8)
- Train 38-04 (safety): V2 path planner: steps 7 to 10 [multi-axis] (8)
- Train 38-05 (safety): V2 path planner: steps 7 to 10 [multi-axis, 3D] (8)
- Train 38-06 (safety): V2 path planner: steps 7 to 10 [3D] (8)
- Train 38-07 (safety): V2 path planner: steps 7 to 10 [3D] (4)
- Train 38-08 (safety): Turning and mill-turn [simulation, G-code, turning] (8)
- Train 38-09 (safety): Turning and mill-turn [turning] (4)
- Train 38-10 (safety): Sheet cutting, nesting and EDM [simulation, G-code, 2D] (8)
- Train 38-11 (safety): Sheet cutting, nesting and EDM [G-code] (8)
- Train 38-12 (safety): Sheet cutting, nesting and EDM [G-code, multi-axis, 2D] (8)
- Train 38-13 (safety): Sheet cutting, nesting and EDM [2D, G-code] (8)
- Train 38-14: Sheet cutting, nesting and EDM [MCP] (1)
- Train 38-15 (safety): Multi-axis [multi-axis, simulation, G-code] (8)
- Train 38-16 (safety): Multi-axis [G-code, multi-axis] (8)
- Train 38-17 (safety): Multi-axis [multi-axis] (7)
- Train 38-18: MCP, build and process [app, MCP] (12)
- Train 38-19: MCP, build and process [MCP, build] (12)
- Train 38-20: MCP, build and process [build] (11)
- Train 38-21: MCP, build and process [build] (12)
- Train 38-22: MCP, build and process [build] (1)
- Train 38-23 (safety): Added after the plan [multi-axis, 2D, simulation, app, build] (8)
- Train 38-24 (safety): Added after the plan [simulation, G-code] (8)
- Train 38-25 (safety): Added after the plan [3D, 2D, G-code] (8)
- Train 38-26 (safety): Added after the plan [2D] (7)
- Train 38-27: Added after the plan [other] (9)

## Cut 0.39.0

These are the jobs of each day. The faster gates come here because they shorten each later cut.

- Train 39-01 (safety): Feeds, tabs, setup page and the Peck cycle [G-code, turning, 2D] (7)
- Train 39-02: Feeds, tabs, setup page and the Peck cycle [app] (1)
- Train 39-03 (safety): Entries, rest machining, Face and Contour passes [2D] (5)
- Train 39-04: Entries, rest machining, Face and Contour passes [other] (3)
- Train 39-05 (safety): Do not touch, previews and laws that stay silent [simulation, 2D] (8)
- Train 39-06 (safety): Check of a G-code file (camcraft-sim check) and MCP answers [simulation] (2)
- Train 39-07: Check of a G-code file (camcraft-sim check) and MCP answers [MCP, other] (6)
- Train 39-08 (safety): Verify on pattern folders and carried stock [simulation] (8)
- Train 39-09 (safety): 3D Finish and 3D Pocket, with their tests [simulation, turning, 3D] (8)
- Train 39-10 (safety): Tests and records: simulation and 2D [simulation, 2D] (8)
- Train 39-11: Faster gates and merges (the impact tests in this order) [build, other] (11)
- Train 39-12 (safety): Verify: one export gate, reamer and spot drill [simulation, 2D] (2)

## Cut 0.40.0

With correct paths, a new user must next find the way through the app alone.

- Train 40-01: Field help (in this order) [app] (10)
- Train 40-02: Pages and fields [app] (12)
- Train 40-03: The app on your computer [app, other] (12)
- Train 40-04 (safety): Models and the SolidCraft kit [geometry] (4)
- Train 40-05: Models and the SolidCraft kit [app, other] (5)
- Train 40-06 (safety): Organise and post a job [G-code, 2D] (5)
- Train 40-07: Organise and post a job [app] (3)
- Train 40-08 (safety): Patterns and mirror (in this order), machine file facts [simulation, G-code, app] (8)
- Train 40-09 (safety): Your own post: the Post Editor (in this order), probe results [G-code, app] (8)

## Cut 0.41.0

A new post needs safe shipped posts and a verify that holds. The cuts before give both.

- Train 41-01 (safety): Shipped posts on real controls: Fanuc, Sinumerik, Heidenhain, Haas [G-code] (8)
- Train 41-02 (safety): Okuma, Haas before NGC, Tormach I/O, Grbl rotary [G-code] (7)
- Train 41-03 (safety): Brother (in this order), ProtoTRAK, SYIL [G-code] (8)
- Train 41-04 (safety): Hurco (in this order), Weihong and routers [G-code] (8)
- Train 41-05 (safety): Hobby machines and a plasma table [G-code] (4)
- Train 41-06 (safety): Taper and form cutters (in this order) [simulation, 3D] (5)
- Train 41-07 (safety): Surface inspection with the probe (in this order) [geometry, G-code, app] (6)
- Train 41-08 (safety): Simulation on the graphics card [simulation] (5)
- Train 41-09: Simulation on the graphics card [app] (1)
- Train 41-10 (safety): Support tiers, vendor models, form cutters, Heidenhain inch [simulation, G-code] (4)

## Cut 0.42.0

Turning is on Pathplanner V2 after 0.38.0, and mill-turn needs it complete.

- Train 42-01 (safety): Turning: threads and direction [turning] (2)
- Train 42-02 (safety): Turning: insert shapes and a LinuxCNC lathe post [G-code, turning] (3)

## Cut 0.43.0

The sheet profiles are on Pathplanner V2 after 0.38.0. The posts for cutting tables in 0.46.0 need these operations.

- Train 43-01 (safety): Nesting (in this order) [2D, MCP] (6)
- Train 43-02 (safety): Nesting raster (in this order), then the router umbrella [2D] (6)
- Train 43-03 (safety): Waterjet, marking and wire EDM [G-code] (4)
- Train 43-04 (safety): Laser: engraving and multi-pass [G-code] (1)

## Cut 0.44.0

It needs the multi-axis stage of Pathplanner V2 and the G-code reader for rotary words, both in 0.38.0.

- Train 44-01 (safety): Rotary Flow (in this order) [multi-axis] (7)
- Train 44-02 (safety): Rotary Guided and Parallel, Swarf, 5-axis playback [simulation, multi-axis] (7)
- Train 44-03 (safety): Multi-axis: rotary-chain solver and read-back [simulation, G-code] (2)

## Cut 0.45.0

It joins turning (0.42.0) and multi-axis (0.44.0), so it comes after the two.

- Train 45-01 (safety): Mill-turn: C axis, second spindle, two turrets [G-code, turning] (3)

## Cut 0.46.0

A new post is only as good as the operations under it: turning, sheet cutting, multi-axis and mill-turn come first.

- Train 46-01 (safety): New posts: lathes [G-code] (8)
- Train 46-02 (safety): New posts: controls for mill and lathe [G-code] (8)
- Train 46-03 (safety): New posts: mills 1 [G-code] (6)
- Train 46-04 (safety): New posts: mills 2 [G-code] (6)
- Train 46-05 (safety): New posts: mills 3 [G-code] (6)
- Train 46-06 (safety): New posts: plasma, laser and waterjet tables [G-code] (7)
- Train 46-07 (safety): New posts: routers and EDM, then the umbrella [G-code] (6)

## Cut 0.47.0

The agent surface follows what shipped, so it comes when the operations stand.

- Train 47-01: External agents and script mode [app, MCP] (2)

## Cut 0.48.0

It serves the team and the first install of a new user. It is last because it collects what the cuts before changed.

- Train 48-01: Packages for each platform, records, architecture tracker [build] (7)

## Later: in no cut yet

Open issues that no cut has, by subject, then by priority, then the oldest first. Parked issues are not worked. An issue gets a cut when the plan of the next cut is written.

- Path kernel and 2D milling (41, and 30 parked)
- Safe G-code for the common controls (22, and 18 parked)
- Simulation and verify that tell the truth (39, and 16 parked)
- Finish a job in the app: import, setup, workspace (14, and 32 parked)
- 3D pocket and finish (9, and 8 parked)
- Turning and mill-turn (10, and 2 parked)
- Multi-axis and rotary (7, and 10 parked)
- MCP, scripting and AI (1, and 4 parked)
- Release, CI and process (5, and 11 parked)
- No subject yet (5, and 2 parked)

## When a cut is done

- Each issue with the label of the cut is closed, moved to a later cut, or stands under Known issues.
- No open P1 is in the cut without a line under Known issues.
- The release gate is green on the head of the release branch.
- The release pull request has a clean counted review.
- A person or the maintainer session opened the built web app in a real browser.
