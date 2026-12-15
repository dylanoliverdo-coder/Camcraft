//! The Multi-Axis Deburr operation's seed, tool doors and kernel
//! numbers (#1894): the 3D Deburr's fields read onto
//! [`crate::multiaxis::AxisDeburrParams`]. Written from our own design
//! notes and machine-tool handbook chamfer geometry.

use camcraft_tools::holder_profile::HolderStack;

use crate::cl::{TiltedFrame, Toolpath};
use crate::finishing3d::{DeburrEdges, DeburrParams};
use crate::fixture::{FixtureBox, MeshedFixture};
use crate::geometry::{Point3, Triangle};
use crate::machine::AxisLimits;
use crate::machining2d::GenError;
use crate::multiaxis::{AxisDeburrParams, DeburrAxisMode, DeburrBand, DeburrObstacle, Shank, SteelBands};
use crate::tools::ToolGeom;

use super::kinds::Carried;
use super::types::OpParams;
use super::wcs_yaw::WcsYaw;

/// A fresh Multi-Axis Deburr: the Deburr seed's numbers, `Axis5`, no
/// lean, a 30-degree tilt cap and the holder kept off the part.
pub fn seed_multiaxis_deburr(c: &Carried) -> OpParams {
    OpParams::MultiAxisDeburr {
        width: 0.5,
        clearance_z: c.clearance,
        top_z: c.top,
        bottom_z: c.bottom,
        feed: c.feed,
        plunge_feed: c.plunge,
        exclude_edges: Vec::new(),
        min_edge_angle_deg: 40.0,
        exclude_holes: false,
        hole_min_diameter: 0.0,
        hole_max_diameter: 10.0,
        unreachable: crate::finishing3d::UnreachableEdges::SkipWithNote,
        sizing: crate::finishing3d::DeburrBreak::default(),
        axis_mode: DeburrAxisMode::Axis5,
        lead_deg: 0.0,
        lag_deg: 0.0,
        max_tilt_deg: 30.0,
        shank_avoid: true,
        picks: crate::path_picks::PathPicks::default(),
    }
}

/// #5639: the lean and the tilt cap, refused by field name, range and
/// value, in the order a caller reads them: each angle inside
/// `0..=MAX_TILT_CAP_DEG`, then the lean `|lead_deg - lag_deg|` inside
/// `max_tilt_deg`. `None` when all three are usable (`is_sane` keeps
/// the same rule as a backstop).
#[must_use]
pub fn lean_refusal(lead_deg: f64, lag_deg: f64, max_tilt_deg: f64) -> Option<String> {
    let cap = crate::multiaxis::MAX_TILT_CAP_DEG;
    let out_of_range = [("max_tilt_deg", max_tilt_deg), ("lead_deg", lead_deg), ("lag_deg", lag_deg)]
        .into_iter()
        .find(|(_, v)| !(v.is_finite() && (0.0..=cap).contains(v)));
    if let Some((key, v)) = out_of_range {
        return Some(format!("{key} must be from 0 to {cap} degrees (got {v})"));
    }
    let lean = (lead_deg - lag_deg).abs();
    (lean > max_tilt_deg).then(|| {
        format!(
            "the lean |lead_deg - lag_deg| must be at most max_tilt_deg (got lead_deg {lead_deg}, lag_deg {lag_deg}, max_tilt_deg {max_tilt_deg})"
        )
    })
}

