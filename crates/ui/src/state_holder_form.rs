//! #4338 (U12 of #3663): the shape of a document holder as the holder form
//! edits it (`holder_library::HolderShape::of`), read when the row
//! changes and kept: the form compares its draft with the row's shape on
//! each frame, and a still frame reads no shape again (`shape_reads`).
//! Provenance: our own cache over our own holder shape; no HSMWorks
//! material involved.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;

use camcraft_app::component::{ADAPTIVE_PORT, ComponentKind, ToolComponent};
use camcraft_app::component_geometry::ComponentGeometry;
use camcraft_app::connection_code::ConnectionCode;
use camcraft_app::holder_library::HolderShape;
use camcraft_app::schema::DocumentComponent;

use super::{ComponentGroup, ComponentRow, State, group_of};

type Kept = Option<((ComponentKind, ComponentGeometry), Option<HolderShape>)>;
type HolderGroups = BTreeMap<String, Vec<ToolComponent>>;
type KeptGroups = Option<(Rc<Vec<ComponentRow>>, Rc<HolderGroups>)>;

thread_local! {
    static KEPT: RefCell<Kept> = const { RefCell::new(None) };
    static READS: Cell<u64> = const { Cell::new(0) };
    static GROUPS: RefCell<KeptGroups> = const { RefCell::new(None) };
    #[cfg(test)]
    static GROUP_BUILDS: Cell<u64> = const { Cell::new(0) };
}

impl State {
    /// The document's holders by machine-side connection, from the applied
    /// component rows. An unapplied taper edit does not move a rail row.
    pub(crate) fn document_holders_by_taper(&mut self) -> Rc<HolderGroups> {
        let rows = self.component_derived(None).rows;
        GROUPS.with(|kept| {
            let mut kept = kept.borrow_mut();
            if let Some((input, groups)) = kept.as_ref()
                && Rc::ptr_eq(input, &rows)
            {
                return Rc::clone(groups);
            }
            #[cfg(test)]
            GROUP_BUILDS.with(|n| n.set(n.get().saturating_add(1)));
            let mut groups = HolderGroups::new();
            for (row, _, _) in rows.iter() {
                let ComponentKind::AdaptiveItem { mcs, .. } = row.component.kind() else {
                    continue;
                };
                if group_of(&row.component) == ComponentGroup::Holders || *mcs == ConnectionCode::Tts {
                    groups.entry(mcs.to_string()).or_default().push(row.component.clone());
                }
            }
            let groups = Rc::new(groups);
            *kept = Some((rows, Rc::clone(&groups)));
            groups
        })
    }

    #[cfg(test)]
    pub(crate) fn holder_group_builds() -> u64 {
        GROUP_BUILDS.with(Cell::get)
    }
}

/// The shape reads on this thread - a still frame adds none.
#[cfg(test)]
#[must_use]
pub fn shape_reads() -> u64 {
    READS.with(Cell::get)
}

/// The shape of holder `row`, when the holder form can edit it: a spindle
/// holder whose outline is the holder library's outline of a shape.
#[must_use]
pub fn shape_of(row: &DocumentComponent) -> Option<HolderShape> {
    if group_of(&row.component) != ComponentGroup::Holders {
        return None;
    }
    KEPT.with(|k| {
        let mut k = k.borrow_mut();
        if let Some(((kind, geometry), shape)) = k.as_ref()
            && kind == row.component.kind()
            && *geometry == row.geometry
        {
            return *shape;
        }
        READS.with(|r| r.set(r.get().saturating_add(1)));
        let shape = HolderShape::of(row.component.kind(), &row.geometry, ADAPTIVE_PORT);
        *k = Some(((row.component.kind().clone(), row.geometry.clone()), shape));
        shape
    })
}
