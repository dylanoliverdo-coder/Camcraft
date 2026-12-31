//! One shown name for each row of the operation list, at the load (#8984).
//! Before #8984 the app could save two rows with one name, and the load then
//! refused the file. The user has no other way to open such a file, so the
//! load drops the label that conflicts and says so. The row then shows its
//! key, and a key is always its own (`row_checks`, and the rule below).
//!
//! Provenance: our own document model; the rule is that of `row_names`.

use std::collections::HashSet;

use super::EntityDto;

/// Drop each label that is the key of another row or the label of an
/// earlier row, in file order. One note for each label dropped. One pass is
/// enough: a label that stays is no other row's key, so the key that a
/// dropped label uncovers is free.
pub(super) fn settle(entities: &mut [EntityDto]) -> Vec<String> {
    let keys: HashSet<String> = entities
        .iter()
        .filter(|e| e.operation.is_some() || e.pattern.is_some() || e.entry.is_some())
        .map(|e| e.name.clone())
        .collect();
    let mut shown: HashSet<String> = HashSet::new();
    let mut notes = Vec::new();
    for dto in entities {
        let (what, label) = if let Some(op) = &mut dto.operation {
            ("operation", &mut op.label)
        } else if let Some(p) = &mut dto.pattern {
            ("pattern folder", &mut p.label)
        } else {
            continue;
        };
        let Some(name) = label.clone().filter(|l| *l != dto.name) else { continue };
        if keys.contains(&name) || !shown.insert(name.clone()) {
            *label = None;
            notes.push(format!(
                "{what} '{}' had the name '{name}', which another row of the operation list also has; \
                 it now shows '{}' - rename it if you want a different name",
                dto.name, dto.name
            ));
        }
    }
    notes
}
