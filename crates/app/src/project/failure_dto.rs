//! File mirror of the failure record of an operation (#4480).
//! Provenance: our own project format (design note of #4480).
//!
//! An optional key of `OperationDto`: an operation without a record writes
//! no key, so older files load and every file without a failure keeps its
//! bytes. An operation with a record has no success `stamp` key (the
//! record cleared it), so an older reader that ignores this key reads the
//! old cache as Stale, never as current: its post refuses it.

use serde::{Deserialize, Serialize};

use super::wire::corrupt;
use super::ProjectError;
use crate::operation::{GenFailure, GenStamp};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct FailureDto {
    /// The stamp of the inputs that the failed run read (raw digest).
    pub stamp: u64,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<[f64; 3]>,
    /// The refusal was about the program ahead (see `GenFailure::ahead`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ahead: bool,
}

impl FailureDto {
    #[must_use]
    pub fn from_failure(f: &GenFailure) -> Self {
        Self { stamp: f.stamp.0, message: f.message.clone(), at: f.at, ahead: f.ahead }
    }

    /// The record, or a refusal of a spot that is not a finite point.
    pub fn to_failure(&self, op: &str) -> Result<GenFailure, ProjectError> {
        if self.at.is_some_and(|p| p.iter().any(|c| !c.is_finite())) {
            return Err(corrupt(format!("operation '{op}': the failure spot is not a finite point")));
        }
        Ok(GenFailure { stamp: GenStamp(self.stamp), message: self.message.clone(), at: self.at, ahead: self.ahead })
    }
}
