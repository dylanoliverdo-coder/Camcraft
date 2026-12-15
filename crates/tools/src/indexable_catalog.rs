//! #6120: clean-room built-in starter catalog of indexable milling cutter
//! bodies and ISO 1832 inserts across the four common milling families:
//! 1. 90-degree square-shoulder end mill (APMT 1135 class)
//! 2. 45-degree face mill (SEKT / SEHT 1204 class)
//! 3. High-feed mill (15-degree lead angle, WNMU 0604 class)
//! 4. Round-insert / toroidal mill (RPMT 1204 class)
//!
//! Provenance: public ISO 1832 / ISO 13399 designation geometry and general
//! machine-tool handbook cutting practice. No vendor catalog file copied.

use crate::component::{ComponentKind, CuttingItem, InsertSeat, ToolComponent};
use crate::component_geometry::{ComponentBody, ComponentGeometry};
use crate::connection_code::ConnectionCode;
use crate::cutting::{ToolMaterial, WorkMaterial};
use crate::cutting_rows::CuttingRow;
use crate::frame::Frame;
use crate::insert_codes::{Clearance, Hand, InsertShape};
use crate::insert_iso1832::{Corner, InsertSpec, Thickness};
use crate::insert_seat::{Clamping, HolderStyle, InsertSeatSpec};
use crate::milling_cutter::{BodyMaterial, MillingBody};
use crate::spun::SpunPoint;

/// The four starter indexable milling families.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IndexableFamily {
    SquareShoulder90,
    FaceMill45,
    HighFeed,
    RoundInsert,
}

impl IndexableFamily {
    /// All four starter families in display order.
    pub const ALL: [Self; 4] = [
        Self::SquareShoulder90,
        Self::FaceMill45,
        Self::HighFeed,
        Self::RoundInsert,
    ];

    /// Short display label for the family.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::SquareShoulder90 => "90° square-shoulder mill",
            Self::FaceMill45 => "45° face mill",
            Self::HighFeed => "High-feed mill",
            Self::RoundInsert => "Round-insert mill",
        }
    }
}

/// One built-in starter cutter body entry.
#[derive(Clone, Debug, PartialEq)]
pub struct StarterBody {
    pub family: IndexableFamily,
    pub component: ToolComponent,
    pub geometry: ComponentGeometry,
    pub milling: MillingBody,
}

/// One built-in starter indexable insert entry.
#[derive(Clone, Debug, PartialEq)]
pub struct StarterInsert {
    pub family: IndexableFamily,
    pub component: ToolComponent,
    pub insert_grade: &'static str,
    pub tool_material: ToolMaterial,
    pub cutting: Vec<CuttingRow>,
}

/// Decoded ISO 1832 geometry summary for display and inspection.
#[derive(Clone, Debug, PartialEq)]
pub struct DecodedInsert {
    pub code: String,
    pub shape: InsertShape,
    pub inscribed_circle_mm: Option<f64>,
    pub corner_radius_mm: f64,
    pub edge_length_mm: f64,
    pub clearance_deg: Option<f64>,
}

/// Decode the user-visible ISO 1832 geometry fields from an [`InsertSpec`].
#[must_use]
pub fn decode_insert(spec: &InsertSpec) -> DecodedInsert {
    let corner_radius_mm = match spec.corner {
        Corner::Round => 0.5 * f64::from(spec.size),
        Corner::Facet { .. } => 0.0,
        other => other.nose_radius_mm().unwrap_or(0.0),
    };
    let inscribed_circle_mm = if spec.shape == InsertShape::R {
        Some(f64::from(spec.size))
    } else {
        spec.inscribed_circle_mm()
    };
    DecodedInsert {
        code: spec.to_string(),
        shape: spec.shape,
        inscribed_circle_mm,
        corner_radius_mm,
        edge_length_mm: f64::from(spec.size),
        clearance_deg: spec.clearance.degrees(),
    }
}

/// Failure building a built-in starter indexable milling catalog entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StarterCatalogError {
    pub entry: String,
    pub reason: String,
}

impl StarterCatalogError {
    fn new(entry: impl Into<String>, reason: impl Into<String>) -> Self {
        Self { entry: entry.into(), reason: reason.into() }
    }
}

impl std::fmt::Display for StarterCatalogError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "starter indexable catalog entry '{}': {}", self.entry, self.reason)
    }
}

impl std::error::Error for StarterCatalogError {}

fn cyl_body(id: &str, len: f64, r: f64) -> Result<ComponentBody, StarterCatalogError> {
    let p = SpunPoint::line;
    ComponentBody::new(vec![p(0.0, 0.0), p(0.0, r), p(len, r), p(len, 0.0)], -len)
        .map_err(|e| StarterCatalogError::new(id, e.to_string()))
}

