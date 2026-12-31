{
  "general": { "model": "HAAS VF-5 TR210 CLASSIC (AIR TEST KIT)", "vendor": "Haas", "kind": "mill" },
  "kinematics": { "default": {
    "units": { "length": "mm", "angle": "degrees" },
    "parts": [{ "id": "base", "name": "table", "type": "table", "parts": [
      {
        "id": "a_axis", "name": "A", "type": "rotary", "axis": [1.0, 0.0, 0.0],
        "pivot": [0.0, 0.0, 3.2], "travel": { "min": -120.0, "max": 120.0 },
        "sign_convention": "table_rh", "zero_offset": 0.0, "rollover": false,
        "parts": [{
          "id": "b_axis", "name": "B", "type": "rotary", "axis": [0.0, 0.0, 1.0],
          "offset": [0.0, 0.0, -3.2], "sign_convention": "tool_rh",
          "zero_offset": 0.0, "rollover": false
        }]
      },
      { "id": "x", "name": "X", "type": "linear", "travel": { "min": -750.0, "max": 750.0 },
        "parts": [{ "id": "y", "name": "Y", "type": "linear", "travel": { "min": -400.0, "max": 400.0 } }] },
      { "id": "z", "name": "Z", "type": "linear", "travel": { "min": -650.0, "max": 650.0 }, "safe_retract": 0.0,
        "parts": [{ "id": "head", "name": "head", "type": "head",
          "spindle": { "min_speed": 1.0, "max_speed": 8100.0 },
          "tool_station": { "coolants": [{ "name": "Flood", "mCode": "M8" }] }
        }] }
    ] }]
  } },
  "controller": {
    "post": "Haas",
    "haas_control": "classic",
    "rtcp": false,
    "synced_configuration": { "parts": {
      "X": { "coordinate": 0, "max_normal_speed": 4000.0, "max_rapid_speed": 8000.0 },
      "Y": { "coordinate": 1, "max_normal_speed": 4000.0, "max_rapid_speed": 8000.0 },
      "Z": { "coordinate": 2, "max_normal_speed": 3000.0, "max_rapid_speed": 6000.0 },
      "A": { "coordinate": 3, "max_normal_speed": 1500.0, "max_rapid_speed": 3000.0 },
      "B": { "coordinate": 4, "max_normal_speed": 2000.0, "max_rapid_speed": 4000.0 }
    } }
  },
  "tooling": { "number_of_tools": 20 }
}