/// The chamfer mill a tilted ride needs, refused by name otherwise.
/// Returns the cone's usable diameter: the cone's top, or where the
/// flute ends on the cone when the flute is shorter than the cone.
pub fn cone_diameter(tool: &crate::tools::Tool, tool_name: &str) -> Result<f64, GenError> {
    if tool.kind != crate::tools::ToolKind::Taper {
        return Err(GenError::Invalid(format!(
            "Multi-Axis Deburr lays a cone flank on the break - it needs a chamfer mill, '{}' is a {}",
            tool_name, tool.kind
        )));
    }
    if !(tool.tip_angle.is_finite() && tool.tip_angle > 0.0 && tool.tip_angle < 180.0) {
        return Err(GenError::Invalid(format!(
            "Multi-Axis Deburr needs a cone tool: '{}' has an included angle of {}, which rules no chamfer",
            tool_name, tool.tip_angle
        )));
    }
    let half = 0.5 * tool.tip_angle.to_radians();
    let d = tool.diameter.min(2.0 * tool.flute_len * half.tan());
    if !(d.is_finite() && d > 0.0) {
        return Err(GenError::Invalid(format!(
            "Multi-Axis Deburr: '{}' has no cone flank (diameter {} mm, flute {} mm)",
            tool_name, tool.diameter, tool.flute_len
        )));
    }
    Ok(d)
}

/// The kernel's numbers from the operation's fields, the resolved
/// window and the tool. `None` when `params` is another kind.
pub fn kernel_params(
    params: &OpParams,
    window: (f64, f64, f64),
    tip_angle_deg: f64,
    cone_d: f64,
    shank: Shank,
    rotary: Point3,
) -> Option<AxisDeburrParams> {
    let OpParams::MultiAxisDeburr {
        width,
        feed,
        plunge_feed,
        min_edge_angle_deg,
        exclude_holes,
        hole_min_diameter,
        hole_max_diameter,
        unreachable,
        sizing,
        axis_mode,
        lead_deg,
        lag_deg,
        max_tilt_deg,
        ..
    } = params
    else {
        return None;
    };
    let (clearance_z, top_z, bottom_z) = window;
    Some(AxisDeburrParams {
        base: DeburrParams {
            width: *width,
            tip_angle_deg,
            clearance_z,
            top_z,
            bottom_z,
            feed: *feed,
            plunge_feed: *plunge_feed,
            min_edge_angle_deg: *min_edge_angle_deg,
            exclude_holes: *exclude_holes,
            hole_min_diameter: *hole_min_diameter,
            hole_max_diameter: *hole_max_diameter,
            unreachable: *unreachable,
            sizing: *sizing,
        },
        mode: *axis_mode,
        lead_deg: *lead_deg,
        lag_deg: *lag_deg,
        max_tilt_deg: *max_tilt_deg,
        tool_diameter: cone_d,
        shank: Some(shank),
        bands: None,
        rotary,
    })
}

/// #5637: the shank and holder of `cutter` as the kernel's bands - the
/// very bands the verify laws sweep (`Cutter::shank_bands`,
/// `Cutter::holder_bands`): the stated shank or its drawn neck, stepped
/// where a holder foot stands beside it, then the holder outline's own
/// bands. A tool with no body gives its two cylinders. `None` - more
/// bands than the kernel holds - leaves the two enclosing cylinders of
/// the kernel's `shank`, which can only over-report.
#[must_use]
pub fn steel_bands(cutter: &crate::verify::Cutter) -> Option<SteelBands> {
    let mut bands = cutter.shank_bands();
    bands.extend(cutter.holder_bands());
    SteelBands::new(&bands)
}

