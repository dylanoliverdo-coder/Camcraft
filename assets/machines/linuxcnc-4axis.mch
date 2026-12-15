{
  "general": { "model": "LinuxCNC 4-axis", "vendor": "Camcraft", "kind": "mill",
    "description": "EXAMPLE: a generic LinuxCNC mill (trivkins, coordinates XYZA) with an A rotary table about +X. Keep the model name when calibrating this template. Replace the example travels, speeds and the nose-to-axis distance with the values of the real machine: the A travel is the INI's [AXIS_A] MIN_LIMIT / MAX_LIMIT, and A must not be WRAPPED_ROTARY (the post writes A as a degree count that does not roll over). Verify the safe machine Z. Align each effective work zero Y0 Z0 with the A centerline." },
  "kinematics": { "default": {
    "units": { "length": "mm", "angle": "degrees" },
    "parts": [
      { "id": "base", "name": "table", "type": "table", "parts": [
        { "id": "col", "name": "Z", "type": "linear", "travel": { "min": -100.0, "max": 100.0 }, "safe_retract": 0.0, "parts": [
          { "id": "ram", "name": "Y", "type": "linear", "travel": { "min": -300.0, "max": 300.0 }, "parts": [
            { "id": "sld", "name": "X", "type": "linear", "travel": { "min": -300.0, "max": 300.0 } }
          ] }
        ] },
        { "id": "a_axis", "name": "A", "type": "rotary", "axis": [1.0, 0.0, 0.0],
          "travel": { "min": -3600.0, "max": 3600.0 }, "resolution": 0.001, "rollover": false,
          "nose_to_axis": 250.0, "axis_to_table": 65.0 },
        { "id": "head", "name": "head", "type": "head",
          "spindle": { "min_speed": 100.0, "max_speed": 24000.0 },
          "tool_station": {
            "coolants": [
              { "name": "Flood", "mCode": "M8" },
              { "name": "Mist", "mCode": "M7" }
            ] } }
      ] }
    ] } },
  "controller": { "post": "LinuxCNC", "rtcp": false, "synced_configuration": { "parts": {
    "X": { "coordinate": 0, "max_normal_speed": 4000.0, "max_rapid_speed": 5000.0 },
    "Y": { "coordinate": 1, "max_normal_speed": 4000.0, "max_rapid_speed": 5000.0 },
    "Z": { "coordinate": 2, "max_normal_speed": 1500.0, "max_rapid_speed": 2000.0 },
    "A": { "coordinate": 3, "max_normal_speed": 3600.0, "max_rapid_speed": 5400.0 }
  } } }
}
