//! Per-contour role and direction overrides for plasma cutting (#1870).
//!
//! When a DXF sketch is cut without a 3D part solid, per-chain overrides
//! can mark a standalone contour as `Inside` (hole) or force an enclosed
//! contour `Outside` (outer profile). Natural nesting parity cannot judge
//! those cuts directly because a standalone hole's scrap lies inside it
//! while its surviving plate lies outside. This module applies those
//! overrides and builds per-contour material regions for the kerf law.
//!
//! Provenance: see the module head (`super`): Hypertherm's published
//! cut-quality guidance (outer contours clockwise, holes counter-clockwise)
//! and first-principles even-odd nesting parity; our own words and code.

use crate::cl::{ContourRole, Toolpath};
use crate::geo2d::{Loop, Point2, Region};
use crate::machining2d::GenError;
use crate::sheet::laws::kerf_law;
use crate::sheet::nest::{self, Contour};
use crate::sheet::{Lit, Voice};

use super::ContourOverride;

/// Apply `loop_overrides` to closed contours in `contours` and return a
/// parallel vector of per-contour `reverse` flags (one entry per contour).
pub(super) fn apply_overrides(
    contours: &mut [Contour],
    loop_overrides: &[ContourOverride],
) -> Result<Vec<bool>, GenError> {
    let mut reverses = vec![false; contours.len()];
    let mut closed_idx = 0usize;
    for (k, c) in contours.iter_mut().enumerate() {
        if c.role == ContourRole::Open {
            continue;
        }
        if let Some(&ov) = loop_overrides.get(closed_idx) {
            if let Some(role) = ov.role {
                if role == ContourRole::Open {
                    return Err(Voice::PLASMA.invalid(format!(
                        "closed contour {} cannot use an open-chain role override",
                        closed_idx + 1
                    )));
                }
                c.role = role;
            }
            reverses[k] = ov.reverse;
        }
        closed_idx += 1;
    }
    Ok(reverses)
}

/// Whether every closed contour's `role` matches its natural nesting parity.
pub(super) fn roles_match_natural(cs: &[Contour]) -> bool {
    for c in cs {
        if c.role == ContourRole::Open {
            continue;
        }
        let mut depth = 0usize;
        let mut at = c.parent;
        while let Some(p) = at {
            depth += 1;
            if depth > cs.len() {
                break;
            }
            at = cs.get(p).and_then(|q| q.parent);
        }
        let natural = if depth % 2 == 1 { ContourRole::Inner } else { ContourRole::Outer };
        if c.role != natural {
            return false;
        }
    }
    true
}

pub(super) enum ForbiddenMap {
    Empty,
    Shared { region: Region, by_nesting: bool },
    PerContour(Vec<Option<Region>>),
}

impl ForbiddenMap {
    pub(super) fn of(&self, k: usize) -> Option<&Region> {
        match self {
            Self::Empty => None,
            Self::Shared { region, .. } => Some(region),
            Self::PerContour(per) => per.get(k).and_then(Option::as_ref),
        }
    }

    pub(super) fn judge(
        &self,
        path: &Toolpath,
        lit: &[Lit],
        order: &[usize],
        notes: &mut Vec<String>,
    ) -> Result<(), GenError> {
        match self {
            Self::Shared { region, by_nesting } => {
                kerf_law(path, lit, region, Voice::PLASMA).map_err(|e| e.with_ghost(path))?;
                if *by_nesting {
                    notes.push("plasma: no part silhouette given - the part is read from the picked contours by nesting, and the leads and the kerf law are judged against it".into());
                }
            }
            Self::PerContour(per) => {
                for sp in lit {
                    if sp.role == ContourRole::Open {
                        continue;
                    }
                    if let Some(&k) = order.get(sp.contour as usize)
                        && let Some(Some(region)) = per.get(k)
                    {
                        kerf_law(path, &[*sp], region, Voice::PLASMA).map_err(|e| e.with_ghost(path))?;
                    }
                }
                notes.push("plasma: no part silhouette given - each contour is judged against its assigned side (inside/outside)".into());
            }
            Self::Empty => {
                notes.push("plasma: no part silhouette to judge - roles read by nesting, the kerf law not run".into());
            }
        }
        Ok(())
    }
}