/// The line `Axis4` turns about (#3568), read from the mounted
/// machine's rotaries that state an axis vector. A rotary on the X
/// line (A) is taken first: it is the line the mode has always used.
/// Else the one rotary square to Z (a B about Y, or a skewed table)
/// is taken. No machine, or no stated vector, keeps X (the unstated-
/// limit law of `rotary_gate`). Every other inventory is refused by
/// name: no tilting rotary (a C alone) or two tilting rotaries off X.
/// `Axis5` reads no rotary and is never refused here.
pub fn axis4_rotary(params: &OpParams, machine: Option<&(String, Vec<AxisLimits>)>) -> Result<Point3, GenError> {
    let x = Point3::new(1.0, 0.0, 0.0);
    let OpParams::MultiAxisDeburr { axis_mode: DeburrAxisMode::Axis4, .. } = params else {
        return Ok(x);
    };
    let Some((model, rotaries)) = machine else {
        return Ok(x);
    };
    let stated: Vec<(&str, Point3)> = rotaries
        .iter()
        .filter_map(|a| {
            let v = a.axis?;
            let len = v[0].hypot(v[1]).hypot(v[2]);
            (len.is_finite() && len > 1e-12).then(|| (a.name.as_str(), Point3::new(v[0] / len, v[1] / len, v[2] / len)))
        })
        .collect();
    if stated.is_empty() {
        return Ok(x);
    }
    if stated.iter().any(|(_, v)| v.x.abs() >= SAME_LINE) {
        return Ok(x);
    }
    let tilting: Vec<&(&str, Point3)> = stated.iter().filter(|(_, v)| v.z.abs() <= SQUARE).collect();
    match tilting.as_slice() {
        [(_, v)] => Ok(*v),
        _ => {
            let names: Vec<String> = stated.iter().map(|(n, v)| format!("{n} ({:.3}, {:.3}, {:.3})", v.x, v.y, v.z)).collect();
            let what = if tilting.is_empty() { "no rotary that tilts the tool axis" } else { "more than one tilting rotary off the X line" };
            Err(GenError::Invalid(format!(
                "Multi-Axis Deburr Axis4 keeps the tool axis square to one tilting rotary; {model} states {what} (its rotaries: {}) - use Axis5 or mount a machine with one A or B rotary",
                names.join(", ")
            )))
        }
    }
}

/// A cosine this close to one reads two unit lines as the same line.
const SAME_LINE: f64 = 0.999;
/// A rotary whose line has a Z part this small tilts the tool axis:
/// the sine of the `SAME_LINE` angle.
const SQUARE: f64 = 0.0447;

/// The source guards judge the complete posed tool against the source
/// facets. They also judge stock only when its complete boundary is the
/// same mesh. Bounds alone cannot prove this for a pocket or a skin.
/// Refuse every other stock, including missing or unreadable stock: the
/// column simulator cannot supply a second verdict for posed moves.
pub(super) fn audit_stock(
    stock: Option<&[crate::geometry::Triangle]>,
    material: &super::Material,
    frame: Option<&crate::cl::TiltedFrame>,
) -> Result<(), GenError> {
    fn boundary(facets: &[crate::geometry::Triangle]) -> Option<Vec<[[u64; 3]; 3]>> {
        if facets.is_empty() {
            return None;
        }
        let mut keys = Vec::with_capacity(facets.len());
        for t in facets {
            let mut vertices = [[0; 3]; 3];
            for (vertex, p) in vertices.iter_mut().zip([t.a, t.b, t.c]) {
                for (key, value) in vertex.iter_mut().zip([p.x, p.y, p.z]) {
                    if !value.is_finite() {
                        return None;
                    }
                    // Signed zero is the same geometric coordinate.
                    *key = if value == 0.0 { 0 } else { value.to_bits() };
                }
            }
            vertices.sort_unstable();
            keys.push(vertices);
        }
        keys.sort_unstable();
        Some(keys)
    }
    let local = stock.map(|facets| frame.map_or_else(|| facets.to_vec(), |f| f.local_facets(facets)));
    let same = local.as_deref().and_then(boundary)
        .zip(boundary(&material.facets))
        .is_some_and(|(stock, part)| stock == part);
    if !same {
        return Err(GenError::Invalid(
            "Multi-Axis Deburr cannot judge the posed tool against stock outside the source part; use stock from the source model without extra material".into(),
        ));
    }
    Ok(())
}

/// Refuse to generate while a fixture's geometry cannot be read: the
/// ride could not keep the posed tool off that workholding.
pub(super) fn refuse_unread_fixtures(unread: &[String]) -> Result<(), GenError> {
    if unread.is_empty() {
        return Ok(());
    }
    Err(GenError::Invalid(format!(
        "Multi-Axis Deburr cannot verify workholding with unreadable fixture geometry ({}); fix or replace those fixtures before generating",
        unread.join(", ")
    )))
}

