//! #1531: one level's facet outlines merged two at a time.
//!
//! Provenance: merging neighbours in pairs is a textbook reduction. The
//! simulator's avoid region and the nesting cuts merge the same way. No
//! vendor material consulted.
//!
//! ## The laws here
//!
//! - **Same outlines, same refusals.** Each outline becomes its own
//!   region first, through [`Region::union_all`]. That refuses an
//!   outline that crosses itself, as one union of all of them does.
//! - **A hole is never filled.** A merged region can have holes, and
//!   [`Region::union`] keeps them. `Region::union_all` reads every loop
//!   as material and would fill them, so it never gets a merged region.
//! - **The order is fixed.** Neighbours merge in mesh order, and one left
//!   over at a stage moves on to the next. The same mesh gives the same
//!   region each time.
//! - **The stages are limited.** Each stage can add rounding error, so
//!   the pad's budget (`contact.rs`) covers [`MAX_STAGES`] of them. More
//!   outlines than that allows are refused before any union runs.

use crate::geo2d::{Loop, Region};
use crate::machining2d::GenError;

/// The most merge stages at one level. 2^26 is 67,108,864 outlines, and
/// a facet gives at most one. The largest facet budget for one model is
/// 60,000,000. A selection can join several models, so that budget alone
/// doesn't limit the count.
pub(super) const MAX_STAGES: u32 = 26;

/// How many stages `count` regions take: `ceil(log2(count))`, and 0 for
/// none or one.
pub(super) fn stages(count: usize) -> u32 {
    usize::BITS - count.saturating_sub(1).leading_zeros()
}

/// Refuses more outlines than [`MAX_STAGES`] can merge.
pub(super) fn check_count(count: usize) -> Result<(), GenError> {
    if stages(count) > MAX_STAGES {
        return Err(GenError::Invalid(format!(
            "shaped waterline can merge at most {} facet outlines at one level, not {count}",
            1u64 << MAX_STAGES
        )));
    }
    Ok(())
}

/// Each outline as its own region. An outline that crosses itself is
/// refused.
pub(super) fn own_regions(outlines: Vec<Loop>) -> Result<Vec<Region>, GenError> {
    outlines.into_iter().map(|l| Ok(Region::union_all(vec![l])?)).collect()
}

/// The union of `regions`, merged in pairs until one is left.
pub(super) fn merge_pairs(mut regions: Vec<Region>) -> Result<Region, GenError> {
    while regions.len() > 1 {
        let mut next = Vec::with_capacity(regions.len().div_ceil(2));
        let mut rest = regions.into_iter();
        while let Some(a) = rest.next() {
            next.push(match rest.next() {
                Some(b) => a.union(&b)?,
                None => a,
            });
        }
        regions = next;
    }
    Ok(regions.pop().unwrap_or_default())
}

/// The union of all the outlines. They are all material.
pub(super) fn union_outlines(outlines: Vec<Loop>) -> Result<Region, GenError> {
    check_count(outlines.len())?;
    merge_pairs(own_regions(outlines)?)
}
