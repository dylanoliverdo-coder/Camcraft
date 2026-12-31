//! Where the file's product structure places each body (#6707). An assembly
//! STEP file keeps a part's solid once, in the part's own frame, and places
//! it by its occurrences: an occurrence transformation or a mapped item, one
//! for each placed copy. The reader builds each solid item in its own frame
//! and does not apply those placements yet. So a solid or sheet item is read
//! only when the structure places it one time at the identity, or does not
//! place it. A body that the structure moves, turns or places more than one
//! time is refused by name: it would land at another place, or one copy only.
//! Provenance: ISO 10303-44 (product structure: NEXT_ASSEMBLY_USAGE_OCCURRENCE,
//! CONTEXT_DEPENDENT_SHAPE_REPRESENTATION, ITEM_DEFINED_TRANSFORMATION,
//! MAPPED_ITEM), read through solidcore's public API
//! (`solidcore_record::step::product::read`, `solidcore_ops::placed_bodies`).
//! No HSMWorks material consulted.

use std::collections::BTreeMap;

use solidcore_record::step::product::ProductStructure;

/// A body placement in the file's world frame, in millimetres, as
/// `solidcore_ops::placed_bodies` writes it: rows 0 to 2 the images of x, y
/// and z, row 3 the translation.
type Matrix4 = [[f64; 4]; 4];

/// The largest difference from the identity that still is the identity, in
/// each entry of rows 0 to 2 (no unit) and of the translation row (mm).
const SAME_TURN: f64 = 1e-9;
const SAME_MM: f64 = 1e-6;

/// The placements of each body that the product structure places.
pub(crate) struct Placements {
    by_item: BTreeMap<u64, Vec<Matrix4>>,
    /// The structure could not be read or expanded: no placement is proved.
    error: Option<String>,
}

impl Placements {
    /// Expands the product structure of a file, as
    /// `solidcore_record::step::product::read` gave it, into body
    /// placements. A file with no product structure places no body.
    pub(crate) fn read(structure: &Result<ProductStructure, String>) -> Self {
        let placed = structure
            .as_ref()
            .map_err(String::clone)
            .and_then(solidcore_ops::placed_bodies);
        match placed {
            Ok(placed) => {
                let mut by_item: BTreeMap<u64, Vec<Matrix4>> = BTreeMap::new();
                for b in placed {
                    by_item.entry(b.entity).or_default().push(b.transform);
                }
                Self {
                    by_item,
                    error: None,
                }
            }
            Err(e) => Self {
                by_item: BTreeMap::new(),
                error: Some(e),
            },
        }
    }

    /// Why the body `item` (named `name`) cannot be read where it stands,
    /// or `None` when it can.
    pub(crate) fn refusal(&self, item: u64, name: &str) -> Option<String> {
        if let Some(e) = &self.error {
            return Some(format!(
                "the file's assembly structure cannot be read ({e}), so the place of body #{item} \
                 '{name}' is not proved"
            ));
        }
        match self.by_item.get(&item).map(Vec::as_slice) {
            None | Some([]) => None,
            Some([m]) if is_identity(m) => None,
            Some([m]) => {
                let t = m[3];
                let turn = if turns(m) { ", and turned" } else { "" };
                Some(format!(
                    "body #{item} '{name}' is placed by the file's assembly at another place \
                     (moved by {:.3}, {:.3}, {:.3} mm{turn}): assembly placements are not \
                     imported yet",
                    t[0], t[1], t[2]
                ))
            }
            Some(all) => Some(format!(
                "body #{item} '{name}' is placed {} times by the file's assembly: placed copies \
                 are not imported yet",
                all.len()
            )),
        }
    }
}

/// Rows 0 to 2 differ from the identity's: the placement turns, mirrors or
/// scales the body. An entry that is not a number differs too.
fn turns(m: &Matrix4) -> bool {
    !m.iter().take(3).enumerate().all(|(r, row)| {
        row.iter()
            .enumerate()
            .all(|(c, v)| (v - if r == c { 1.0 } else { 0.0 }).abs() <= SAME_TURN)
    })
}

/// No turn, no move: the body stands where its own frame puts it. An entry
/// that is not a number is not the identity.
fn is_identity(m: &Matrix4) -> bool {
    let [x, y, z, w] = m[3];
    !turns(m) && [x, y, z].iter().all(|t| t.abs() <= SAME_MM) && (w - 1.0).abs() <= SAME_TURN
}

#[cfg(test)]
mod tests {
    use super::{Matrix4, is_identity, turns};

    const I: Matrix4 = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];

    #[test]
    fn the_identity_holds_within_its_tolerances_only() {
        assert!(is_identity(&I));
        let mut near = I;
        near[3] = [5e-7, -5e-7, 0.0, 1.0];
        near[0][1] = 5e-10;
        assert!(is_identity(&near), "under 1e-6 mm and 1e-9");
        let mut moved = I;
        moved[3][2] = 2e-6;
        assert!(
            !is_identity(&moved) && !turns(&moved),
            "a move of 2e-6 mm is a move, not a turn"
        );
        let mut turned = I;
        turned[0] = [0.0, 1.0, 0.0, 0.0];
        turned[1] = [-1.0, 0.0, 0.0, 0.0];
        assert!(turns(&turned) && !is_identity(&turned));
        let mut scaled = I;
        scaled[2][2] = 2.0;
        assert!(turns(&scaled), "a scale is no identity");
    }

    #[test]
    fn an_entry_that_is_not_a_number_is_no_identity() {
        for (r, c) in [(0, 0), (1, 2), (2, 3), (3, 0), (3, 3)] {
            let mut m = I;
            m[r][c] = f64::NAN;
            assert!(!is_identity(&m), "NaN at [{r}][{c}]");
        }
        let mut m = I;
        m[1][1] = f64::INFINITY;
        assert!(turns(&m) && !is_identity(&m));
    }
}