/// Ride the edges with the posed tool kept off the part by the holder's
/// own outline (#5637: [`steel_bands`] of `cutter`) and off `obstacles`
/// (from [`obstacle_facets`]) by the body `bands` (from [`tool_bands`]).
pub(super) fn ride(
    facets: &[Triangle],
    kp: &AxisDeburrParams,
    cutter: &crate::verify::Cutter,
    edges: &DeburrEdges<'_>,
    obstacles: &[(String, Vec<Triangle>)],
    bands: &[DeburrBand],
) -> Result<Toolpath, GenError> {
    let kp = AxisDeburrParams { bands: steel_bands(cutter), ..*kp };
    let refs: Vec<_> = obstacles.iter().map(|(name, facets)| DeburrObstacle { name, facets }).collect();
    crate::multiaxis::multiaxis_deburr_with_obstacles(facets, &kp, edges, &refs, bands)
}

/// Collect physical obstacles (`fixture` boxes/meshes and `Machine/Table`)
/// in `m_gen`'s frame using the same mesh-vs-box rules as verification.
pub(super) fn obstacle_facets(
    names: &[String],
    boxes: &[FixtureBox],
    meshes: &[MeshedFixture],
    yaw: Option<&WcsYaw>,
    frame: Option<&TiltedFrame>,
) -> Vec<(String, Vec<Triangle>)> {
    let mut out = Vec::with_capacity(names.len().min(boxes.len()));
    for (name, &bx) in names.iter().zip(boxes.iter()) {
        let twins = boxes.iter().filter(|&&o| o == bx).count();
        let mut owners = meshes.iter().filter(|f| f.aabb == bx);
        let mut tris = match (twins, owners.next(), owners.next()) {
            (1, Some(mesh), None) if mesh.mesh().is_ok() => mesh.triangles().to_vec(),
            _ => box_triangles(bx),
        };
        if let Some(yw) = yaw {
            tris = yw.enter_facets(&tris);
        }
        if let Some(f) = frame {
            tris = f.local_facets(&tris);
        }
        out.push((name.clone(), tris));
    }
    out
}

/// Build shank, holder, and spindle housing bands matching `verify` for
/// obstacle checks.
pub(super) fn tool_bands(
    geom: &ToolGeom,
    holder: &HolderStack,
    spindle: Option<(f64, f64)>,
) -> Vec<DeburrBand> {
    let mut bands: Vec<DeburrBand> = holder
        .shank_bands(geom)
        .iter()
        .chain(holder.bands.iter())
        .map(|b| DeburrBand { z: b.above, radius: b.r, length: b.len })
        .collect();
    if let Some((radius, length)) = spindle {
        bands.push(DeburrBand { z: holder.top, radius, length });
    }
    bands
}

fn box_triangles(b: FixtureBox) -> Vec<Triangle> {
    let (x0, x1) = (b.min.x.min(b.max.x), b.max.x.max(b.min.x));
    let (y0, y1) = (b.min.y.min(b.max.y), b.max.y.max(b.min.y));
    let (z0, z1) = (b.min.z.min(b.max.z), b.max.z.max(b.min.z));
    let p = [
        Point3::new(x0, y0, z0),
        Point3::new(x1, y0, z0),
        Point3::new(x1, y1, z0),
        Point3::new(x0, y1, z0),
        Point3::new(x0, y0, z1),
        Point3::new(x1, y0, z1),
        Point3::new(x1, y1, z1),
        Point3::new(x0, y1, z1),
    ];
    let quad = |a: usize, b: usize, c: usize, d: usize| [Triangle { a: p[a], b: p[b], c: p[c] }, Triangle { a: p[a], b: p[c], c: p[d] }];
    [
        quad(0, 3, 2, 1),
        quad(4, 5, 6, 7),
        quad(0, 1, 5, 4),
        quad(2, 3, 7, 6),
        quad(0, 4, 7, 3),
        quad(1, 2, 6, 5),
    ]
    .into_iter()
    .flatten()
    .collect()
}