#[allow(clippy::too_many_arguments)]
fn make_body(
    family: IndexableFamily,
    id: &str,
    name: &str,
    seat: InsertSeatSpec,
    dc: f64,
    kapr_deg: f64,
    apmx: f64,
    default_seats: u32,
    max_ramp_angle_deg: f64,
    reach_mm: f64,
) -> Result<StarterBody, StarterCatalogError> {
    let mcs = ConnectionCode::Cylindrical { d: 20.0 };
    let kind = ComponentKind::ToolItem {
        mcs,
        seats: vec![InsertSeat { port: "CSW1".into(), spec: seat }],
    };
    let component = ToolComponent::new(id, name, kind)
        .map_err(|e| StarterCatalogError::new(id, e.to_string()))?;
    let seat_frame = Frame::new([0.5 * dc, 0.0, -reach_mm], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0])
        .map_err(|e| StarterCatalogError::new(id, e.to_string()))?;
    let cyl_len = (reach_mm - apmx - 1.0).max(10.0);
    let cyl_r = (0.45 * dc).min(18.0);
    let geometry = ComponentGeometry::new(
        vec![("CSW1".into(), seat_frame)],
        Some(cyl_body(id, cyl_len, cyl_r)?),
        None,
    )
    .map_err(|e| StarterCatalogError::new(id, e.to_string()))?;
    let milling = MillingBody {
        dc,
        kapr_deg,
        apmx,
        center_cutting: false,
        seat_count: Some(default_seats),
        max_ramp_angle_deg: Some(max_ramp_angle_deg),
        body_material: Some(BodyMaterial::AlloySteel),
        engaged_edges_per_insert: Some(1),
    };
    Ok(StarterBody { family, component, geometry, milling })
}

fn make_insert(
    family: IndexableFamily,
    id: &str,
    name: &str,
    iso_code: &str,
    insert_grade: &'static str,
    cutting: Vec<CuttingRow>,
) -> Result<StarterInsert, StarterCatalogError> {
    let spec = InsertSpec::parse(iso_code)
        .map_err(|e| StarterCatalogError::new(id, e.to_string()))?;
    let component = ToolComponent::new(
        id,
        name,
        ComponentKind::CuttingItem(CuttingItem::Insert(spec)),
    )
    .map_err(|e| StarterCatalogError::new(id, e.to_string()))?;
    Ok(StarterInsert {
        family,
        component,
        insert_grade,
        tool_material: ToolMaterial::Carbide,
        cutting,
    })
}

fn seat(
    id: &str,
    shape: InsertShape,
    style: char,
    clearance: Clearance,
    size: u8,
    thickness: &str,
) -> Result<InsertSeatSpec, StarterCatalogError> {
    let style = HolderStyle::from_letter(style)
        .ok_or_else(|| StarterCatalogError::new(id, format!("unknown holder style '{style}'")))?;
    Ok(InsertSeatSpec {
        clamping: Clamping::S,
        shape,
        style,
        clearance,
        hand: Hand::R,
        size,
        thickness: Thickness::from_code(thickness),
    })
}

/// The four built-in indexable milling cutter bodies (one per starter family).
pub fn starter_bodies() -> Result<Vec<StarterBody>, StarterCatalogError> {
    Ok(vec![
        make_body(
            IndexableFamily::SquareShoulder90,
            "builtin:body:square-shoulder-25-apmt1135",
            "Square-shoulder mill Ø25 (APMT 1135)",
            seat("builtin:body:square-shoulder-25-apmt1135", InsertShape::A, 'A', Clearance::P, 11, "35")?,
            25.0, 90.0, 9.0, 3, 3.0, 45.0,
        )?,
        make_body(
            IndexableFamily::FaceMill45,
            "builtin:body:face-mill-50-se1204",
            "45° face mill Ø50 (SEKT/SEHT 1204)",
            seat("builtin:body:face-mill-50-se1204", InsertShape::S, 'D', Clearance::E, 12, "04")?,
            50.0, 45.0, 5.0, 5, 0.0, 45.0,
        )?,
        make_body(
            IndexableFamily::HighFeed,
            "builtin:body:high-feed-32-wnmu0604",
            "High-feed mill Ø32 (WNMU 0604)",
            seat("builtin:body:high-feed-32-wnmu0604", InsertShape::W, 'A', Clearance::N, 6, "04")?,
            32.0, 15.0, 1.5, 4, 2.0, 45.0,
        )?,
        make_body(
            IndexableFamily::RoundInsert,
            "builtin:body:round-insert-32-rpmt1204",
            "Round-insert mill Ø32 (RPMT 1204)",
            seat("builtin:body:round-insert-32-rpmt1204", InsertShape::R, 'A', Clearance::P, 12, "04")?,
            32.0, 90.0, 5.0, 3, 4.0, 45.0,
        )?,
    ])
}

