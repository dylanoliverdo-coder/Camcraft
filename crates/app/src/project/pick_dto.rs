//! The file mirror of a geometry pick: an operation's source, a named entity's feature, and a DXF sketch chain's id. Split from `file.rs` along that seam (#987 source budget); structure only.
//!
//! Provenance: our own project-file format; the chain id is #1864's
//! 32-digit hex encoding.

use serde::{Deserialize, Serialize};

/// The file mirror of `operation::SrcRef` (names, like everywhere else).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum SrcDto {
    Stock,
    Entity { name: String },
    Selection { items: Vec<GeoSelDto> },
}

/// The file mirror of `operation::GeoSel`: a named entity and one of its
/// feature ids. Ids are geometry hashes (stable ids), not positions, so a
/// saved pick survives save/load and facet reorder.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct GeoSelDto {
    pub entity: String,
    pub feature: FeatureSelDto,
}

/// #1864: 32-digit lowercase hex encoding of [`sketch_chains::ChainId`].
///
/// [`sketch_chains::ChainId`]: crate::geometry::sketch_chains::ChainId
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChainIdDto(pub crate::geometry::sketch_chains::ChainId);

impl Serialize for ChainIdDto {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for ChainIdDto {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        crate::geometry::sketch_chains::parse_chain_id_hex(&s)
            .map(ChainIdDto)
            .ok_or_else(|| serde::de::Error::custom(format!("invalid sketch chain id '{s}' - expected 32 lowercase hex digits")))
    }
}

/// The file mirror of `operation::FeatureSel`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum FeatureSelDto {
    Face { id: u64 },
    Chain { id: u64 },
    Patch { id: u64 },
    /// M13.4: additive - files written before it never carry the tag,
    /// so they load unchanged.
    Vertex { id: u64 },
    /// #1864: canonical 32-digit hex `ChainId` on a DXF sketch entity.
    SketchChain { id: ChainIdDto },
    /// #1864: named layer on a DXF sketch entity.
    SketchLayer { layer: String },
}
