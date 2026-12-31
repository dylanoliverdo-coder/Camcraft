//! #3643: the wire form of a component's mesh record (`mesh` of a
//! `components` row, v84): the file name its body was read from, and the
//! frames the user stored for an STL or OBJ. Our own JSON over our own
//! record; no vendor format was read or consulted.
//!
//! The law: strict. The record is display data only (the body itself is
//! in `geometry` or `lathe_body`), but it is still read whole: an empty
//! file name or frame name, a doubled frame name and a degenerate frame
//! are refused by name, and an unknown key is refused.

use serde::{Deserialize, Serialize};

use crate::schema::ComponentMesh;

use super::{PortDto, frame, frame_dto};

/// A component's mesh record on file.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct MeshDto {
    pub source: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub frames: Vec<PortDto>,
}

pub(super) fn mesh_dto(m: &ComponentMesh) -> MeshDto {
    MeshDto {
        source: m.source.clone(),
        frames: m.frames.iter().map(|(name, f)| PortDto { name: name.clone(), frame: frame_dto(f) }).collect(),
    }
}

pub(super) fn mesh(d: &MeshDto) -> Result<ComponentMesh, String> {
    let source = d.source.trim();
    if source.is_empty() {
        return Err("its mesh record names no file".to_owned());
    }
    let mut frames = Vec::with_capacity(d.frames.len());
    for p in &d.frames {
        let name = p.name.trim();
        if name.is_empty() {
            return Err("its mesh record has a frame with no name".to_owned());
        }
        if frames.iter().any(|(n, _)| n == name) {
            return Err(format!("its mesh record names the frame '{name}' twice"));
        }
        frames.push((name.to_owned(), frame(&p.frame, &format!("mesh frame '{name}'"))?));
    }
    Ok(ComponentMesh { source: source.to_owned(), frames })
}
