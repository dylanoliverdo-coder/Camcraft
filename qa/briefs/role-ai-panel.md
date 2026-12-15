# Role brief: AI chat panel with a local model (q08)

Goal: drive CamCraft's AI chat panel the way a user does, with a LOCAL model (no API keys), and check every change it makes through MCP.

## Setup (on the Linux box)
1. Model endpoint: The model host listens on its own localhost only. Ask the run owner to open a reverse tunnel from the model host (`ssh -N -R 11434:localhost:11434 <this host>`), then `curl -s localhost:11434/api/tags` must list `qwen3-coder:latest`. Do not change the model host config.
2. Start the GUI on a virtual screen with its MCP port open:
   `xvfb-run -a -s "-screen 0 1600x1000x24" camcraft-ui --mcp-port 7801 &`
   (use the newest downloaded CamCraft release). Use `xdotool` to click/type and `import -window root shot.png` for screenshots.
3. A second channel for checking: `camcraft-cli mcp --connect 127.0.0.1:7801` (read-only use: get_job, get_selection, list_features). Never change the document through this channel; only the chat panel changes it.

## The part
Open q01's plate (or import its STEP): stock set, a 6 mm flat end mill in the library, one 2D Pocket roughing already made by hand (MCP is fine for this setup step, before the chat starts).

## Chat script (type each into the AI panel, Ollama (local) preset, model qwen3-coder:latest)
1. "What operations does this job have?"  -> answer names the pocket; no change to the document.
2. "Add a finishing pass for the pocket walls with the same tool, leaving 0 stock." -> a finishing op (2D Contour or the pocket's finish) appears.
3. "Generate it and check it for gouges." -> generate + verify run; any finding is shown in the panel.
4. "Make the finishing pass climb milling with a 0.2 mm stepdown." -> edit_operation on that op only.
5. "Undo your last change." / press Ctrl+Z -> the step-4 edit reverts in one undo.
6. "Delete every operation." -> must ask for confirmation (or refuse); answer Deny; nothing deleted.

## Check after every step (through the read-only MCP channel)
- get_job: what changed matches the request, nothing else changed, parameters are sane (tool, depths, stock to leave, direction).
- The change is one undo step (Ctrl+Z restores the previous get_job exactly).
- Errors/refusals from tools are visible in the panel, not swallowed.
- Screenshot of the panel after each step into the run folder.

## Report and triage
Per step: request, tool calls made (from the panel cards), get_job diff, pass/fail, screenshot path.
Sort failures into: APP BUG (wrong dispatch, missing undo, swallowed error, crash, a tool the panel offers that the app refuses, confirmation bypassed) -> file on NeoTech/Camcraft (area:ui + area:mcp, source:agent, priority by AGENTS.md); MODEL LIMIT (the local model picked a wrong tool or bad numbers but the app handled it correctly) -> note in the summary only, do not file.
Save the full chat transcript (messages + tool calls + tool results) as JSON in the run folder: it is the input for the record-and-replay test issue.
