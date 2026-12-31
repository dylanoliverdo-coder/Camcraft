# CamCraft roadmap: the subject areas

These are the subject areas of the roadmap of before 2026-12-27, with the reason and the exit criteria of each. The roadmap itself is planned by cut now: [ROADMAP.md](ROADMAP.md). An exit criterion here says when a subject is good enough for a user. It gives no order of work.

## 1. Path kernel and 2D milling

This area makes correct, gouge-free toolpaths for everyday 2D and 2.5D jobs, on one path kernel (Pathplanner V2, #4023). The jobs are Pocket, Contour, Face, Drill, Slot, Chamfer, Bore and Thread. The order changed on 2026-12-22. First, land the fixes that are in review. Then do the V2 steps 1 to 10: land the V2 work that is in review, wire V2 through the application, give 2D Contour, 2D Pocket, 2D Adaptive and 2D Offset each feature of today, move the other phase-1 kinds, then move each other family. The open 2D safety defects and the refusals of the old planners come after these steps. Each open P1 and P2 is still picked first. A V2 path stays behind DEBUGGING V2 PATHS, which is off by default. A V2 path is not posted until the maintainer switches its kind.

**Path kernel V2 order, all families.** The maintainer decided on 2026-12-22 that the V2 work of all families is in this area (record on #4023). Step 1: the V2 work in review. Step 2: application wiring. Step 3: the four kinds of #4895. Step 4: the other 2D phase-1 kinds. Step 5: 3D Pocket. Step 6: Drill, Probe, Center Punch and the sheet profiles. Step 7: turning. Step 8: 3D Finish and Deburr. Step 9: wire and sinker EDM. Step 10: multi-axis and rotary. Each step is one milestone below.

**Why here.** A machinist buys a CAM program for 2D pockets, contours and holes first. A gouge or a wrong plunge here hurts the most users. The path kernel (#4023, #4878 to #4881) blocks the 3D, lathe, multi-axis and sheet areas. It must land before any of those areas.

**Exit criteria**

- [ ] A 2D pocket with two islands and a helix entry generates, simulates with zero gouge findings and posts for Haas, Fanuc and LinuxCNC without a manual edit.
- [ ] A 2D contour with tabs and a stated start point generates, and the tabs stand at the stated height above Bottom Z.
- [ ] Drilling top-face holes on a model whose top is below the stock top posts the correct R plane and depth.
- [ ] Every pocket entry that has no room for a ramp or helix is refused or pre-drilled; no axial plunge into solid posts with only a note.
- [ ] The fig8 and lobe pockets with Inside, Outside and Auto start generate a complete path on the kernel with no crossing warnings.
- [ ] The path kernel side branch is merged to main behind the planner setting and the post-merge gate stays under its time limit.
- [ ] Each 2D operation (Offset, Face, Contour, Circular, Bore, Thread, Trace, Engrave, Chamfer, Drill) can be planned on the kernel behind the setting and the four controls of #4895 pass as law tests on the kernel.

## 2. Safe G-code for the common controls

The posts that ship today write correct, guarded G-code. They are Haas, Fanuc, Mazak, Doosan, Heidenhain, Siemens, LinuxCNC and the Tormach mill, Mach3 and Mach4. The app reads each posted program back. It checks the program against the toolpath. Machine limits are enforced: tool numbers, slide stroke and feed.

**Why here.** Correct toolpaths are worthless if the post writes a wrong cycle. The same holds for a tool change without a retract, or a move past the slide. The read-back check (#5761 to #5765) is the last line of defence for every later area. It comes right after the 2D core.

**Exit criteria**

- [ ] Every NC file saved from the app passes the post read-back check, or the save is refused with the failing line number.
- [ ] A tool number above the machine's limit, a move past a stated slide stroke and a feed above the machine rating are refused at post time for every shipped machine file.
- [ ] No shipped post changes tool without a Z retract (G49/G28 or equivalent) before the tool change.
- [ ] Haas, Fanuc, Mazak and Doosan rigid tapping and canned cycles after a probe post in the order the maker manual states.
- [ ] Heidenhain posts inch documents and writes no F0 or Q200=0.
- [ ] Opening a saved project and posting again gives byte-identical output.
- [ ] A fresh operation does not write M8 unless the user picked coolant.

## 3. Simulation and verify that tell the truth

Stock simulation, the gouge gate, the shank and holder law and the fixture check must catch every real collision. They must also stop refusing safe programs. After that, external NC files can be played and checked.

**Why here.** A machinist trusts the green verify light. A missed rapid through stock, or a false refusal, breaks that trust. This area follows the posts because the read-back check feeds it. It must be right before 3D and multi-axis add harder cases.

**Exit criteria**

- [ ] A rapid through remaining raw stock is flagged in both app and external NC simulation.
- [ ] A shank or holder buried in stock above the flutes is flagged, and a leaning move that clears the part is not.
- [ ] The fixture check includes the spindle housing and the Cycle 32 deviation, and its verdict updates when a fixture moves.
- [ ] A drill after a Face, a tap into a gap under a lug and a G41/G42 program simulate without a false refusal.
- [ ] A freed slug or core is reported instead of a silent ok.
- [ ] An external G-code file from Haas or Fanuc can be loaded and played against the project stock.

## 4. Finish a job in the app: import, setup, workspace

A user imports a STEP, DXF or native CAD model. The user sets up the machine and the stock. Then the user reaches Generate, Simulate and Post with no dead end. The revD workspace and the user guide describe what ships.

**Why here.** Once output is safe, the next loss is a user who cannot get a model in. Or a user who cannot find a command. This area comes before the breadth areas. 3D, turning and sheet work all start with the same import and setup screens.

**Exit criteria**

- [ ] Changing the machine mode tab warns and replaces the post and the unfit operations, never silently.
- [ ] Every ribbon command is reachable at 1024 px width.
- [ ] A valid Fusion STEP, a degree 8x7 B-spline STEP and a 3.7 MB rotor STEP import as solids within the import bound.
- [ ] A STEP with a units question imports after one answer, also when two files are dropped.
- [ ] A project saved after Generate reopens with current, not stale, operations.
- [ ] The browser build offers the same exports as the desktop.
- [ ] Every feature merged since v0.28.0 has a user guide page.

## 5. 3D pocket and finish

3D Pocket (rings and Adaptive) and 3D Finish (waterline, parallel, scallop and the other kinds) rough and finish mould and part surfaces. They must do this without plunges, silent fallbacks or unreported rest stock. The path kernel work of this family is in area 1 since 2026-12-22.

**Why here.** 3D work is the first breadth step a mill shop needs after 2D. It depends on the kernel, the posts and verify being right. The path kernel work of this family is in area 1 since 2026-12-22.

**Exit criteria**

- [ ] A mould core roughs with 3D Pocket Adaptive in under 2 minutes and reports any fallback to rings.
- [ ] No 3D Pocket pass-end lift or first pass runs through stock, and verify catches it if it does.
- [ ] Rest slivers the tool could reach are cut or reported.
- [ ] A waterline finish with a refused ramp entry is refused, never plunged.
- [ ] 3D Finish with an area runs after drilling operations without running out of memory.
- [ ] A flat-bottom drill and a fillet finish with a flat end mill can be defined and used.

## 6. Turning and mill-turn

Lathe jobs cover face, turn, groove, bore, thread and part-off. They post verified code for Tormach, LinuxCNC and Fanuc lathes. Part-in-spindle and sub-spindle setups can be programmed without hand edits. The path kernel work of this family is in area 1 since 2026-12-22.

**Why here.** Turning is the second machine family most shops own. It needs its own posts and tool models. It reuses the core. Its unverified G76 and collet checks are safety items. So it comes before the advanced areas.

**Exit criteria**

- [ ] A face, turn, drill and thread part on a Tormach 8L posts code that runs on PathPilot without a manual edit.
- [ ] Fanuc G76 threading passes match the stated thread depth and stop clear of the shoulder.
- [ ] The collet nose and gang tool blocks are checked for collisions in part-in-spindle setups.
- [ ] A part-in-spindle setup is made from the UI, not by editing the project file.
- [ ] A plain LinuxCNC lathe post exists and passes its air-cut test.
- [ ] Tapered threads and oil grooves can be cut.

## 7. Sheet cutting, nesting and EDM

The area covers plasma, laser and waterjet profiles. It covers nesting of many parts on a sheet. It covers wire and sinker EDM posts. Those posts must accept the ordinary words of their controls.

**Why here.** Profile cutting and EDM serve a separate set of shops. The mill core must be right first. Its kernel sheet recipes (#4907 to #4914) are in area 1 since 2026-12-22.

**Exit criteria**

- [ ] A DXF plate with holes cuts on plasma, laser and waterjet with pierce data for each process.
- [ ] Rapids never cross freed parts on a nested sheet.
- [ ] Twenty DXF parts with quantities nest on sheets and post as one job.
- [ ] Waterjet profiles get a 2D verify before posting.
- [ ] Sodick and Charmilles wire posts accept condition ids C1/C2 and wire offsets above G59.
- [ ] Every EXAMPLE condition warning shows in the app, not only in a program comment.

## 8. Multi-axis and rotary

3+2 indexing, 4th-axis rotary strategies, 5-axis contour and swarf, and multi-axis deburr must generate, verify and post. They must work on the common trunnion and rotary machines. The path kernel work of this family is in area 1 since 2026-12-22.

**Why here.** Multi-axis is the advanced tier. It has fewer buyers and the hardest checks. It leans on every earlier area. Its open safety items are taken at once through the P1 exception. These are the kinematics mismatch, and the deburr that cuts 28 percent and says ok.

**Exit criteria**

- [ ] A 3+2 job on a Haas TR trunnion and on a non-RTCP AC trunnion posts and verifies.
- [ ] Multi-axis deburr on a closed loop cuts the whole loop or reports what it skipped.
- [ ] A 5-axis contour through a window cuts the window.
- [ ] Rotary Offset and Rotary Contour accept picked faces and a drum with a wrapped pocket.
- [ ] The same wrapped-catalog NC is byte-identical on two build hosts.
- [ ] Simulated rotary moves follow the posted path, not a long swing.

## 9. More machines and posts

This area adds new posts and machine files. They cover controls that have none today. Examples are Okuma, Brother, Hurco, Fagor, ProtoTRAK, routers and hobby machines. It also adds air-cut test kits for shop checks.

**Why here.** Each new post widens the market but serves few users. The shipped posts must be safe first, which is area 2. A new post only makes sense on a toolpath and verify base that already holds.

**Exit criteria**

- [ ] Okuma OSP, Brother Speedio, Hurco WinMax and Fagor 8055 mill posts exist and pass an air-cut kit.
- [ ] UCCNC, WinCNC and Weihong NK105 router posts exist.
- [ ] Every new post has a machine file with tool limit and slide stroke stated.
- [ ] Each new post is listed with its support tier in the post picker.

## 10. MCP, scripting and AI

Every shipped command gets an MCP tool and a skill row. Scripts drive the open window. The in-app chat and the external MCP client become safe to switch on.

**Why here.** The agent surface follows what shipped (P5). It adds no value to a machinist until the core is right. The external MCP trust switch (#5179) has no caller yet. So it is safe to leave until this area.

**Exit criteria**

- [ ] Every command in the ribbon has an MCP tool and a row in the agent skill.
- [ ] An agent can import a native CAD file with units, set the post and pick the stock source.
- [ ] Scripts run against the open window and can add optional stops.
- [ ] External MCP servers run only after the user's approval, and the trust switches are enforced.

## 11. Release, CI and process

Release packaging must install on every platform. Gates must be fast and must not flake. Cuts must take hours, not days. Process rules must match the skills.

**Why here.** This area serves the team, not the machinist. So it is last as a planned area. A red main or a broken release still jumps the queue. The triage rule takes it at once. It never waits for its turn.

**Exit criteria**

- [ ] Every file of a published release installs and starts, and the browser app at /app/ starts after each cut.
- [ ] The Windows quick gate is green at clippy -D warnings.
- [ ] The post-merge batch finishes under its time limit on the slowest runner.
- [ ] A cut from cut line to tag takes under 3 hours.
- [ ] No skill carries a copy of an AGENTS.md rule table.
