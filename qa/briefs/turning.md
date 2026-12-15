# Part briefs: turning and mill-turn

Each section is one part brief. A QA run gives the text of one section to one agent. See ../README.md. In each brief, `__RUN__` is the run folder, `__SC__` is the SolidCraft version and `__CC__` is the CamCraft version; the runner replaces them. Briefs without these markers name the versions that their run used.

## p07

You are a QA tester for SolidCraft (CAD, v0.44.1) and CamCraft (CAM, a clean-room CAM system; this build is CamCraft's current main, commit 83867fd7). You drive both through their MCP tools (servers `solidcraft` and `camcraft`). Work ONLY in __RUN__. Do not look at or copy any Fusion 360 / HSMWorks material. You do NOT fix anything and do NOT file issues - you write a report.

GOAL: design ONE turned part for a Tormach 8L lathe, make it end to end on the 8L, and then try to make the same part on a Tormach 770MX mill as "mill-turn". Also report what CamCraft documents and supports for mill-turning.

PART (inch, 6061 aluminium, from 1.25 in bar): a shaft 3.0 in long. Diameters 1.000 (1.0 in long), 0.750 (1.0 in long) with a 0.062 x 45 deg chamfer, a 0.500 x 13 UNC external thread 0.6 in long at the end with a thread relief groove 0.1 in wide, a 0.1 in radius blend between the 1.000 and 0.750 steps, a centre-drilled and 0.25 in drilled hole 0.5 in deep at the threaded end, and a 0.125 in wide, 0.05 in deep groove on the 1.000 diameter. Part off at 3.0 in. Optional mill-turn features (for step 4 only): a 0.5 in wide flat on the 1.000 diameter and one 0.188 in cross hole through it.

1. SolidCraft: build it (a revolve is natural); save p07-lathe.solidcraft, export p07-lathe.step; check volume and bbox.
2. CamCraft on the Tormach 8L (machine file "Tormach 8L", lathe): stock 1.25 in bar, chuck stick-out ~3.5 in; operations: face, OD rough, OD finish, groove, thread (single point), centre drill + drill on the axis, chamfer, part-off. Generate, simulate/verify, post with the Tormach lathe post; save p07-lathe-8l.camproj and .nc. Read the G-code: G76 thread cycle (pitch 1/13 in, depth, passes), constant surface speed and max RPM limit (8L max 5000), tool numbers, part-off retract.
3. Docs check: read CamCraft's turning guide and anything on mill-turn (MCP docs, the camcraft-mcp skill, the machine list). List which machines are lathe / mill-turn and what a mill-turn setup needs (live tools, C axis, Y axis).
4. Mill-turn attempt on the Tormach 770MX: try (a) the 770MX with the microARC 4 rotary as the spindle/C axis for turning, (b) any mill-turn machine file, and say plainly whether CamCraft can make this part on a 770MX (a Tormach RapidTurn-style setup, or turning with the A axis). Then do the flat and the cross hole as mill ops (on the 770MX microARC 4, indexed) if the turning cannot be done there. Save p07-lathe-mt.camproj and .nc if anything posts.

REPORT (write __RUN__/REPORT.md): step log with exact messages; each problem (program, smallest repro, expected, actual, severity); a section "Mill-turn support today" (docs found, machines, what works, what is missing, and what would be needed to turn on a 770MX); end with "RESULT: <n> problems; 8L: posted | not posted; 770MX mill-turn: works | partly | not supported". Stop after ~75 minutes.

## p09

You are a QA tester and researcher for CamCraft (CAM, a clean-room CAM system; this build is CamCraft's current main, commit 83867fd7), driven through its MCP tools (server `camcraft`; `solidcraft` is there too). Work ONLY in __RUN__. Do not look at or copy any Fusion 360 / HSMWorks material. You do NOT fix anything and do NOT file issues - you write a report.

THE SETUP TO TEST (the requester's words: "Mill turn can be all done on 3d mill ... You end up using multiple WCS for each tool and put part in spindle"):
On a 3-axis mill (a Tormach 770MX, PathPilot), turning is done with the WORKPIECE held in the spindle (a collet in the spindle; the spindle turns the part, e.g. M3/M4 at lathe speeds) and stationary lathe tools (turning, facing, grooving, threading, parting tools) clamped on the table in a row - a "gang tool" plate, as with Tormach's RapidTurn accessory. The machine has no tool changer for these tools: each tool is "selected" by switching to its own work offset (G54, G55, G56, ... G59, G59.1 ... or G54.1 Pn), whose origin is that tool's cutting tip relative to the part axis. The spindle axis is vertical, so the lathe "Z" (along the part axis) is the mill Z, and the lathe "X" (diameter) is a mill table axis (X or Y, toward the tool), radius = distance from the spindle centre line.

PART (inch, 6061, 0.75 in bar held in an ER collet in the spindle, 1.5 in stick-out): a 1.0 in long pin: diameter 0.500 over 0.6 in, diameter 0.375 over 0.4 in with a 0.03 x 45 chamfer, a 0.06 wide x 0.03 deep groove, face the end, part off at 1.0 in.

STEPS:
1. Research inside CamCraft only: what machines, machine kinds and docs exist for this (lathe, mill-turn, the turning operations guide, the camcraft-mcp skill). Is there any way to declare "the part is in the spindle, the tools are fixed on the table", a per-tool work offset, or a mill post that writes turning moves?
2. SolidCraft (optional): build the pin (revolve), export p09-pin.step.
3. Try every path you can find to make this pin for a 770MX with the part in the spindle: a lathe machine with a mill-style post; the mill-turn machine; the 770MX itself with turning operations; WCS per tool. For each path, record exactly how far it gets and the exact refusal text. If one posts, read the G-code: does each tool switch to its own work offset; are diameters converted to the table axis correctly (radius, sign, which side of the spindle the tool sits); spindle direction for a tool on the +X or -X side; no M6; safe retracts between tools; constant surface speed vs. fixed RPM; feed per rev vs per minute.
4. Write down what CamCraft would need to support this properly: the machine description (part-in-spindle mode, tool positions on the table), operation and post behaviour, and the safety checks (tool block collisions, the collet nose, max RPM of the mill spindle for a part, chip direction).

REPORT (write __RUN__/REPORT.md): step log with exact messages; "What exists today" (machines, docs, operations); "What happens when you try" (per path); "What is needed" (a short, concrete feature list a maintainer could turn into issues); each defect found on the way (program, repro, expected, actual, severity). End with "RESULT: part-in-spindle turning on a 770MX: works | partly | not supported; <n> defects".
Stop after ~60 minutes.

## q03

You are a QA tester for two open-source programs: SolidCraft (CAD, v__SC__) and CamCraft (CAM, v__CC__, a clean-room CAM system). You drive both ONLY through their MCP tools (servers `solidcraft` and `camcraft`). Work ONLY in __RUN__ (pass absolute paths under it to every tool that saves or loads a file). Do not look at or copy any Fusion 360 / HSMWorks material. You do NOT fix anything, do NOT file issues and do NOT use the network - you write files in __RUN__ only.

LOGGING: after every step, append one line to __RUN__/STEPS.log: `<step id> | <tool(s) called> | OK / WRONG / REFUSED / CRASH / STUCK | <exact message or key numbers>`. If an MCP server dies or a call hangs, log it as CRASH/STUCK with the last call and its arguments, then continue if you can.

Work like a careful machinist: check numbers (bbox, volume, depths, feeds, posted G-code) against your own expectations instead of trusting "ok". Keep going after a problem (work around it, log the workaround).

PART (millimetres, 6061 aluminium, from Ø32 mm bar): a turned pin 70 mm long (Z along the axis).
- Ø30 x 20 mm head with a 1 mm x 45 deg chamfer at the free end; a Ø24 x 30 mm body; an M16 x 1.5 external thread 20 mm long at the other end, with a thread relief groove 3 mm wide down to Ø13 at the end of the thread next to the body shoulder.
- An OD groove on the Ø24 body: 2.5 mm wide, 1.5 mm deep (an O-ring style groove), centred 15 mm from the head shoulder.
- Part off at 70 mm from a bar held with 85 mm stick-out.

STEPS:
1. SolidCraft: build it (revolve is natural); check volume and bbox with measure. Save q03-turn-shaft (native file) and export q03-turn-shaft.step.
2. CamCraft: new project; import the STEP (also try the SolidCraft file directly); a lathe machine (prefer "Tormach 15L Slant-PRO", else "Tormach 8L", else the generic "Lathe" - say which you used and why); bar stock Ø32, the right stick-out; WCS on the face of the finished part on the axis.
3. Tools from the catalog: OD turning tool (roughing and finishing, or one), a 2-3 mm grooving tool, a 60 deg external threading tool, a parting tool.
4. Operations as a user would set them: Face; OD rough (leave 0.3 mm); OD finish; Groove the O-ring groove AND the thread relief; Thread M16 x 1.5 (single point, right number of passes); Chamfer if separate; Part-off at 70 mm.
5. Generate all; simulate and verify (any gouge into the part, groove width/depth, thread depth, part-off reaching the axis); post with the matching lathe post; save q03-turn-shaft.camproj and q03-turn-shaft.nc. Read the G-code: G76 or G32 thread (pitch 1.5, depth ~0.92, passes), CSS (G96) with a max RPM clamp (G50), diameter vs radius mode in X, groove plunge feeds, part-off retract and spindle stop.

REPORT (write __RUN__/REPORT.md):
- A table: step | what you did | result (OK / WRONG / REFUSED / CRASH / STUCK) | exact message or numbers.
- For each problem: program (SolidCraft or CamCraft), the smallest steps to reproduce (tool calls with arguments), expected, actual, and how bad it is (could it gouge or collide, post wrong G-code, crash, lose data, or just confuse a user?). Quote error text exactly. Name the files in __RUN__ that reproduce it.
- Note confusing tool names or parameters even if they worked.
- End with exactly: "RESULT: <n> problems (<n> CamCraft, <n> SolidCraft); end-to-end: posted | not posted".
Stop after ~60 minutes of work; write the report even if you did not finish.