/// The twelve built-in indexable milling inserts (three per starter family).
pub fn starter_inserts() -> Result<Vec<StarterInsert>, StarterCatalogError> {
    let al_steel = |rpm_al: f64, f_al: f64, rpm_st: f64, f_st: f64| {
        vec![
            CuttingRow::plain(Some(WorkMaterial::Aluminium6061), rpm_al, f_al),
            CuttingRow::plain(Some(WorkMaterial::MildSteel), rpm_st, f_st),
        ]
    };
    Ok(vec![
        // 1. 90-degree square-shoulder (APMT 1135)
        make_insert(
            IndexableFamily::SquareShoulder90,
            "builtin:insert:APMT113504",
            "APMT 113504 (R0.4, P25 TiAlN)",
            "APMT113504",
            "P25 TiAlN carbide",
            al_steel(5000.0, 1500.0, 2200.0, 660.0),
        )?,
        make_insert(
            IndexableFamily::SquareShoulder90,
            "builtin:insert:APMT113508",
            "APMT 113508 (R0.8, P25 TiAlN)",
            "APMT113508",
            "P25 TiAlN carbide",
            al_steel(4800.0, 1600.0, 2100.0, 720.0),
        )?,
        make_insert(
            IndexableFamily::SquareShoulder90,
            "builtin:insert:APMT113512",
            "APMT 113512 (R1.2, M25 PVD)",
            "APMT113512",
            "M25 PVD carbide",
            al_steel(4500.0, 1500.0, 1900.0, 650.0),
        )?,
        // 2. 45-degree face mill (SEKT / SEHT 1204)
        make_insert(
            IndexableFamily::FaceMill45,
            "builtin:insert:SEKT1204AF",
            "SEKT 1204AF (wiper facet, P25 CVD)",
            "SEKT1204AF",
            "P25 CVD carbide",
            al_steel(2600.0, 2000.0, 1200.0, 900.0),
        )?,
        make_insert(
            IndexableFamily::FaceMill45,
            "builtin:insert:SEHT120408",
            "SEHT 120408 (R0.8, P30 TiAlN)",
            "SEHT120408",
            "P30 TiAlN carbide",
            al_steel(2500.0, 1900.0, 1150.0, 860.0),
        )?,
        make_insert(
            IndexableFamily::FaceMill45,
            "builtin:insert:SEHT120412",
            "SEHT 120412 (R1.2, K20 CVD)",
            "SEHT120412",
            "K20 CVD carbide",
            al_steel(2400.0, 1800.0, 1100.0, 820.0),
        )?,
        // 3. High-feed mill (WNMU 0604, 15-degree lead angle)
        make_insert(
            IndexableFamily::HighFeed,
            "builtin:insert:WNMU060404",
            "WNMU 060404 (R0.4, P20 TiAlN)",
            "WNMU060404",
            "P20 TiAlN carbide",
            al_steel(3800.0, 3800.0, 1800.0, 2200.0),
        )?,
        make_insert(
            IndexableFamily::HighFeed,
            "builtin:insert:WNMU060408",
            "WNMU 060408 (R0.8, P30 TiAlN)",
            "WNMU060408",
            "P30 TiAlN carbide",
            al_steel(3600.0, 4200.0, 1700.0, 2400.0),
        )?,
        make_insert(
            IndexableFamily::HighFeed,
            "builtin:insert:WNMU060412",
            "WNMU 060412 (R1.2, M30 PVD)",
            "WNMU060412",
            "M30 PVD carbide",
            al_steel(3400.0, 3800.0, 1600.0, 2100.0),
        )?,
        // 4. Round-insert / toroidal mill (RPMT 1204)
        make_insert(
            IndexableFamily::RoundInsert,
            "builtin:insert:RPMT1204M0-AL",
            "RPMT 1204M0-AL (Ø12 round, N10 uncoated)",
            "RPMT1204M0-AL",
            "N10 uncoated carbide",
            vec![CuttingRow::plain(Some(WorkMaterial::Aluminium6061), 4200.0, 2200.0)],
        )?,
        make_insert(
            IndexableFamily::RoundInsert,
            "builtin:insert:RPMT1204M0-PM",
            "RPMT 1204M0-PM (Ø12 round, P25 TiAlN)",
            "RPMT1204M0-PM",
            "P25 TiAlN carbide",
            al_steel(3600.0, 1800.0, 1600.0, 960.0),
        )?,
        make_insert(
            IndexableFamily::RoundInsert,
            "builtin:insert:RPMT1204M0-SM",
            "RPMT 1204M0-SM (Ø12 round, M25 PVD)",
            "RPMT1204M0-SM",
            "M25 PVD carbide",
            vec![CuttingRow::plain(Some(WorkMaterial::Stainless304), 1300.0, 720.0)],
        )?,
    ])
}
