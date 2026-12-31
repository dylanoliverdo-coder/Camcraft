{
  "general": { "model": "Tormach xsTECH", "vendor": "Camcraft", "kind": "router", "description": "Travel and stroke: X 8.6, Y 6.3, Z 2.4 in, from Tormach UM10759 (xsTECH operator's manual, version 0420A, page 16; the working area). Each slide is that long (stroke), so a program may span no more than it in one set-up." },
  "kinematics": { "default": {
    "units": { "length": "inch", "angle": "degrees" },
    "parts": [
      { "id": "base", "name": "table", "type": "table", "parts": [
        { "id": "ram", "name": "Y", "type": "linear", "travel": { "min": -6.3, "max": 6.3 }, "stroke": 6.3 },
        { "id": "sld", "name": "X", "type": "linear", "travel": { "min": -8.6, "max": 8.6 }, "stroke": 8.6, "parts": [
          { "id": "col", "name": "Z", "type": "linear", "travel": { "min": -2.4, "max": 2.4 }, "stroke": 2.4, "safe_retract": 0.0, "parts": [
            { "id": "head", "name": "head", "type": "head",
              "spindle": { "min_speed": 5000.0, "max_speed": 15000.0, "power": 0.08,
                "rigid_tapping": false } }
          ] }
        ] }
      ] }
    ] } },
  "controller": { "post": "Tormach PathPilot", "synced_configuration": { "parts": {
    "X": { "coordinate": 0, "max_normal_speed": 120.0, "max_rapid_speed": 120.0 },
    "Y": { "coordinate": 1, "max_normal_speed": 120.0, "max_rapid_speed": 120.0 },
    "Z": { "coordinate": 2, "max_normal_speed": 120.0, "max_rapid_speed": 120.0 }
  } } },
  "tooling": { "max_tool_number": 1000 }
}
