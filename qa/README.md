# QA swarm: exploratory runs

This folder holds the part briefs for the exploratory QA runs of CamCraft
and SolidCraft. It holds text files only. It holds no model file, no project
file, no run output and no secret.

## Where a run happens

- A run is on a contributor's own machine. It never runs in GitHub Actions.
- A run needs CamCraft and SolidCraft. The agent drives both only through
  their MCP servers: `camcraft-cli mcp` and `solidcraft-cli mcp --headless`.
- Examples of a good result become example-catalog cases in the normal
  gate. That work is outside this folder.

## Files

`briefs/` has one file for each part family. Each file has one section for
each part brief.

| File | Parts |
|---|---|
| `briefs/mill-3axis.md` | p01, p02, p03, p04, p06, q01, q02, q04, q07 |
| `briefs/mill-multiaxis.md` | p05, p08, q05 |
| `briefs/turning.md` | p07, p09, q03 |
| `briefs/plasma-wire.md` | p10, q06 |

`briefs/` also has one file for each role that differs from a part brief.

| File | Role |
|---|---|
| `briefs/role-verifier.md` | p11: reproduce earlier findings with the smallest part |
| `briefs/role-windows-check.md` | q01w: make the q01 plate on a Windows host and compare |
| `briefs/role-ai-panel.md` | q08: drive the AI chat panel with a local model |

## How to start a run

1. Choose the versions to test. Use the newest CamCraft cut tag and the
   newest SolidCraft release, or the build under test. Check each download
   against its published checksum.
2. Make an empty run folder on your machine.
3. Copy the text of one brief section. Replace `__RUN__` with the absolute
   path of the run folder. Replace `__SC__` and `__CC__` with the
   SolidCraft and CamCraft versions. Older briefs (p01 to p11) name their
   versions in the text. Update them when you run them again.
4. Start one agent with that text. Give it the two MCP servers and no
   other app interface.
5. The agent works in the order of the brief: design the part in SolidCraft,
   save it and export STEP, then machine, stock, tools, operations,
   generate, simulate and verify, post, save. It writes `STEPS.log` and
   `REPORT.md` in the run folder.

The briefs tell the agent to find problems and to write a report. They tell
it not to fix anything. They also tell it not to read or copy any Fusion 360
or HSMWorks material (Clean-Room Protocol).

## Where the report goes

- Post one comment for each run on the pinned tracking issue (#3437). Give
  the versions, the briefs, the machine for each brief, the time, the
  result and the issues that the run filed.
- Keep the run folder on your machine. Do not commit it.

## Issues that a run files

- Label each issue `source:qa`. It comes with `source:agent`, `P*`,
  `effort:*` and `area:*`, as for each other agent issue (AGENTS.md, Issue
  Law). See #3436.
- Search for a known issue first. Do not file a duplicate.

## When to run

- After each minor cut tag.
- After each SolidCraft release, at most one run each day.
- On demand.
