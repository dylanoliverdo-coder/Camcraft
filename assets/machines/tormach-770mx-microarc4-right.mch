{
  "general": {
    "model": "Tormach 770MX + microARC 4 (right side)",
    "vendor": "Camcraft",
    "kind": "mill",
    "description": "Tormach 770MX mill with the microARC 4 (100 mm) 4th axis on the RIGHT side of the table (#5666): the head faces -X and the chuck is at the +X end. The unit is the left-side unit of tormach-770mx-microarc4.mch turned 180 degrees about Z, so a + A turns the part the other way about machine +X: the rotary axis states [-1, 0, 0] (assets/machines/AGENTS.md, sign of axis) and the Tormach post negates its A words. Check on the machine before the first program: in MDI, G0 A90 from A0 brings the back (+Y) side to the top. All other values are those of tormach-770mx-microarc4.mch. A-axis travel is unstated (no soft limit, continuous rotary): Tormach mill operator manuals (UM10587 / UM10864 / UM10349, Rotational Axis) specify that PathPilot treats A in degrees as a wrapped linear axis increasing/decreasing without limit toward +/- infinity, TD10749 (microARC 4 Owner's Guide) states no rotation stops or limits. Travel and stroke: X 14, Y 7.5, Z 13.25 in, from Tormach UM10587 (770MX operator's manual, version 0626A, pages 32-33). Each slide is that long (stroke), so a program may span no more than it in one set-up."
  },
  "kinematics": { "default": {
    "units": { "length": "inch", "angle": "degrees" },
    "parts": [
      { "id": "base", "name": "table", "type": "table", "parts": [
        { "id": "ram", "name": "Y", "type": "linear", "travel": { "min": -7.5, "max": 7.5 }, "stroke": 7.5, "parts": [
          { "id": "sld", "name": "X", "type": "linear", "travel": { "min": -14.0, "max": 14.0 }, "stroke": 14.0, "parts": [
            { "id": "arc4", "name": "A", "type": "rotary", "axis": [-1.0, 0.0, 0.0],
              "nose_to_axis": 10.6, "axis_to_table": 3.15 }
          ] }
        ] },
        { "id": "col", "name": "Z", "type": "linear", "travel": { "min": -13.25, "max": 13.25 }, "stroke": 13.25, "safe_retract": 0.0, "parts": [
          { "id": "head", "name": "head", "type": "head",
            "spindle": { "min_speed": 175.0, "max_speed": 10000.0, "power": 1.1,
              "ranges": [{ "min_speed": 175.0, "max_speed": 3250.0 }, { "min_speed": 525.0, "max_speed": 10000.0 }],
              "rigid_tapping": true },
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
    "Z": { "coordinate": 2, "max_normal_speed": 250.0, "max_rapid_speed": 250.0 },
    "A": { "coordinate": 3, "max_normal_speed": 360.0 }
  } } },
  "tooling": { "max_tool_number": 1000, "number_of_tools": 10, "spindle_mount": "BT30", "default_holder": "BT30 ER20",
    "mount_source": "https://www.tormach.com/tormach_mills/ - MX machines have a BT30 spindle and tool holder" }
}
