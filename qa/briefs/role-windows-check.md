# Role brief: Windows check of the q01 plate (q01w)

Goal: make the q01 plate with the Windows build of CamCraft and compare with the Linux run of the same release. Same part, same operations, same machine (Tormach 770MX, inch post as in q01).

## Setup
- The agent runs where it normally runs (Linux host or Mac). Design the part in SolidCraft there exactly as q01 does (or reuse q01's .sc/.step from the latest Linux run of this release).
- CamCraft on Windows: `ssh <windows-host> '<path to camcraft-cli.exe> mcp'` (the same form works for a second Windows host) is an MCP server over stdio (newline-delimited JSON-RPC; logs go to stderr - keep them out of the JSON stream). Point the agent's MCP config at that command.
- Copy inputs to the Windows box first: `scp part.step <windows-host>:<win-run-dir>/` and use Windows paths (`<win-run-dir>\\part.step`) in tool arguments. Write outputs (.camproj, .nc) there too, then copy them back.
- Never run anything else on the Windows box; never touch the Windows quick-check checkout. If a Windows quick check is running (cargo/xtask processes), wait.

## Do
1. The full q01 flow: import, stock, tools, face, pocket with island, contour with tabs, spot/drill/peck/tap M6, chamfer; generate, verify, post.
2. Do the same on Linux with the Linux build of the same version (or take the latest Linux q01 run of this release).
3. Compare: verify findings (same list?), posted .nc byte-for-byte (`cmp`, then `diff` if different), project file contents.

## Report and triage
- Per step pass/fail on Windows.
- Any difference Windows vs Linux in findings or posted G-code -> APP BUG unless it is only a date/time/path line in a header comment (say which lines). Line endings: the .nc must use the post's declared line ending on both OSes; a CRLF/LF difference is a finding.
- A tool that works on Linux and fails on Windows (paths with backslashes or spaces, file locking, unicode) -> APP BUG.
- File on NeoTech/Camcraft with `bug`, priority by AGENTS.md, `effort:*`, `area:*`, `source:agent` AND `source:qa`; post the run summary as one comment on the QA tracking issue #3437.
