//! The stable content hash shared by document and library components.

use camcraft_tools::component::ToolComponent;
use camcraft_tools::component_geometry::ComponentGeometry;
use camcraft_tools::milling_cutter::MillingBody;

use super::component_wire::{geometry_dto, item_dto, milling_dto, running_dto};
use crate::schema::InsertRunning;

/// The content hash of a component without cutter facts or running data.
#[must_use]
pub fn content_hash(component: &ToolComponent, geometry: &ComponentGeometry) -> String {
    content_hash_with_facts(component, geometry, None, None)
}

/// FNV-1a 64 over the compact wire JSON of the content shared by
/// document rows and library entries. This omits ids, the library link,
/// the lathe body and the mesh record. With neither optional field, the
/// original name, item and geometry tuple keeps its historical hash.
#[must_use]
pub(crate) fn content_hash_with_facts(
    component: &ToolComponent,
    geometry: &ComponentGeometry,
    milling: Option<&MillingBody>,
    running: Option<&InsertRunning>,
) -> String {
    let content = (component.name(), item_dto(component.kind()), geometry_dto(geometry));
    // The write cannot fail, so the default is never taken: the value is
    // our own DTOs and a `Value`, every map key is a string, and
    // serde_json writes a non-finite number as null, not as an error.
    let bytes = if milling.is_none() && running.is_none() {
        serde_json::to_vec(&content)
    } else {
        let (name, item, geometry) = content;
        serde_json::to_vec(&(name, item, geometry, milling.map(milling_dto), running.map(running_dto)))
    }
    .unwrap_or_default();
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h = (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("fnv1a64:{h:016x}")
}
