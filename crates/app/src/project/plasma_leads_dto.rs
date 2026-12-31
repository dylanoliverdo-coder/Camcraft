//! The plasma lead plan in the project file (#4586): the lead style of
//! each end, the corner start, the edge start, the lead overrides of
//! single contours and the manual cut sequence. Plain keys, absent when
//! off - the additive law of `plasma_dto`, whose `PlasmaDto` holds the
//! keys. The waterjet and laser profiles hold the same keys (#5107,
//! [`LeadKeys`]). The MCP params patch reads the same keys.
//! Provenance: our own file format (`project/mod.rs`); the names are ours.

use serde::{Deserialize, Serialize};

use crate::plasma::{ContourLead, LeadPlan, LeadStyle};

/// The shape of a lead: `"arc"`, `"perpendicular"`, `"tangent"`, or
/// `{ "angled": <degrees from the tangent> }`.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum LeadStyleDto {
    #[default]
    Arc,
    Perpendicular,
    Tangent,
    Angled(f64),
}

impl LeadStyleDto {
    pub(super) fn is_arc(&self) -> bool {
        *self == LeadStyleDto::Arc
    }

    pub(super) fn from_style(s: LeadStyle) -> Self {
        match s {
            LeadStyle::Arc => LeadStyleDto::Arc,
            LeadStyle::Perpendicular => LeadStyleDto::Perpendicular,
            LeadStyle::Tangent => LeadStyleDto::Tangent,
            LeadStyle::Angled(a) => LeadStyleDto::Angled(a),
        }
    }

    pub(super) fn to_style(self) -> LeadStyle {
        match self {
            LeadStyleDto::Arc => LeadStyle::Arc,
            LeadStyleDto::Perpendicular => LeadStyle::Perpendicular,
            LeadStyleDto::Tangent => LeadStyle::Tangent,
            LeadStyleDto::Angled(a) => LeadStyle::Angled(a),
        }
    }
}

/// The lead override of one contour. `contour` counts from 1: the closed
/// contours in pick order, then the open runs. A blank key keeps the
/// value of the operation.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct ContourLeadDto {
    pub contour: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lead_in_style: Option<LeadStyleDto>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lead_out_style: Option<LeadStyleDto>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lead_in: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lead_out: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub corner_start: Option<bool>,
}

impl ContourLeadDto {
    pub(super) fn from_lead(c: &ContourLead) -> Self {
        ContourLeadDto {
            contour: number(c.contour),
            lead_in_style: c.style_in.map(LeadStyleDto::from_style),
            lead_out_style: c.style_out.map(LeadStyleDto::from_style),
            lead_in: c.lead_in,
            lead_out: c.lead_out,
            corner_start: c.corner_start,
        }
    }

    pub(super) fn to_lead(&self) -> ContourLead {
        ContourLead {
            contour: self.contour as usize,
            style_in: self.lead_in_style.map(LeadStyleDto::to_style),
            style_out: self.lead_out_style.map(LeadStyleDto::to_style),
            lead_in: self.lead_in,
            lead_out: self.lead_out,
            corner_start: self.corner_start,
        }
    }
}

/// A contour number for the file. A number past the file's range is
/// written as the largest, which names no contour and is refused.
pub(super) fn number(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// The six keys of a lead plan, as each sheet profile's file mirror
/// holds them (`lead_in_style`, `lead_out_style`, `corner_start`,
/// `edge_start`, `contour_leads`, `cut_sequence`; #4586, #5107).
pub(super) struct LeadKeys {
    pub lead_in_style: LeadStyleDto,
    pub lead_out_style: LeadStyleDto,
    pub corner_start: bool,
    pub edge_start: bool,
    pub contour_leads: Vec<ContourLeadDto>,
    pub cut_sequence: Vec<u32>,
}

impl LeadKeys {
    pub(super) fn from_plan(p: &LeadPlan) -> Self {
        LeadKeys {
            lead_in_style: LeadStyleDto::from_style(p.style_in),
            lead_out_style: LeadStyleDto::from_style(p.style_out),
            corner_start: p.corner_start,
            edge_start: p.edge_start,
            contour_leads: p.contours.iter().map(ContourLeadDto::from_lead).collect(),
            cut_sequence: p.order.iter().map(|&n| number(n)).collect(),
        }
    }

    pub(super) fn to_plan(&self) -> LeadPlan {
        LeadPlan {
            style_in: self.lead_in_style.to_style(),
            style_out: self.lead_out_style.to_style(),
            corner_start: self.corner_start,
            edge_start: self.edge_start,
            contours: self.contour_leads.iter().map(ContourLeadDto::to_lead).collect(),
            order: self.cut_sequence.iter().map(|&n| n as usize).collect(),
        }
    }
}
