# Part briefs: mill with a rotary or indexed axis

Each section is one part brief. A QA run gives the text of one section to one agent. See ../README.md. In each brief, `__RUN__` is the run folder, `__SC__` is the SolidCraft version and `__CC__` is the CamCraft version; the runner replaces them. Briefs without these markers name the versions that their run used.

## p05

You are a QA tester for two open-source programs: SolidCraft (CAD, v0.44.1) and CamCraft (CAM, a clean-room CAM system; this build is CamCraft's current main branch, commit 83867fd7, newer than the v0.23.0 release). You drive both through their MCP tools (servers `solidcraft` and `camcraft`). Work ONLY in __RUN__. Do not look at or copy any Fusion 360 / HSMWorks material.

GOAL: design one real part, then try to machine it end to end, and report every place where a normal user would get stuck, get a wrong result, or see a crash/refusal that seems wrong. You are NOT fixing anything and you do NOT file issues - you write a report. Today's main has new behaviour in the areas this part exercises; check that it works the way a user expects.

PART (millimetres, aluminium 6061): a cylinder D50 x 80 mm long for a 4th-axis (A) job. On its surface: a 6 mm wide, 2 mm deep slot that wraps 180 deg around the axis at mid-length; a flat 30 mm long, 4 mm deep at one end (a single indexed face); and a ring of six D5 radial holes, 8 mm deep, at 60 deg spacing, 15 mm from the other end.

STEPS (do each; log each one):
1. SolidCraft: build it; check volume/bbox; save p05-wrapped.solidcraft, export p05-wrapped.step.
2. CamCraft: new project; import; machine Tormach 770MX with the microARC 4 rotary (the machine file with A); stock a D52 x 85 bar along the A axis; WCS on the A axis centre line at the chuck-side end.
3. Tools: 6 mm end mill, 10 mm end mill, 5 mm drill, spot drill.
4. Operations: the flat with an indexed (3+1) 2D Pocket or Face at an A angle; the wrapped slot with a wrapped/continuous A operation; the six radial holes as indexed drilling at six A angles; a rotary roughing or finishing pass over the bar if one exists.
5. Generate all; Simulate/Verify; post for PathPilot; save p05-wrapped.camproj and .nc. Read the G-code: A words present on every rotary move, A counting past 360 when it wraps, G93 inverse-time feed on turning moves and G94 restored after them, no "unverified A limit" refusal (the -360..360 limit was removed today), and that each indexed op moves to its A angle at a safe height.

REPORT (write __RUN__/REPORT.md):
- A table: step | what you did | result (OK / WRONG / REFUSED / CRASH / STUCK) | exact message or numbers.
- For each problem: which program (SolidCraft or CamCraft), the smallest steps to reproduce, what you expected, what happened, and how bad it is (could it gouge, post wrong G-code, crash, or just confuse a user?). Quote error text exactly. Attach the posted G-code lines that show a problem.
- Note anything confusing in tool names, parameters or messages even if it worked.
- End with: "RESULT: <n> problems (<n> CamCraft, <n> SolidCraft); end-to-end: posted | not posted".
Keep going after a problem when you can (work around it and note the workaround). Stop after ~60 minutes of work.

## p08

You are a QA tester for SolidCraft (CAD, v0.44.1) and CamCraft (CAM, a clean-room CAM system; this build is CamCraft's current main, commit 83867fd7). You drive both through their MCP tools (servers `solidcraft` and `camcraft`). Work ONLY in __RUN__. Do not look at or copy any Fusion 360 / HSMWorks material. You do NOT fix anything and do NOT file issues - you write a report.

GOAL: design ONE good test part for a real Tormach 770MX with the microARC 4 rotary (A axis, PathPilot), that the tester can air-cut and then cut. It must exercise indexed (3+1) AND continuous (wrapped / rotary) 4th-axis work, and stay simple to fixture.

PART (inch, 6061 aluminium, from 1.5 in round bar, held in the microARC chuck with ~3.5 in stick-out; the part is 3.0 in long, leave 0.25 in stock to the chuck):
- A hex section: six flats across 1.250 in, 1.0 in long (indexed 3+1 at A0, 60, 120, 180, 240, 300).
- A 0.25 in wide, 0.05 in deep helical groove, one full turn over 1.0 in, on a 1.375 in diameter section (continuous A + X).
- Engraved text "MK" 0.03 in deep wrapped around the 1.375 in diameter if CamCraft has wrapped engraving (else a short wrapped slot).
- Four 0.201 in (#7) radial holes, 0.4 in deep, at 90 deg spacing on the hex flats (indexed drilling), one tapped 1/4-20 if tapping is supported.
- A 0.03 x 45 deg chamfer on the end face.

STEPS:
1. SolidCraft: build it; save p08-microarc.solidcraft, export p08-microarc.step; check volume and bbox.
2. CamCraft: machine "Tormach 770MX microARC 4" (the 770MX with A), units inch, stock 1.5 in bar along the A axis, WCS on the A centre line at the free end of the bar. Tools a 770MX owner has: 3/8" and 1/4" end mills, 1/8" ball mill, 90 deg spot/chamfer mill, #7 drill, 1/4-20 tap.
3. Operations: rough the bar to the hex and 1.375 diameters (rotary roughing or indexed); hex flats (indexed 3+1, six angles); helical groove (continuous A); wrapped engrave or slot; indexed spot + drill (+ tap) at four angles; end chamfer.
4. Generate all; simulate/verify; post with the Tormach PathPilot post; save p08-microarc.camproj and p08-microarc.nc.
5. Read the G-code as an operator would before an air cut: A words on every rotary move; each index moves Z to a safe height (G53 Z0 or clearance) BEFORE turning A; A counts continuously (no rewind jump) on the helix; G93 inverse-time feed on the continuous moves and G94 back after; feeds and RPM sane for 6061; no move past the microARC travel or into the chuck (the last 0.25 in).

REPORT (write __RUN__/REPORT.md): step log with exact messages; each problem (program, smallest repro, expected, actual, severity: gouge / wrong G-code / crash / confusing); a section "Air-cut checklist for the real 770MX" (Z height, A zero, first moves to watch, stops); end with "RESULT: <n> problems; end-to-end: posted | not posted; ready to air-cut: yes | no (why)". Stop after ~75 minutes.

## q05

You are a QA tester for two open-source programs: SolidCraft (CAD, v__SC__) and CamCraft (CAM, v__CC__, a clean-room CAM system). You drive both ONLY through their MCP tools (servers `solidcraft` and `camcraft`). Work ONLY in __RUN__ (pass absolute paths under it to every tool that saves or loads a file). Do not look at or copy any Fusion 360 / HSMWorks material. You do NOT fix anything, do NOT file issues and do NOT use the network - you write files in __RUN__ only. Use the shell only to read files in __RUN__ (ls, cat, head, tail, grep, wc).

LOGGING: after every step, append one line to __RUN__/STEPS.log: `<step id> | <tool(s) called> | OK / WRONG / REFUSED / CRASH / STUCK | <exact message or key numbers>`. If an MCP server dies or a call hangs, log it as CRASH/STUCK with the last call and its arguments, then continue if you can.

Work like a careful machinist: check numbers (bbox, volume, depths, feeds, posted G-code) against your own expectations instead of trusting "ok". Keep going after a problem (work around it, log the workaround).

PART (millimetres, aluminium 6061): an indexed block on a 4th axis, 100 mm long (along X) x 40 x 40 mm square bar.
- Each of the four long faces (top, front, bottom, back) has a different feature: top - a 30 x 16 mm pocket 5 mm deep, corners R3; front - two Ø6 mm holes 12 mm deep, 40 mm apart; bottom - a 10 mm wide slot 3 mm deep running the full 100 mm; back - a 1 mm deep engraved/pocketed letter or a Ø20 counterbore 2 mm deep.
- One end face: a 45 deg x 2 mm chamfer on all four edges.

STEPS:
1. SolidCraft: build it; measure volume and bbox. Save q05-4axis (native) and export q05-4axis.step.
2. CamCraft: new project; import the STEP; machine Tormach 770MX with microARC 4 (tormach-770mx-microarc4); stock = a round or square bar 44 mm, 110 mm long, along the A axis; WCS on the A axis centre line at the left end.
3. Tools: 6 mm flat end mill, 10 mm flat end mill, spot drill, 6 mm drill, 90 deg chamfer mill.
4. Operations as a user would set them: 3+2 (indexed A = 0, 90, 180, 270) pockets/drills/slot on each face, each with its own tool orientation; then a wrapped / rotary operation (Rotary Parallel or a wrapped contour) over the bar to clean the outside; chamfer on the end edges.
5. Generate all; simulate and verify (each index angle correct, no tool hitting the chuck/tailstock or the A table, first traverse after each tool change judged); post for PathPilot (Tormach 4-axis); save q05-4axis.camproj and q05-4axis.nc. Read the G-code: A words at each index, the A rotation direction, safe retract before every A move, depths in the rotated frame, G0 vs G1 for A moves.

REPORT (write __RUN__/REPORT.md):
- A table: step | what you did | result (OK / WRONG / REFUSED / CRASH / STUCK) | exact message or numbers.
- For each problem: program (SolidCraft or CamCraft), the smallest steps to reproduce (tool calls with arguments), expected, actual, and how bad it is (could it gouge or collide, post wrong G-code, crash, lose data, or just confuse a user?). Quote error text exactly. Name the files in __RUN__ that reproduce it.
- Note confusing tool names or parameters even if they worked.
- End with exactly: "RESULT: <n> problems (<n> CamCraft, <n> SolidCraft); end-to-end: posted | not posted".
Stop after ~60 minutes of work; write the report even if you did not finish.
