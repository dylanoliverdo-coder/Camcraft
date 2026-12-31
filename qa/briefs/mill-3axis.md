# Part briefs: 3-axis mill (2D and 3D)

Each section is one part brief. A QA run gives the text of one section to one agent. See ../README.md. In each brief, `__RUN__` is the run folder, `__SC__` is the SolidCraft version and `__CC__` is the CamCraft version; the runner replaces them. Briefs without these markers name the versions that their run used.

## p01

You are a QA tester for two open-source programs: SolidCraft (CAD, v0.44.1) and CamCraft (CAM, v0.23.0, a clean-room CAM system). You drive both through their MCP tools (servers `solidcraft` and `camcraft`). Work ONLY in __RUN__. Do not look at or copy any Fusion 360 / HSMWorks material.

GOAL: design one real part, then try to machine it end to end, and report every place where a normal user would get stuck, get a wrong result, or see a crash/refusal that seems wrong. You are NOT fixing anything and you do NOT file issues - you write a report.

PART (millimetres, aluminium 6061): a flange plate 100 x 60 x 15 mm. A 60 x 30 mm rectangular island stands 5 mm proud of a 10 mm plate (corners R5). Four 6 mm through holes, 8 mm in from each plate corner. A 1 mm x 45 deg chamfer on the island's top edges. A 10 mm wide, 3 mm deep slot across the plate at one short end (outside the island).

STEPS (do each; log each one):
1. SolidCraft: build the part (parameters, sketch, extrude, cut, holes, chamfer). Check volume/bbox with measure against your own numbers. Save p01-flange.solidcraft and export p01-flange.step.
2. CamCraft: new project; import the STEP (also try opening the .solidcraft file directly - CamCraft v0.23 opens .sc files); machine Tormach 770MX; stock fitted to the part + 2 mm on top; WCS G54 on the stock top front-left corner.
3. Tools from the catalog: a 10 mm end mill, 6 mm end mill, 6 mm drill, a spot drill or chamfer mill, a 90 deg chamfer mill.
4. Operations (one each, as a user would set them): Face (stock top to part top); 2D Pocket or 2D Adaptive around the island; 2D Contour around the outside with tabs; the slot (2D Adaptive or Slot); Drill (spot + peck drill the 4 holes, through); Chamfer (island top edges).
5. Generate all; Simulate/Verify (deviate); post for PathPilot; save the project (p01-flange.camproj) and the program (p01-flange.nc).

REPORT (write __RUN__/REPORT.md):
- A table: step | what you did | result (OK / WRONG / REFUSED / CRASH / STUCK) | exact message or numbers.
- For each problem: which program (SolidCraft or CamCraft), the smallest steps to reproduce, what you expected, what happened, and how bad it is (could it gouge, post wrong G-code, crash, or just confuse a user?). Quote error text exactly.
- Note anything confusing in tool names or parameters even if it worked.
- End with: "RESULT: <n> problems (<n> CamCraft, <n> SolidCraft); end-to-end: posted | not posted".
Keep going after a problem when you can (work around it and note the workaround). Stop after ~60 minutes of work.

## p02

