{
  "general": { "model": "Tormach 8L", "vendor": "Camcraft", "kind": "lathe", "description": "Travel: X 4.5, Z 10 in, from the Tormach 8L specification sheet (04/26). No stroke is stated: a lathe's slides are judged for each operation on the posted path (X as the radius from the spindle axis) against the travel, and the span check does not run on a lathe, so a stroke would not be read (#7250)." },
  "kinematics": { "default": {
    "units": { "length": "inch", "angle": "degrees" },
    "parts": [
      { "id": "base", "name": "bed", "type": "table", "parts": [
        { "id": "cross", "name": "X", "type": "linear", "travel": { "min": -4.5, "max": 4.5 }, "parts": [
          { "id": "car", "name": "Z", "type": "linear", "travel": { "min": -10.0, "max": 10.0 } }
        ] },
        { "id": "ms", "name": "head", "type": "head",
          "spindle": { "min_speed": 180.0, "max_speed": 5000.0, "power": 1.1,
            "ranges": [{ "min_speed": 180.0, "max_speed": 2500.0 }, { "min_speed": 350.0, "max_speed": 5000.0 }],
            "body_diameter": 0.0, "body_length": 0.0, "rigid_tapping": true },
          "tool_station": {
            "coolants": [ { "name": "Flood", "mCode": "M8" } ] } }
      ] }
    ] } },
  "controller": { "post": "Tormach PathPilot Lathe", "synced_configuration": { "parts": {
    "X": { "coordinate": 0, "max_normal_speed": 150.0, "max_rapid_speed": 150.0 },
    "Z": { "coordinate": 2, "max_normal_speed": 150.0, "max_rapid_speed": 150.0 }
  } } },
  "tooling": { "max_tool_number": 99, "number_of_tools": 99 }
}
