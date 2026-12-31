{
  "general": { "model": "Tormach 1500MX", "vendor": "Camcraft", "kind": "mill", "description": "Travel and stroke: X 19.7, Y 13.8, Z 14 in, from Tormach UM10811 (1500MX operator's manual, version 0825A, page 34). Each slide is that long (stroke), so a program may span no more than it in one set-up." },
  "kinematics": { "default": {
    "units": { "length": "inch", "angle": "degrees" },
    "parts": [
      { "id": "base", "name": "table", "type": "table", "parts": [
        { "id": "ram", "name": "Y", "type": "linear", "travel": { "min": -13.8, "max": 13.8 }, "stroke": 13.8, "parts": [
          { "id": "sld", "name": "X", "type": "linear", "travel": { "min": -19.7, "max": 19.7 }, "stroke": 19.7 }
        ] },
        { "id": "col", "name": "Z", "type": "linear", "travel": { "min": -14.0, "max": 14.0 }, "stroke": 14.0, "safe_retract": 0.0, "parts": [
          { "id": "head", "name": "head", "type": "head",
            "spindle": { "min_speed": 250.0, "max_speed": 10000.0, "power": 3.0,
              "rigid_tapping": true },
            "tool_station": {
              "coolants": [
                { "name": "Flood", "mCode": "M8" },
                { "name": "Mist", "mCode": "M7" },
                { "name": "Through-spindle", "mCode": "M207" }
              ] } }
        ] }
      ] }
    ] } },
  "controller": { "post": "Tormach PathPilot", "synced_configuration": { "parts": {
    "X": { "coordinate": 0, "max_normal_speed": 1200.0, "max_rapid_speed": 1200.0 },
    "Y": { "coordinate": 1, "max_normal_speed": 1200.0, "max_rapid_speed": 1200.0 },
    "Z": { "coordinate": 2, "max_normal_speed": 600.0, "max_rapid_speed": 600.0 }
  } } },
  "tooling": { "max_tool_number": 1000, "spindle_mount": "BT30", "default_holder": "BT30 ER20",
    "mount_source": "https://www.tormach.com/tormach_mills/ - MX machines have a BT30 spindle and tool holder" }
}
