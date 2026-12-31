//! #6366: whether one loop crosses itself, as a typed answer so that a caller
//! need not read an error message. Provenance: our own, over the even-odd
//! decomposition that `Region::new` already refuses on; no outside source.

use super::*;

impl Loop {
    /// True when the loop crosses itself, so that `Region::new` refuses it.
    pub fn crosses_itself(&self) -> Result<bool, GeoError> {
        Ok(union_subjects_64(&vec![self.to_path64()?], FillRule::EvenOdd).len() > 1)
    }
}
