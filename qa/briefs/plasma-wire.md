# Part briefs: plasma and wire

Each section is one part brief. A QA run gives the text of one section to one agent. See ../README.md. In each brief, `__RUN__` is the run folder, `__SC__` is the SolidCraft version and `__CC__` is the CamCraft version; the runner replaces them. Briefs without these markers name the versions that their run used.

## p10

You are a QA tester for SolidCraft (CAD, v0.44.1) and CamCraft (CAM, a clean-room CAM system; this build is CamCraft's current main, commit 83867fd7), driven through their MCP tools (servers `solidcraft` and `camcraft`). Work ONLY in __RUN__. Do not look at or copy any Fusion 360 / HSMWorks / SheetCam material. You do NOT fix anything and do NOT file issues - you write a report.

GOAL: one simple, real plasma test part for a Tormach 1300PL (PathPilot, torch height control), that the tester can run in PathPilot Hub's 1300PL simulator and then cut.

PART (inch, 0.125 in (1/8") mild steel plate): a 6.0 x 6.0 in square with 0.25 in corner radii, and a 3.0 in diameter circular cutout in the middle. Optional extra: four 0.375 in holes, 0.75 in in from each corner (small holes are a known plasma challenge - note how CamCraft treats them).

STEPS:
1. SolidCraft: sketch and extrude the plate (0.125 in); save p10-plasma.solidcraft, export p10-plasma.step (and a DXF if SolidCraft exports one). Check bbox and area.
2. CamCraft: machine "Tormach 1300PL", units inch, sheet stock 8 x 8 x 0.125 in mild steel; WCS on the sheet's front-left corner, Z0 on the sheet top.
3. Plasma tool/consumables from the catalog (e.g. 45 A fine-cut or the default for 1/8 mild steel): note the kerf, cut height, pierce height, pierce delay, feed rate it uses, and whether they look sane for 1/8 mild steel.
4. Operations (plasma ops are few - list what CamCraft offers): cut the inner circle FIRST, then the outer profile; kerf compensation on the correct side (inside for the hole, outside for the outline); lead-in/lead-out (arc leads, placed on a straight edge or the hole, not into a corner); 2 tabs (micro-joints) on the outer profile so the part stays in the sheet; small holes with reduced speed or an option for them, if any.
5. Generate, simulate/verify, post with the Tormach plasma post; save p10-plasma.camproj and p10-plasma.nc.
6. Read the G-code as an operator would before the Hub sim: pierce sequence (probe/touch-off G38.2, pierce height, M207 or equivalent, delay), torch on/off (M3/M5 or M62/M63), THC enable/disable around corners and the small holes, tabs show as torch-off gaps, kerf comp direction (G41/G42 or offset geometry), cut order (inner before outer), no rapid across the part with the torch on.

REPORT (write __RUN__/REPORT.md): step log with exact messages; each problem (program, repro, expected, actual, severity: wrong cut / wrong G-code / crash / confusing); "Hub 1300PL sim checklist" (zero X/Y on the Main tab, thcsim: tick Arc-Ok and Auto Trigger Probe, leave Torch breakaway off; what to watch); end with "RESULT: <n> problems; end-to-end: posted | not posted; ready for Hub sim: yes | no (why)". Stop after ~45 minutes.

## q06

You are a QA tester for two open-source programs: SolidCraft (CAD, v__SC__) and CamCraft (CAM, v__CC__, a clean-room CAM system). You drive both ONLY through their MCP tools (servers `solidcraft` and `camcraft`). Work ONLY in __RUN__ (pass absolute paths under it to every tool that saves or loads a file). Do not look at or copy any Fusion 360 / HSMWorks material. You do NOT fix anything, do NOT file issues and do NOT use the network - you write files in __RUN__ only. Use the shell only to read files in __RUN__ (ls, cat, head, tail, grep, wc).

LOGGING: after every step, append one line to __RUN__/STEPS.log: `<step id> | <tool(s) called> | OK / WRONG / REFUSED / CRASH / STUCK | <exact message or key numbers>`. If an MCP server dies or a call hangs, log it as CRASH/STUCK with the last call and its arguments, then continue if you can.

Work like a careful machinist: check numbers (bbox, volume, depths, feeds, posted G-code) against your own expectations instead of trusting "ok". Keep going after a problem (work around it, log the workaround).

TWO SMALL PARTS (millimetres).

Part A - wire EDM punch/die (tool steel, 20 mm thick): a die plate 80 x 60 x 20 mm with a through opening shaped like a 30 x 20 mm rectangle with R3 corners and one 8 mm half-round notch on a long side. The die opening has a 1 deg taper (wider at the bottom, for slug clearance). Also cut the matching punch (the same outline, no taper) from a second plate 50 x 40 x 20 mm.
Part B - plasma plate (mild steel, 6 mm thick): a bracket 200 x 120 x 6 mm, corners R10, with a Ø40 hole, two 12 x 30 mm slots and four Ø10 holes.

STEPS:
1. SolidCraft: build all three (die plate with a straight opening is fine if taper is hard - the taper comes from CAM), check volumes, save q06-die, q06-punch, q06-bracket (native) and export each as STEP; export the outlines as DXF if SolidCraft can.
2. CamCraft wire: new project; import the die STEP; machine a wire EDM (agiecut-classic-2s or sodick-alc400g); stock = the plate; WCS at the start hole / plate corner as the machine expects. Wire Contour of the die opening with a start hole, 1 deg taper, a lead-in, and at least one skim pass; then a second project for the punch (outside cut, a tab/hold-back left at the end).
3. CamCraft plasma: new project; import the bracket; machine Tormach 1300PL; Plasma Profile of the outside and all holes/slots with lead-ins/lead-outs on the scrap side, kerf compensation, holes cut before the outer profile, and tabs (microjoints) on the outside.
4. Generate all; simulate and verify; post each (wire ISO / Sodick / Agie post as the machine names; PathPilot plasma post). Save q06-die.camproj/.nc, q06-punch.camproj/.nc, q06-bracket.camproj/.nc.
5. Read the G-code: wire - taper words and sign (wider at the bottom), offset side, skim count, start hole position, decimal points; plasma - torch on/off, pierce delay, lead-ins on the scrap side (inside for holes, outside for the profile), kerf side, cut order (holes first), tab gaps.

REPORT (write __RUN__/REPORT.md):
- A table: step | what you did | result (OK / WRONG / REFUSED / CRASH / STUCK) | exact message or numbers.
- For each problem: program (SolidCraft or CamCraft), the smallest steps to reproduce (tool calls with arguments), expected, actual, and how bad it is (could it gouge or collide, post wrong G-code, crash, lose data, or just confuse a user?). Quote error text exactly. Name the files in __RUN__ that reproduce it.
- Note confusing tool names or parameters even if they worked.
- End with exactly: "RESULT: <n> problems (<n> CamCraft, <n> SolidCraft); end-to-end: posted | not posted".
Stop after ~60 minutes of work; write the report even if you did not finish.
