//! The fixture of the URDF machine tests (#3641): an invented 3-axis
//! gantry mill. A `.mch` file with a `kinematics.default.urdf` block, a
//! hand-written URDF file and one binary STL mesh, all written to a
//! temporary folder that removes itself.
//!
//! The machine (mm, machine frame, joint zero): a fixed bed with its top
//! at Z-5; a gantry on X, a carriage on Y and a ram on Z carry the
//! spindle, whose nose is at Z0. Each axis moves the tool with the
//! program axis (sign 1). The URDF X stop is -250..250, the `.mch` X
//! travel is -300..300 (a note); Y and Z agree with the `.mch` travel.
//!
//! Provenance: our own invented machine; the public URDF XML
//! specification (metres, radians) and the public binary STL layout.

use std::path::PathBuf;

/// The `kinematics.default.urdf` block of the fixture.
pub const URDF_BLOCK: &str = r#""urdf": { "file": "models/gantry.urdf",
      "joints": { "X": "x_rail", "Y": "y_rail", "Z": "z_ram" },
      "tool_link": "spindle", "table_link": "bed" }"#;

/// The URDF file of the fixture, metres and radians.
pub const URDF: &str = r#"<?xml version="1.0"?>
<robot name="test_gantry">
  <link name="bed"><collision><origin xyz="0 0 -0.03"/><geometry><box size="0.8 0.5 0.05"/></geometry></collision></link>
  <link name="gantry"><collision><origin xyz="0 0 0.4"/><geometry><box size="0.1 0.8 0.05"/></geometry></collision></link>
  <link name="carriage"><collision><origin xyz="0 0 0.3"/><geometry><box size="0.15 0.1 0.1"/></geometry></collision></link>
  <link name="ram"><collision><origin xyz="0 0 0.125"/><geometry><box size="0.1 0.1 0.15"/></geometry></collision></link>
  <link name="spindle"><collision><geometry><mesh filename="spindle.stl"/></geometry></collision></link>
  <joint name="x_rail" type="prismatic"><parent link="bed"/><child link="gantry"/><axis xyz="1 0 0"/>
    <limit lower="-0.25" upper="0.25" effort="100" velocity="1"/></joint>
  <joint name="y_rail" type="prismatic"><parent link="gantry"/><child link="carriage"/><axis xyz="0 1 0"/>
    <limit lower="-0.2" upper="0.2" effort="100" velocity="1"/></joint>
  <joint name="z_ram" type="prismatic"><parent link="carriage"/><child link="ram"/><axis xyz="0 0 1"/>
    <limit lower="-0.1" upper="0.4" effort="100" velocity="1"/></joint>
  <joint name="spindle_mount" type="fixed"><parent link="ram"/><child link="spindle"/></joint>
</robot>
"#;

/// The `.mch` text with `urdf` as the last entry of `kinematics.default`
/// (empty: no block).
pub fn mch(urdf: &str) -> String {
    let block = if urdf.is_empty() { String::new() } else { format!(",\n    {urdf}") };
    format!(
        r#"{{
  "general": {{ "model": "Test gantry URDF", "vendor": "Camcraft", "kind": "mill" }},
  "kinematics": {{ "default": {{
    "units": {{ "length": "mm", "angle": "degrees" }},
    "parts": [
      {{ "id": "base", "name": "table", "type": "table", "parts": [
        {{ "id": "x", "name": "X", "type": "linear", "travel": {{ "min": -300.0, "max": 300.0 }}, "parts": [
          {{ "id": "y", "name": "Y", "type": "linear", "travel": {{ "min": -200.0, "max": 200.0 }}, "parts": [
            {{ "id": "z", "name": "Z", "type": "linear", "travel": {{ "min": -100.0, "max": 400.0 }}, "parts": [
              {{ "id": "head", "name": "head", "type": "head",
                "spindle": {{ "min_speed": 100.0, "max_speed": 12000.0, "body_diameter": 80.0, "body_length": 50.0 }} }}
            ] }}
          ] }}
        ] }}
      ] }}
    ]{block}
  }} }},
  "controller": {{ "post": "Fanuc", "synced_configuration": {{ "parts": {{
    "X": {{ "coordinate": 0, "max_normal_speed": 5000.0, "max_rapid_speed": 10000.0 }},
    "Y": {{ "coordinate": 1, "max_normal_speed": 5000.0, "max_rapid_speed": 10000.0 }},
    "Z": {{ "coordinate": 2, "max_normal_speed": 3000.0, "max_rapid_speed": 8000.0 }}
  }} }} }}
}}
"#
    )
}

pub type Tri = [[f64; 3]; 3];

/// The 12 outward triangles of the box `lo..hi`.
pub fn box_tris(lo: [f64; 3], hi: [f64; 3]) -> Vec<Tri> {
    let c = |i: usize| -> [f64; 3] {
        [if i & 1 == 1 { hi[0] } else { lo[0] }, if i & 2 == 2 { hi[1] } else { lo[1] }, if i & 4 == 4 { hi[2] } else { lo[2] }]
    };
    let quads = [[0, 4, 6, 2], [1, 3, 7, 5], [0, 1, 5, 4], [2, 6, 7, 3], [0, 2, 3, 1], [4, 5, 7, 6]];
    quads.iter().flat_map(|q| [[c(q[0]), c(q[1]), c(q[2])], [c(q[0]), c(q[2]), c(q[3])]]).collect()
}

/// A binary STL of `tris` (metres).
pub fn binary_stl(tris: &[Tri]) -> Vec<u8> {
    let mut out = vec![b'b'; 80];
    out.extend_from_slice(&u32::try_from(tris.len()).expect("12 facets").to_le_bytes());
    for t in tris {
        out.extend_from_slice(&[0u8; 12]);
        for v in t {
            for x in v {
                out.extend_from_slice(&(*x as f32).to_le_bytes());
            }
        }
        out.extend_from_slice(&0u16.to_le_bytes());
    }
    out
}

/// The fixture written to a fresh folder, removed on drop.
pub struct Mill(PathBuf);

impl Mill {
    /// The fixture with the standard `.mch`, URDF and spindle mesh.
    pub fn new(tag: &str) -> Self {
        Self::with(tag, &mch(URDF_BLOCK), URDF)
    }

    /// The fixture with `mch` and `urdf` as the two texts.
    pub fn with(tag: &str, mch: &str, urdf: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("cc-simview-urdf-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("models")).expect("the fixture folder is made");
        let m = Self(dir);
        m.write("mill.mch", mch.as_bytes());
        m.write("models/gantry.urdf", urdf.as_bytes());
        m.write("models/spindle.stl", &binary_stl(&box_tris([-0.04, -0.04, 0.0], [0.04, 0.04, 0.05])));
        m
    }

    pub fn write(&self, rel: &str, bytes: &[u8]) {
        std::fs::write(self.0.join(rel), bytes).expect("the fixture file is written");
    }

    pub fn remove(&self, rel: &str) {
        std::fs::remove_file(self.0.join(rel)).expect("the fixture file is removed");
    }

    pub fn path(&self, rel: &str) -> String {
        self.0.join(rel).to_string_lossy().into_owned()
    }
}

impl Drop for Mill {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