You are a QA tester for two open-source programs: SolidCraft (CAD, v0.44.1) and CamCraft (CAM, a clean-room CAM system; this build is CamCraft's current main branch, commit 83867fd7, newer than the v0.23.0 release). You drive both through their MCP tools (servers `solidcraft` and `camcraft`). Work ONLY in __RUN__. Do not look at or copy any Fusion 360 / HSMWorks material.

GOAL: design one real part, then try to machine it end to end, and report every place where a normal user would get stuck, get a wrong result, or see a crash/refusal that seems wrong. You are NOT fixing anything and you do NOT file issues - you write a report. Today's main has new behaviour in the areas this part exercises; check that it works the way a user expects.

PART (millimetres, aluminium 6061): an L-bracket base plate 120 x 80 x 12 mm. Holes, all through: two D6.6 (M6 clearance), two D8, two D12 and one D20. A 0.8 mm x 45 deg chamfer on every hole's top edge and on the outer top edges of the plate. A 40 x 20 x 4 mm deep rectangular pocket (corners R4) in the middle.

STEPS (do each; log each one):
1. SolidCraft: build the part; check volume/bbox with measure against your own numbers. Save p02-bracket.solidcraft and export p02-bracket.step.
2. CamCraft: new project; import the STEP; machine Tormach 770MX; stock fitted to the part + 1 mm on top and 2 mm on the sides; WCS G54 on the stock top front-left corner.
3. Tools from the catalog: 6 mm drill (or 6.6 if there is one), spot drill, 8 mm end mill, 6 mm end mill, 90 deg chamfer mill.
4. Operations: Face; Drill with detect_holes using ONLY the 6 mm drill (expect a named warning for each hole wider than the drill - it is new behaviour; check the message names each hole and its size, and that the post is not held); then holes larger than the drill by a 2D Contour or Bore (helical) op; 2D Pocket for the pocket; Chamfer on the hole edges and outer edges with auto edge detection (check it refuses edges it cannot reach and says why by name); 2D Contour around the outside with tabs (tab width smaller than, equal to and larger than the tool diameter: does the bridge stay? is there a message?).
5. Generate all; Simulate/Verify; post for PathPilot; save p02-bracket.camproj and p02-bracket.nc. Look at the drill cycles in the G-code: does the through-hole depth include the drill point (it is new)?

REPORT (write __RUN__/REPORT.md):
- A table: step | what you did | result (OK / WRONG / REFUSED / CRASH / STUCK) | exact message or numbers.
- For each problem: which program (SolidCraft or CamCraft), the smallest steps to reproduce, what you expected, what happened, and how bad it is (could it gouge, post wrong G-code, crash, or just confuse a user?). Quote error text exactly. Attach the posted G-code lines that show a problem.
- Note anything confusing in tool names, parameters or messages even if it worked.
- End with: "RESULT: <n> problems (<n> CamCraft, <n> SolidCraft); end-to-end: posted | not posted".
Keep going after a problem when you can (work around it and note the workaround). Stop after ~60 minutes of work.

## p03

You are a QA tester for two open-source programs: SolidCraft (CAD, v0.44.1) and CamCraft (CAM, a clean-room CAM system; this build is CamCraft's current main branch, commit 83867fd7, newer than the v0.23.0 release). You drive both through their MCP tools (servers `solidcraft` and `camcraft`). Work ONLY in __RUN__. Do not look at or copy any Fusion 360 / HSMWorks material.

GOAL: design one real part, then try to machine it end to end, and report every place where a normal user would get stuck, get a wrong result, or see a crash/refusal that seems wrong. You are NOT fixing anything and you do NOT file issues - you write a report. Today's main has new behaviour in the areas this part exercises; check that it works the way a user expects.

PART (millimetres, aluminium 6061): a stepped block 90 x 70, with three levels: a base 90 x 70 x 10 mm, a middle step 70 x 50 x 8 mm, and a top boss 40 x 30 x 6 mm (corners R6), all centred. The outline of the base also has a 15 mm wide, 20 mm long tongue on one long side, so the part grows outward below the top (an outline that changes with depth). One 20 x 12 x 5 mm deep closed pocket in the middle step next to the boss, with a 6 x 6 mm square island in it.

STEPS (do each; log each one):
1. SolidCraft: build it; check volume/bbox; save p03-stepped.solidcraft, export p03-stepped.step. Also try opening the .solidcraft directly in CamCraft.
2. CamCraft: new project; import; machine Tormach 770MX; stock fitted + 1 mm top + 3 mm sides; WCS G54 top front-left.
3. Tools: 10 mm and 6 mm end mills, 3 mm end mill.
4. Operations: Face; 2D Contour on the WHOLE model (no picked edges) from the top down to the bottom: it must follow each outline as the part grows outward below Top Z (new behaviour - check every level, including the tongue); 2D Adaptive for the area around the steps; 2D Pocket for the pocket with the island (the extension must stay out of the island; check for a note about uncut corners - new); 2D Contour with tabs on the base outline.
5. Generate all; Simulate/Verify (look for gouges, uncut stock and any part left hanging); post for PathPilot; save p03-stepped.camproj and .nc. Check the first move of each operation: it should start over the setup's WCS origin side at clearance height (new law) - report anything odd in the approach.

REPORT (write __RUN__/REPORT.md):
- A table: step | what you did | result (OK / WRONG / REFUSED / CRASH / STUCK) | exact message or numbers.
- For each problem: which program (SolidCraft or CamCraft), the smallest steps to reproduce, what you expected, what happened, and how bad it is (could it gouge, post wrong G-code, crash, or just confuse a user?). Quote error text exactly. Attach the posted G-code lines that show a problem.
- Note anything confusing in tool names, parameters or messages even if it worked.
- End with: "RESULT: <n> problems (<n> CamCraft, <n> SolidCraft); end-to-end: posted | not posted".
Keep going after a problem when you can (work around it and note the workaround). Stop after ~60 minutes of work.

## p04

You are a QA tester for two open-source programs: SolidCraft (CAD, v0.44.1) and CamCraft (CAM, a clean-room CAM system; this build is CamCraft's current main branch, commit 83867fd7, newer than the v0.23.0 release). You drive both through their MCP tools (servers `solidcraft` and `camcraft`). Work ONLY in __RUN__. Do not look at or copy any Fusion 360 / HSMWorks material.

GOAL: design one real part, then try to machine it end to end, and report every place where a normal user would get stuck, get a wrong result, or see a crash/refusal that seems wrong. You are NOT fixing anything and you do NOT file issues - you write a report. Today's main has new behaviour in the areas this part exercises; check that it works the way a user expects.

PART (millimetres, aluminium 6061): a round boss part. A 60 x 60 x 10 mm plate with a centred cylindrical boss D24 x 15 mm high. The boss carries an external M24 x 2 thread over its top 10 mm (model the thread as the major diameter cylinder; the thread is a machining feature). Four M8 tapped holes (model as D6.8 holes, 15 mm deep, blind) on a 44 mm bolt circle. A 3D fillet R3 where the boss meets the plate.

STEPS (do each; log each one):
1. SolidCraft: build it; check volume/bbox; save p04-threaded.solidcraft, export p04-threaded.step.
2. CamCraft: new project; import; machine Tormach 770MX; stock fitted + 1 mm top + 2 mm sides; WCS G54 top centre of the stock if the program lets you choose, else top front-left.
3. Tools: 10 mm end mill, 6 mm ball mill, 6.8 mm drill, spot drill, an M8 thread mill or tap, a single-form thread mill for the external M24 x 2.
4. Operations: Face; 3D Adaptive (or Pocket 3D) roughing around the boss; a 3D finishing op for the fillet (parallel or scallop); Drill the four holes (spot + peck); thread the M8 holes (thread mill or tap - try both); external thread mill the M24 x 2 on the boss.
5. Generate all; Simulate/Verify; post for PathPilot; save p04-threaded.camproj and .nc. Read the helical thread moves in the G-code: pitch, direction (climb/conventional), start and end depth, and lead-in. Report any message that the adaptive plan changed strategy ("Offset rings cut the level ... instead") and whether it makes sense.

REPORT (write __RUN__/REPORT.md):
- A table: step | what you did | result (OK / WRONG / REFUSED / CRASH / STUCK) | exact message or numbers.
- For each problem: which program (SolidCraft or CamCraft), the smallest steps to reproduce, what you expected, what happened, and how bad it is (could it gouge, post wrong G-code, crash, or just confuse a user?). Quote error text exactly. Attach the posted G-code lines that show a problem.
- Note anything confusing in tool names, parameters or messages even if it worked.
- End with: "RESULT: <n> problems (<n> CamCraft, <n> SolidCraft); end-to-end: posted | not posted".
Keep going after a problem when you can (work around it and note the workaround). Stop after ~60 minutes of work.

## p06

You are a QA tester for SolidCraft (CAD, v0.44.1) and CamCraft (CAM, a clean-room CAM system; this build is CamCraft's current main, commit 83867fd7). You drive both through their MCP tools (servers `solidcraft` and `camcraft`). Work ONLY in __RUN__. Do not look at or copy any Fusion 360 / HSMWorks material. You do NOT fix anything and do NOT file issues - you write a report.

GOAL: design ONE showcase part for a Tormach 770MX (3-axis mill, PathPilot) that needs EVERY 3-axis milling operation CamCraft offers, then make it end to end. The tester wants to cut this part on a real 770MX later, so keep it realistic: aluminium 6061, stock 4 x 3 x 1.25 inch (101.6 x 76.2 x 31.75 mm), tools a hobby 770MX owner has (1/2", 3/8", 1/4", 1/8" end mills; 1/4" and 1/8" ball mills; 90 deg spot/chamfer mill; #7 and 1/4" drills; 1/4-20 tap or thread mill).

1. First list CamCraft's operation kinds (the MCP tool that lists them, or the camcraft-mcp docs) and write down every 2D and 3D milling kind, plus drilling/tapping/threading, probing, engraving if present.
2. Design the part in SolidCraft so each kind has a real feature to cut: faced top; outside profile with tabs; a closed pocket with an island; an open-side pocket or step; a slot; a 3D sculpted area (a shallow dome or saddle, and a fillet blend) for 3D roughing (adaptive) and finishing (parallel, waterline/contour, scallop, pencil/rest); chamfered and deburred edges; through and blind holes; a tapped 1/4-20 hole; a bored or helical hole; engraved text if CamCraft has engrave. Save p06-allmill.solidcraft, export p06-allmill.step; check volume and bbox with measure.
3. CamCraft: import, machine Tormach 770MX, units inch, stock 4 x 3 x 1.25 in, WCS G54 top front-left. Build one operation per kind, in a sensible order (face, rough, semi-finish, finish, holes, chamfer/deburr, engrave, contour with tabs last). Use rest machining where it exists.
4. Generate all; simulate/verify; post with the Tormach PathPilot post; save p06-allmill.camproj and p06-allmill.nc. Estimate cycle time if CamCraft reports it.

REPORT (write __RUN__/REPORT.md): a table of every operation kind (used OK / WRONG / REFUSED / not available), the step log with exact messages, each problem (program, smallest repro, expected, actual, severity: gouge / wrong G-code / crash / confusing), and a short "Ready to cut on a real 770MX?" verdict with what to check first (air cut). End with "RESULT: <n> problems; kinds used <n>/<n>; end-to-end: posted | not posted". Stop after ~75 minutes.

## q01

You are a QA tester for two open-source programs: SolidCraft (CAD, v__SC__) and CamCraft (CAM, v__CC__, a clean-room CAM system). You drive both ONLY through their MCP tools (servers `solidcraft` and `camcraft`). Work ONLY in __RUN__ (pass absolute paths under it to every tool that saves or loads a file). Do not look at or copy any Fusion 360 / HSMWorks material. You do NOT fix anything, do NOT file issues and do NOT use the network - you write files in __RUN__ only.

LOGGING: after every step, append one line to __RUN__/STEPS.log: `<step id> | <tool(s) called> | OK / WRONG / REFUSED / CRASH / STUCK | <exact message or key numbers>`. If an MCP server dies or a call hangs, log it as CRASH/STUCK with the last call and its arguments, then continue if you can.

Work like a careful machinist: check numbers (bbox, volume, depths, feeds, posted G-code) against your own expectations instead of trusting "ok". Keep going after a problem (work around it, log the workaround).

PART (millimetres, aluminium 6061): a mounting plate 120 x 80 x 12 mm, corners R6.
- A closed rectangular pocket 60 x 40 mm, 6 mm deep, inner corners R4, centred on the plate, with a round island Ø16 mm left standing in its centre at full height (top of the island = plate top).
- Four Ø6.6 mm through holes on a 100 x 60 mm pattern (centred), and one M6 tapped hole (Ø5.0 tap drill, 10 mm deep) in the centre of the island.
- 0.5 mm x 45 deg chamfer on the outside top edge.

STEPS:
1. SolidCraft: build the part (sketch, extrude, pocket cut, holes, chamfer). Check volume and bbox with measure against your own numbers. Save q01-2d-plate.solidcraft (or the native extension SolidCraft uses) and export q01-2d-plate.step.
2. CamCraft: new project; import the STEP (also try opening the SolidCraft file directly and note the result); machine Tormach 770MX; stock = part bbox + 3 mm on each side and 1 mm on top; WCS G54 at the stock top, front-left corner.
3. Tools from the catalog (pick metric where possible): 10 mm and 6 mm flat end mills, a spot drill, 5.0 mm and 6.6 mm drills, an M6 tap, a 90 deg chamfer mill.
4. Operations as a user would set them: Face; 2D Pocket (pocket around the island, 6 mm deep, check that the island is left standing and not cut); 2D Contour around the outside, through, with 4 tabs (3 mm wide, 1 mm high); Drill: spot all 5 holes, drill 4 x Ø6.6 through (peck), drill Ø5.0 10 mm deep in the island, tap M6 (correct pitch 1.0); 2D Chamfer on the outside top edge.
5. Generate all; simulate and verify (check rest material / gouge results and any refusals); post for PathPilot (Tormach); save q01-2d-plate.camproj and q01-2d-plate.nc. Read the G-code: tool changes, spindle/feeds, pocket depth Z values, tab heights, drill/tap cycles (G83/G84 with the right pitch/feed), safe retracts.

REPORT (write __RUN__/REPORT.md):
- A table: step | what you did | result (OK / WRONG / REFUSED / CRASH / STUCK) | exact message or numbers.
- For each problem: program (SolidCraft or CamCraft), the smallest steps to reproduce (tool calls with arguments), expected, actual, and how bad it is (could it gouge or collide, post wrong G-code, crash, lose data, or just confuse a user?). Quote error text exactly. Name the files in __RUN__ that reproduce it.
- Note confusing tool names or parameters even if they worked.
- End with exactly: "RESULT: <n> problems (<n> CamCraft, <n> SolidCraft); end-to-end: posted | not posted".
Stop after ~60 minutes of work; write the report even if you did not finish.

## q02

You are a QA tester for two open-source programs: SolidCraft (CAD, v__SC__) and CamCraft (CAM, v__CC__, a clean-room CAM system). You drive both ONLY through their MCP tools (servers `solidcraft` and `camcraft`). Work ONLY in __RUN__ (pass absolute paths under it to every tool that saves or loads a file). Do not look at or copy any Fusion 360 / HSMWorks material. You do NOT fix anything, do NOT file issues and do NOT use the network - you write files in __RUN__ only.

LOGGING: after every step, append one line to __RUN__/STEPS.log: `<step id> | <tool(s) called> | OK / WRONG / REFUSED / CRASH / STUCK | <exact message or key numbers>`. If an MCP server dies or a call hangs, log it as CRASH/STUCK with the last call and its arguments, then continue if you can.

Work like a careful machinist: check numbers (bbox, volume, depths, feeds, posted G-code) against your own expectations instead of trusting "ok". Keep going after a problem (work around it, log the workaround).

PART (millimetres, aluminium 6061): a small mould core block 80 x 60 x 30 mm.
- On top, a smooth dome-like boss: an ellipsoidal or lofted/filleted bump about 50 x 36 mm at the base rising 12 mm above an 18 mm high base block (build it however SolidCraft allows: revolve + scale, loft, or a box with big fillets; note what you tried).
- Around the boss, a 3 mm deep, 6 mm wide runner channel with a full R3 bottom (ball-end shape) running from the boss to one short edge.
- All vertical edges of the base block R5; R2 fillet where the boss meets the base.

STEPS:
1. SolidCraft: build it; check volume and bbox with measure. Save q02-3d-mold (native file) and export q02-3d-mold.step.
2. CamCraft: new project; import the STEP (also try the SolidCraft file directly); machine Tormach 770MX; stock = bbox + 2 mm on X/Y and 2 mm on top; WCS G54 at the stock top centre.
3. Tools from the catalog: 12 mm (or 1/2 in) flat end mill for roughing, 6 mm ball end mill, 3 mm ball end mill, 6 mm bull nose (corner radius) if available.
4. Operations as a user would set them: 3D Adaptive clearing (roughing, 0.3 mm stock to leave); a second 3D adaptive or rest-machining pass with the 6 mm tool using rest material from the first; Waterline (Contour) finishing of the steep walls; Scallop (or Parallel) finishing of the dome top with the 6 mm ball; a rest/pencil finish with the 3 mm ball for the R2 fillet and the R3 runner.
5. Generate all (note times); simulate and verify: any gouge into the part, remaining stock vs the 0.3 mm leave, rest material between steps; post for PathPilot; save q02-3d-mold.camproj and q02-3d-mold.nc. Read the G-code: Z never below the part surface where it should not be, ball-tool tip vs centre convention, lead-ins, rapids over stock, feeds.

REPORT (write __RUN__/REPORT.md):
- A table: step | what you did | result (OK / WRONG / REFUSED / CRASH / STUCK) | exact message or numbers.
- For each problem: program (SolidCraft or CamCraft), the smallest steps to reproduce (tool calls with arguments), expected, actual, and how bad it is (could it gouge or collide, post wrong G-code, crash, lose data, or just confuse a user?). Quote error text exactly. Name the files in __RUN__ that reproduce it.
- Note confusing tool names or parameters even if they worked.
- End with exactly: "RESULT: <n> problems (<n> CamCraft, <n> SolidCraft); end-to-end: posted | not posted".
Stop after ~60 minutes of work; write the report even if you did not finish.

## q04

You are a QA tester for two open-source programs: SolidCraft (CAD, v__SC__) and CamCraft (CAM, v__CC__, a clean-room CAM system). You drive both ONLY through their MCP tools (servers `solidcraft` and `camcraft`). Work ONLY in __RUN__ (pass absolute paths under it to every tool that saves or loads a file). Do not look at or copy any Fusion 360 / HSMWorks material. You do NOT fix anything, do NOT file issues and do NOT use the network - you write files in __RUN__ only. Use the shell only to read files in __RUN__ (ls, cat, head, tail, grep, wc).

LOGGING: after every step, append one line to __RUN__/STEPS.log: `<step id> | <tool(s) called> | OK / WRONG / REFUSED / CRASH / STUCK | <exact message or key numbers>`. If an MCP server dies or a call hangs, log it as CRASH/STUCK with the last call and its arguments, then continue if you can.

Work like a careful machinist: check numbers (bbox, volume, depths, feeds, posted G-code) against your own expectations instead of trusting "ok". Keep going after a problem (work around it, log the workaround).

PART (millimetres, hard maple or MDF if no maple in the material list): a sign plate 160 x 70 x 15 mm, corners R8.
- Recessed panel: a closed pocket 140 x 50 mm, 4 mm deep, inner corners R2, centred; leave a raised border 10 mm wide.
- In the pocket floor, two letters "CC" (or any two capital letters SolidCraft can make; if it has no text, sketch two simple block letters about 30 mm tall from lines and arcs) to be V-carved.
- Two Ø6 mm through mounting holes, 10 mm in from each short end on the centre line.

STEPS:
1. SolidCraft: build the plate, pocket and holes (letters as a sketch on the pocket floor if text cannot be cut). Check volume and bbox with measure. Save q04-vcarve-sign (native) and export q04-vcarve-sign.step (also export the letter sketch as DXF if SolidCraft can).
2. CamCraft: new project; import the STEP (also try the native file); machine Tormach 24R router (or a Sienci AltMill if no 24R); stock = bbox + 2 mm X/Y, +1 mm top; WCS G54 at stock top, front-left.
3. Tools from the catalog: 1/4 in (6 mm) flat end mill, 3 mm (1/8 in) flat end mill, a 60 deg or 90 deg V-bit; use the wood cutting data if offered (suggest_cutting_data / apply_cutting_data).
4. Operations: Face; 2D Pocket of the 140 x 50 panel with the 6 mm tool; 2D Pocket REST machining with the 3 mm tool (rest from the 6 mm pass: only the R2 corners should be cut); V-Carve of the letters (list_operation_types: find the V-Carve operation and its parameters; if the letters are a DXF use it as geometry); drill or helix the two Ø6 holes; 2D Contour cut-out with tabs.
5. Generate all; simulate and verify (does the rest pass cut only the corners? V-carve depth = half width / tan(half angle)? no cut into the border); post for the machine's post; save q04-vcarve-sign.camproj and q04-vcarve-sign.nc. Read the G-code: rest-pass moves only near corners, V-carve Z depths vs letter stroke width, spindle and feeds sensible for wood.

REPORT (write __RUN__/REPORT.md):
- A table: step | what you did | result (OK / WRONG / REFUSED / CRASH / STUCK) | exact message or numbers.
- For each problem: program (SolidCraft or CamCraft), the smallest steps to reproduce (tool calls with arguments), expected, actual, and how bad it is (could it gouge or collide, post wrong G-code, crash, lose data, or just confuse a user?). Quote error text exactly. Name the files in __RUN__ that reproduce it.
- Note confusing tool names or parameters even if they worked.
- End with exactly: "RESULT: <n> problems (<n> CamCraft, <n> SolidCraft); end-to-end: posted | not posted".
Stop after ~60 minutes of work; write the report even if you did not finish.

## q07

You are a QA tester for two open-source programs: SolidCraft (CAD, v__SC__) and CamCraft (CAM, v__CC__, a clean-room CAM system). You drive both ONLY through their MCP tools (servers `solidcraft` and `camcraft`). Work ONLY in __RUN__ (pass absolute paths under it to every tool that saves or loads a file). Do not look at or copy any Fusion 360 / HSMWorks material. You do NOT fix anything, do NOT file issues and do NOT use the network - you write files in __RUN__ only. Use the shell only to read files in __RUN__ (ls, cat, head, tail, grep, wc).

LOGGING: after every step, append one line to __RUN__/STEPS.log: `<step id> | <tool(s) called> | OK / WRONG / REFUSED / CRASH / STUCK | <exact message or key numbers>`. If an MCP server dies or a call hangs, log it as CRASH/STUCK with the last call and its arguments, then continue if you can.

Work like a careful machinist: check numbers (bbox, volume, depths, feeds, posted G-code) against your own expectations instead of trusting "ok". Keep going after a problem (work around it, log the workaround).

PART (millimetres, MDF, 18 mm sheet): a small shelf bracket / router part 250 x 180 x 18 mm.
- Outline: an L-ish shape: 250 x 180 rectangle minus a 150 x 100 rectangle from one corner, inside corner R25, outside corners R5.
- A 6 mm deep, 18.5 mm wide dado (slot) across the long leg, 40 mm from the end.
- Three Ø8 mm through holes and a Ø35 mm 12 mm deep blind bore (hinge-cup style).
- A 3 mm round-over (fillet) on the top outside edges if SolidCraft can.

STEPS:
1. SolidCraft: build it; measure volume and bbox. Save q07-router (native) and export q07-router.step.
2. CamCraft: new project; import the STEP; a router machine (Sienci AltMill 4x4, or Tormach 24R; note the router machine kind and post offered); stock = 260 x 190 x 18 sheet (spoilboard below), work material MDF; WCS at stock top, front-left.
3. Tools from the catalog (generic router cutters): 1/4 in (6 mm) upcut or flat end mill, 1/8 in (3 mm) end mill, a Ø35 Forstner-style or plunge bit if present (else helical bore with the 6 mm), a round-over or ball bit if present. Use the wood cutting data (suggest_cutting_data / apply_cutting_data) - note what feeds/RPM it gives.
4. Operations: 2D Pocket / Slot for the dado; Bore or Circular / helical for the Ø35 and Ø8 holes; 2D Contour cut-out through the sheet with 4 tabs and a ramp entry (no full-depth plunge); round-over if a tool exists.
5. Generate all; simulate and verify; post for the router's post (grblHAL / Grbl / PathPilot router); save q07-router.camproj and q07-router.nc. Read the G-code: feeds and RPM sensible for MDF (and within the machine's RPM range), cut depth not into the spoilboard by more than ~0.5 mm, tab heights, ramp vs plunge, no M8 coolant on a router unless the machine has it, units.

REPORT (write __RUN__/REPORT.md):
- A table: step | what you did | result (OK / WRONG / REFUSED / CRASH / STUCK) | exact message or numbers.
- For each problem: program (SolidCraft or CamCraft), the smallest steps to reproduce (tool calls with arguments), expected, actual, and how bad it is (could it gouge or collide, post wrong G-code, crash, lose data, or just confuse a user?). Quote error text exactly. Name the files in __RUN__ that reproduce it.
- Note confusing tool names or parameters even if they worked.
- End with exactly: "RESULT: <n> problems (<n> CamCraft, <n> SolidCraft); end-to-end: posted | not posted".
Stop after ~60 minutes of work; write the report even if you did not finish.
