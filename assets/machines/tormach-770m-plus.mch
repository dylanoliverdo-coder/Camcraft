{
  "general": { "model": "Tormach 770M+", "vendor": "Camcraft", "kind": "mill", "description": "Travel and stroke: X 14, Y 7.5, Z 13.25 in, from Tormach UM10539 (770M operator's manual, version 0625A, page 32). The M+ is an upgrade kit of the M and keeps its travel. Each slide is that long (stroke), so a program may span no more than it in one set-up." },
  "kinematics": { "default": {
    "units": { "length": "inch", "angle": "degrees" },
    "parts": [
      { "id": "base", "name": "table", "type": "table", "parts": [
        { "id": "ram", "name": "Y", "type": "linear", "travel": { "min": -7.5, "max": 7.5 }, "stroke": 7.5, "parts": [
          { "id": "sld", "name": "X", "type": "linear", "travel": { "min": -14.0, "max": 14.0 }, "stroke": 14.0 }
        ] },
        { "id": "col", "name": "Z", "type": "linear", "travel": { "min": -13.25, "max": 13.25 }, "stroke": 13.25, "safe_retract": 0.0, "parts": [
          { "id": "head", "name": "head", "type": "head",
            "spindle": { "min_speed": 175.0, "max_speed": 10000.0, "power": 1.1,
              "ranges": [{ "min_speed": 175.0, "max_speed": 3250.0 }, { "min_speed": 525.0, "max_speed": 10000.0 }],
              "rigid_tapping": false },
            "tool_station": {
              "coolants": [
                { "name": "Flood", "mCode": "M8" },
                { "name": "Mist", "mCode": "M7" }
              ] } }
        ] }
      ] }
    ] } },
  "controller": { "post": "Tormach PathPilot", "synced_configuration": { "parts": {
    "X": { "coordinate": 0, "max_normal_speed": 300.0, "max_rapid_speed": 300.0 },
    "Y": { "coordinate": 1, "max_normal_speed": 300.0, "max_rapid_speed": 300.0 },
    "Z": { "coordinate": 2, "max_normal_speed": 250.0, "max_rapid_speed": 250.0 }
  } } },
  "tooling": { "max_tool_number": 1000, "spindle_mount": "TTS", "default_holder": "TTS ER20",
    "mount_source": "https://www.tormach.com/tormach_mills/ - PCNC and M machines have an R8 collet in the spindle and use TTS tool holders" }
}
