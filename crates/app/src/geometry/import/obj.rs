//! Wavefront OBJ reader of the import facade. The reader is
//! `camcraft_geometry::mesh_read::obj` (#3639); this module gives its
//! results the facade's `ImportError`.
//!
//! Provenance: our own wrapper over our own reader of the public OBJ line
//! grammar.

use super::ImportError;
use crate::geometry::Mesh;

pub fn parse(data: &[u8]) -> Result<Mesh, ImportError> {
    Ok(camcraft_geometry::mesh_read::obj::parse(data)?)
}
