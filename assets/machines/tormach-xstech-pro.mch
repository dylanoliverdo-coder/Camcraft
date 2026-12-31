{
  "general": { "model": "Tormach xsTECH Pro", "vendor": "Camcraft", "kind": "router", "description": "Travel and stroke: X 10.2, Y 7.9, Z 6.3 in, from Tormach UM10859 (xsTECH Pro operator's manual, version 0826A, page 30). The Tormach documents do not agree on this machine (the specification sheet of 01/26 gives a longer X and Y, and the manual gives Z as 6.5 in and as 160 mm), so the file keeps the smaller value of each axis: a short stroke refuses too much but never lets a wrong program pass. Each slide is that long (stroke), so a program may span no more than it in one set-up." },
  "kinematics": { "default": {
    "units": { "length": "inch", "angle": "degrees" },
    "parts": [
      { "id": "base", "name": "table", "type": "table", "parts": [
        { "id": "col", "name": "Z", "type": "linear", "travel": { "min": -6.3, "max": 6.3 }, "stroke": 6.3, "safe_retract": 0.0, "parts": [
          { "id": "ram", "name": "Y", "type": "linear", "travel": { "min": -7.9, "max": 7.9 }, "stroke": 7.9, "parts": [
            { "id": "sld", "name": "X", "type": "linear", "travel": { "min": -10.2, "max": 10.2 }, "stroke": 10.2 }
          ] }
        ] },
        { "id": "head", "name": "head", "type": "head",
          "spindle": { "max_speed": 20000.0, "power": 0.35,
            "rigid_tapping": false } }
      ] }
    ] } },
  "controller": { "post": "Tormach PathPilot", "synced_configuration": { "parts": {
    "X": { "coordinate": 0 },
    "Y": { "coordinate": 1 },
    "Z": { "coordinate": 2 }
  } } },
  "tooling": { "max_tool_number": 1000, "number_of_tools": 4 }
}
