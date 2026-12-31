//! STL reader of the import facade: binary and ASCII, from a slice or a
//! streamed file. The reader is `camcraft_geometry::mesh_read::stl`
//! (#3639); this module gives its results the facade's `ImportError`.
//!
//! Provenance: our own wrapper over our own reader of the public STL
//! layouts.

use std::io::{BufReader, Read, Seek};
use std::path::Path;

use camcraft_geometry::mesh_read::stl as reader;

use super::ImportError;
use crate::geometry::Mesh;

/// The one window that the streaming paths read through.
pub(super) use reader::READ_BUF_BYTES;

pub fn parse(data: &[u8]) -> Result<Mesh, ImportError> {
    Ok(reader::parse(data)?)
}

/// Stream a whole STL file from disk: the file never coexists with its
/// triangles (M5.3 E). `parse_file` and `parse` give the same verdicts.
pub fn parse_file(path: &Path) -> Result<Mesh, ImportError> {
    Ok(reader::parse_file(path)?)
}

pub(super) fn parse_stream<R: Read + Seek>(
    src: BufReader<R>,
    size: Option<u64>,
) -> Result<Mesh, ImportError> {
    Ok(reader::parse_stream(src, size)?)
}
