{
  "general": { "model": "Tormach 15LX Slant-PRO", "vendor": "Camcraft", "kind": "lathe", "description": "Travel: X 10, Z 14 in, from Tormach UM10860 (15LX operator's manual, version 0826A, page 30). No stroke is stated: a lathe's slides are judged for each operation on the posted path (X as the radius from the spindle axis) against the travel, and the span check does not run on a lathe, so a stroke would not be read (#7250)." },
  "kinematics": { "default": {
    "units": { "length": "inch", "angle": "degrees" },
    "parts": [
      { "id": "base", "name": "bed", "type": "table", "parts": [
        { "id": "cross", "name": "X", "type": "linear", "travel": { "min": -10.0, "max": 10.0 }, "parts": [
          { "id": "car", "name": "Z", "type": "linear", "travel": { "min": -14.0, "max": 14.0 } }
        ] },
        { "id": "ms", "name": "head", "type": "head",
          "spindle": { "max_speed": 3500.0, "power": 4.5,
            "body_diameter": 0.0, "body_length": 0.0, "rigid_tapping": true },
          "tool_station": {
            "coolants": [ { "name": "Flood", "mCode": "M8" } ] } }
      ] }
    ] } },
  "controller": { "post": "Tormach PathPilot Lathe", "synced_configuration": { "parts": {
    "X": { "coordinate": 0, "max_normal_speed": 360.0, "max_rapid_speed": 360.0 },
    "Z": { "coordinate": 2, "max_normal_speed": 360.0, "max_rapid_speed": 360.0 }
  } } },
  "tooling": { "max_tool_number": 99, "number_of_tools": 99 }
}
