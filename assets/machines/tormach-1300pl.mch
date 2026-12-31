{
  "general": { "model": "Tormach 1300PL", "vendor": "Camcraft", "kind": "plasma", "description": "Travel: X 48.5, Y 50, Z 3.9 in, from the Tormach 1300PL specification sheet (02/25). No stroke is stated: the plasma table check judges each position against the travel and judges no span, so a stroke would not be read (#7250)." },
  "kinematics": { "default": {
    "units": { "length": "inch", "angle": "degrees" },
    "parts": [
      { "id": "base", "name": "table", "type": "table", "parts": [
        { "id": "gantry", "name": "Y", "type": "linear", "travel": { "min": -50.0, "max": 50.0 }, "parts": [
          { "id": "carriage", "name": "X", "type": "linear", "travel": { "min": -48.5, "max": 48.5 }, "parts": [
            { "id": "lifter", "name": "Z", "type": "linear", "travel": { "min": -3.9, "max": 3.9 }, "parts": [
              { "id": "torch", "name": "torch", "type": "head" }
            ] }
          ] }
        ] }
      ] }
    ] } },
  "controller": { "post": "Tormach PathPilot Plasma", "synced_configuration": { "parts": {
    "X": { "coordinate": 0, "max_normal_speed": 1000.0 },
    "Y": { "coordinate": 1, "max_normal_speed": 1000.0 },
    "Z": { "coordinate": 2, "max_normal_speed": 120.0 }
  } } },
  "tooling": { "number_of_tools": 1 }
}