pub(super) fn build_forbidden(
    cs: &[Contour],
    part: &Region,
    offset_dist: f64,
    pad: f64,
) -> Result<ForbiddenMap, GenError> {
    if !part.is_empty() {
        return Ok(ForbiddenMap::Shared {
            region: part.offset(offset_dist)?,
            by_nesting: false,
        });
    }
    if roles_match_natural(cs) {
        let nested = nest::part_by_nesting(cs)?;
        if nested.is_empty() {
            return Ok(ForbiddenMap::Empty);
        }
        return Ok(ForbiddenMap::Shared {
            region: nested.offset(offset_dist)?,
            by_nesting: true,
        });
    }
    let sheet_box = build_sheet_box(cs, pad)?;
    let mut per = vec![None; cs.len()];
    for (k, c) in cs.iter().enumerate() {
        if c.role == ContourRole::Open {
            continue;
        }
        let mat = material_for(k, cs, &sheet_box)?;
        if !mat.is_empty() {
            per[k] = Some(mat.offset(offset_dist)?);
        }
    }
    Ok(ForbiddenMap::PerContour(per))
}

fn build_sheet_box(cs: &[Contour], pad: f64) -> Result<Region, GenError> {
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for p in cs.iter().filter(|c| c.role != ContourRole::Open).flat_map(|c| &c.pts) {
        min_x = min_x.min(p.x);
        min_y = min_y.min(p.y);
        max_x = max_x.max(p.x);
        max_y = max_y.max(p.y);
    }
    if !min_x.is_finite() {
        return Ok(Region::empty());
    }
    let b = Loop::new(vec![
        Point2::new(min_x - pad, min_y - pad),
        Point2::new(max_x + pad, min_y - pad),
        Point2::new(max_x + pad, max_y + pad),
        Point2::new(min_x - pad, max_y + pad),
    ])?;
    Ok(Region::new(vec![b])?)
}

/// Painter's algorithm in descending contour area to reconstruct the surviving
/// plate region around contour `k` given explicit per-contour roles.
fn material_for(k: usize, cs: &[Contour], sheet_box: &Region) -> Result<Region, GenError> {
    // Find outermost ancestor of `k` (or `k` itself if unparented).
    let mut top = k;
    let mut hops = 0usize;
    while let Some(p) = cs.get(top).and_then(|c| c.parent) {
        hops += 1;
        if hops > cs.len() {
            break;
        }
        top = p;
    }
    let mut reg = if cs[top].role == ContourRole::Inner {
        sheet_box.clone()
    } else {
        Region::empty()
    };

    // If `k` is forced `Outer` directly inside consecutive `Outer` ancestors
    // without an intervening `Inner` hole, skip those strict `Outer` ancestors
    // so `k`'s exterior kerf is not flagged against them.
    let mut skip = vec![false; cs.len()];
    if cs[k].role == ContourRole::Outer {
        let mut up = cs[k].parent;
        let mut depth = 0usize;
        while let Some(u) = up {
            depth += 1;
            if depth > cs.len() || cs[u].role != ContourRole::Outer {
                break;
            }
            skip[u] = true;
            up = cs[u].parent;
        }
    }

    let mut closed: Vec<usize> = (0..cs.len()).filter(|&i| cs[i].role != ContourRole::Open).collect();
    closed.sort_by(|&a, &b| cs[b].area.total_cmp(&cs[a].area));
    for j in closed {
        if skip[j] {
            continue;
        }
        let r_j = Region::new(vec![Loop::new(cs[j].pts.clone())?])?;
        reg = if cs[j].role == ContourRole::Outer {
            reg.union(&r_j)?
        } else {
            reg.difference(&r_j)?
        };
    }
    Ok(reg)
}
