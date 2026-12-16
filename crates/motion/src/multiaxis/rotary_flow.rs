//! Rotary Flow (issue #2824, the first slice of #2804): the
//! 4-axis cylindrical flow-line finishing kind. The caller PICKS
//! the guide chains - the edges of a helical band on a rotor - and
//! states the rotation axis (the #2772 seam: the axis is a
//! PARAMETER here, never fitted from the mesh, so a helical model
//! no fit could answer still machines). The kernel unwraps each
//! chain to a continuous cylindrical track about the axis
//! (`rotary_flow_unwrap`), aligns each adjacent pair by the nearest
//! whole turn, develops the band `(s = R_ref * theta, v)`, chooses
//! the pass count from the stepover or the scallop law, blends
//! iso-parametric flow curves between the pair, pushes every
//! station's ball center out along its radial until the
//! closest-point oracle clears the whole mesh (`rotary_flow_pass`),
//! and poses and links the passes radially on the retract cylinders
//! (`rotary_flow_emit`) - ball-center ladders, tool tips out. The
//! push-out seeds from the radial drop's own touch
//! (`RadialDrop::centre_radius`, #2772) wherever the chains' carried
//! radius floats above the true surface - a lobe valley the blend
//! bridges over - and keeps the carried seed everywhere else, so a
//! revolution's band keeps its program bit for bit. On a
//! FULL band the #5584 continuous spiral replaces the pass family
//! with one curve: one stepover of the band's division per
//! revolution, one circulation direction, entry on the first edge and
//! exit on the second (`rotary_flow_spiral`), the revolution parts'
//! helix rides fitted into G2/G3 arcs where the stations allow
//! (`rotary_flow_helix`).
//!
//! This first slice needed a ball-nose tool and clean picks: empty,
//! off-model, on-axis and degenerate picks are refused by name,
//! never guessed past, and a chain wound against its pair is walked
//! backwards (the feature layer reads a chain's direction from the
//! mesh, never from the pick). The #2829 slice reads the chains as
//! ONE ordered set: the complete set is wound one way before any
//! band is cut, and the same normalized guide bounds both adjacent
//! bands (`rotary_flow_set::normalize_set`); three or more machine
//! one band per adjacent pair with the SHARED boundary chain cut
//! once; a single chain machines the full revolution as its own
//! next lap, unless it turns at one station and one radius - a ring
//! whose lap sweeps no band area, refused by name; and a set that
//! cannot tile - any two chains that meet or cross (#4032), bands
//! that double back - is refused by name (`rotary_flow_set`,
//! `rotary_flow_cross`).
//!
//! Provenance: cylindrical unwrapping and iso-parametric flow-line
//! CAM on developed rotary surfaces from published 4-axis machining
//! literature; the scallop, lean and pivot laws are this codebase's
//! own. No vendor material consulted.

use crate::cl::Toolpath;
use crate::finishing3d::scallop_stepover;
use crate::geometry::{Point3, Triangle};
use crate::machining2d::{ARC_FIT_TOL, GenError};
use crate::tools::Tool;

use super::axis::Axis;
use super::radial_drop::RadialDrop;
use super::retip::radial_at;
use super::rotary_flow_checks::{validate_axis, validate_facets, shift_note, validate_numbers, validate_reach};
use super::rotary_flow_cross::refuse_crossed_set;
use super::rotary_flow_emit::Emitter;
use super::rotary_flow_guard::prove_path;
use super::rotary_flow_pass::{boxes_of, flow_pass};
use super::rotary_flow_ramp::{SeamLink, seam_link};
use super::rotary_flow_sense::{SenseCtx, orient_band, orient_spiral};
use super::rotary_flow_set::{
    band_shape, lap_of, meet_or_cross, normalize_set, refuse_backtrack, refuse_ring_lap,
};
use super::rotary_flow_spiral::{band_is_full, spiral_band, spiral_range};
use super::rotary_flow_unwrap::{self, Basis, TAU, Unwrapped};
use super::rotary_lead::RotaryLead;
pub use super::rotary_flow_style::RotaryLinkStyle;
use super::rotary_lead_drive::Leads;
use super::tilt::AxisControl;

#[cfg(test)]
mod rotary_flow_tests;

/// The corner-lattice step for chain points (the drive-curve walk's
/// own DUST law, curve.rs): two reads of one CAD vertex differ by
/// float dust, never by a facet's breadth.
const DUST: f64 = 1e-6;
/// Matched-place samples that read a band's width and alignment.
const BAND_SAMPLES: usize = 33;

/// The pass's numbers. Heights read as BALL-CENTER radii about the
/// stated axis - the retract cylinders the links ride - never as
/// world Z: a rotor may stand or lie, and only a radius about the
/// axis names a safe place the same way for both.
pub struct RotaryFlowParams<'a> {
    /// The cutting tool. Rotary Flow is a ball law: the pass spacing,
    /// the push-out and the tip all ride a ball of `tool.diameter`;
    /// a tool of any other kind is refused by name.
    pub tool: &'a Tool,
    /// Developed stepover between flow passes, mm, read at the
    /// band's outermost radius (ground inside it gets finer, never
    /// coarser). `None` uses the scallop law
    /// [`scallop_stepover`]`(ball_r, tolerance)`.
    pub stepover: Option<f64>,
    /// Scallop height and chord budget, mm.
    pub tolerance: f64,
    /// Ball-center radius of the clearance cylinder: the program
    /// opens, hops bands and exits there.
    pub clearance: f64,
    /// Ball-center radius of the pass-link cylinder; `None` links at
    /// clearance.
    pub retract: Option<f64>,
    pub feed: f64,
    pub plunge_feed: f64,
    /// `true` cuts every pass climb, `false` conventional (#6288): the
    /// sense is read from the pass's own geometry - spindle M3, the
    /// part's motion under the tool, the uncut side - never from the
    /// pick order (`rotary_flow_sense`). A pass with no sense is
    /// refused by name.
    pub climb: bool,
    /// The intra-band link (#5084): how pass k reaches pass k + 1.
    /// [`RotaryLinkStyle::Lift`] retracts onto the hop cylinder and
    /// plunges back in, as always. [`RotaryLinkStyle::Spiral`] keeps
    /// the tool in the cut: on a FULL band (both guides closed loops
    /// within the stepover, the same winding - #5584) it machines the
    /// band as ONE continuous curve, one stepover per revolution,
    /// entering on the first edge and leaving on the second; on an
    /// open pair it rides the band surface, advancing the cross
    /// fraction one stepover per lap with no retract (the lap+link
    /// ramp). [`RotaryLinkStyle::SpiralLap`] forces that lap+link ramp
    /// even on a full band. The default is [`RotaryLinkStyle::Lift`],
    /// today's program.
    pub link_style: RotaryLinkStyle,
    /// The lateral tool shift (#6037), mm: the ball centre stands this
    /// far along `axis x radial` beside the part axis, the tool axis
    /// parallel to the radial (`rotary_flow_frame`). 0 is today's
    /// program, bit for bit.
    pub lateral_shift: f64,
    /// The tangential lead-in and lead-out where a Lift hop joins a
    /// pass (#6762, `rotary_lead`). [`RotaryLead::None`] is today's
    /// plunge and lift, bit for bit.
    pub pass_lead: RotaryLead,
}

/// The Rotary Flow program: the picked guide chains of the work's
/// helical ground, machined by flow lines.
///
/// The chains are 3D polylines ON the model - the picked edge
/// chains of the selection, each running ALONG the band (a helix of
/// the rotor), picked in band order. One chain machines the full
/// revolution between it and its own next lap (#2829, a single-start
/// screw or an auger). Two chains span one band. Three or more
/// machine one band per adjacent pair, and the shared boundary chain
/// is cut once - the band above already walked it.
///
/// No stock is stated here, so the exit feeds all the way out to the
/// clearance cylinder (#6323); [`rotary_flow_over`] names the stock.
pub fn rotary_flow(
    chains: &[Vec<Point3>],
    facets: &[Triangle],
    ax: &Axis,
    p: &RotaryFlowParams<'_>,
    c: &AxisControl,
) -> Result<Toolpath, GenError> {
    rotary_flow_over(chains, facets, None, ax, p, c)
}

/// [`rotary_flow`] over the setup's raw `stock` (#6323): the exit
/// feeds out past the stock's largest radius about `ax` (never less
/// than the part's own) plus a tool diameter, then rapids to the
/// clearance cylinder. `None`, or an empty stock, feeds the exit all
/// the way to clearance.
pub fn rotary_flow_over(
    chains: &[Vec<Point3>],
    facets: &[Triangle],
    stock: Option<&[Triangle]>,
    ax: &Axis,
    p: &RotaryFlowParams<'_>,
    c: &AxisControl,
) -> Result<Toolpath, GenError> {
    let r = validate_numbers(p)?;
    validate_axis(ax)?;
    if facets.is_empty() {
        return Err(GenError::Empty(
            "Rotary Flow found no model to read the band from".into(),
        ));
    }
    validate_facets(facets)?;
    if chains.is_empty() {
        return Err(GenError::Invalid(
            "Rotary Flow needs at least one picked guide chain; got 0 - pick one helical edge \
             for a full revolution, or the two edges that bound the band"
                .into(),
        ));
    }
    let mut basis: Basis = rotary_flow_unwrap::basis(ax)?;
    basis.shift = p.lateral_shift;
    let boxes = boxes_of(facets);
    let rho_mesh = rotary_flow_unwrap::mesh_radius(ax, facets);
    let hop = p.retract.unwrap_or(p.clearance);
    validate_reach(p, rho_mesh, r)?;
    let diag = rotary_flow_unwrap::extent(facets);
    let cell = (diag * DUST).max(1e-9);
    let eps2 = (4.0 * cell) * (4.0 * cell);
    // The radial drop over the same mesh, axis and ball (#2772): the
    // exact ball-centre touch at any (station, azimuth), for any shape
    // - a revolution or not. Each pass's push-out seeds from it where
    // the chains' carried radius floats above the true surface (a lobe
    // valley), so the ball reaches the valleys a non-revolution part's
    // blend bridges over; on a revolution the touch stands at or above
    // the carried radius everywhere the band machines, and the seed
    // changes nothing (the revolve goldens stay bit for bit).
    let drop = RadialDrop::new(facets, ax, r)?.with_shift(p.lateral_shift)?;
    let mut tracks: Vec<Unwrapped> = Vec::with_capacity(chains.len() + 1);
    let mut clean: Vec<Vec<Point3>> = Vec::with_capacity(chains.len());
    for (ci, ch) in chains.iter().enumerate() {
        let pts = rotary_flow_unwrap::clean_chain(ch, ci, eps2)?;
        for (j, q) in pts.iter().enumerate() {
            if !rotary_flow_unwrap::on_model(*q, facets, &boxes, eps2) {
                return Err(GenError::invalid_at(
                    format!(
                        "Rotary Flow: guide chain {} point {} stands off the model surface - \
                         re-pick it, or project it onto the part",
                        ci + 1,
                        j + 1
                    ),
                    *q,
                ));
            }
            if radial_at(ax, *q).is_none() {
                return Err(GenError::invalid_at(
                    format!(
                        "Rotary Flow: guide chain {} point {} stands on the rotation axis line \
                         - it has no azimuth to unwrap",
                        ci + 1,
                        j + 1
                    ),
                    *q,
                ));
            }
        }
        tracks.push(rotary_flow_unwrap::unwrap(ax, &basis, &pts));
        clean.push(pts);
    }
    // The #2829 set normalization, ONE pass over the complete
    // ordered set: each guide's winding is resolved against its
    // pair-neighbour before the first band is cut, and the SAME
    // normalized guide bounds both adjacent bands. Never per band:
    // a band-by-band copy leaves the next band's lower boundary at
    // the original winding, and the cutting direction flips between
    // bands without a change to climb (PR #4018).
    let mut notes: Vec<String> = Vec::new();
    notes.extend(shift_note(p.lateral_shift));
    for k in normalize_set(&mut tracks) {
        notes.push(format!(
            "Rotary Flow: guide chain {} winds against guide chain {} - walked backwards",
            k + 1,
            k
        ));
    }
    // The #2829 single-chain case: the chain's own next lap is the
    // second boundary, exact by construction - no arbitrary branch
    // to align away. The lap's two edges are the SAME world curve,
    // so the band closes on itself: the picked chain emits once, at
    // the band's opening edge, and the closing pass is dropped. A
    // chain that turns at one axial station and one radius - a
    // ring, closed or open - sweeps no band when turned a lap:
    // refused by name before a pass is generated (PR #4018).
    // The #4032 complete-set law: two guides that are NOT neighbours
    // in the pick never meet or cross - the band loop below reads
    // only the adjacent pairs. Refused by name before a band is cut.
    refuse_crossed_set(&clean, eps2)?;
    let lap = clean.len() == 1;
    if lap {
        refuse_ring_lap(&tracks[0], cell)?;
        tracks.push(lap_of(&tracks[0]));
    }
    // The passes: one band per adjacent chain pair, the shared
    // boundary of consecutive bands cut once, hop-linked inside a
    // band, clearance-linked between bands.
    let step = match p.stepover {
        Some(s) => s,
        None => scallop_stepover(r, p.tolerance),
    };
    let tol_chord = ARC_FIT_TOL.min(p.tolerance);
    let stock_rho = stock
        .filter(|s| !s.is_empty())
        .map(|s| rotary_flow_unwrap::mesh_radius(ax, s).max(rho_mesh));
    let mut emit = Emitter::new(ax, &basis, c, r, p.clearance, p.feed, p.plunge_feed).with_stock(stock_rho);
    let mut ld = Leads::new(p.pass_lead, (facets, &boxes), hop, tol_chord, "Rotary Flow");
    let mut opened = false;
    let mut prev_last: Option<Point3> = None;
    let mut prev_dir: Option<(f64, f64)> = None;
    for k in 0..tracks.len() - 1 {
        ld.band(k + 1);
        let a = &tracks[k];
        let mut b = super::rotary_flow_pair::second_boundary(lap, k, &tracks, &clean, ax, &basis, eps2, &mut notes);
        let shift = if lap && k == 0 {
            0.0
        } else {
            rotary_flow_unwrap::align_pair(a, &mut b, BAND_SAMPLES)
        };
        let r_ref = a
            .rho
            .iter()
            .chain(b.rho.iter())
            .fold(0.0f64, |m, &x| m.max(x));
        let width = rotary_flow_unwrap::cross_width(a, &b, r_ref, BAND_SAMPLES);
        if !(width.is_finite() && width > 0.0) {
            return Err(GenError::Invalid(format!(
                "Rotary Flow: guide chains {} and {} lie on top of each other - the band has no \
                 width to machine",
                k + 1,
                k + 2
            )));
        }
        if !lap {
            meet_or_cross(&clean[k], &clean[k + 1], k, eps2)?;
        }
        let (dir, count) = band_shape(a, &b, r_ref, width, step, BAND_SAMPLES)?;
        if let Some(prev) = prev_dir {
            refuse_backtrack(prev, dir, k)?;
        }
        prev_dir = Some(dir);
        let sense = SenseCtx::new(ax, &basis, facets, &boxes, r, dir, width);
        // The shared boundary chain of band k > 0 is band k - 1's own
        // last pass: cut once, this band starts at its first
        // interior pass. A lap band's own two edges are one world
        // curve: it closes on itself, and the closing pass is
        // dropped - the picked chain emits once.
        let start = if k == 0 { 0 } else { 1 };
        let end = count - usize::from(lap);
        // The #5584 continuous spiral: on a FULL band - both guides
        // wound the same whole number of turns, the seam ends within
        // one stepover - the Spiral style machines the band as ONE
        // curve: one stepover of the band's own division per
        // revolution, one circulation direction, entry on the first
        // edge's guide point, exit on the second edge. No lap seam, no
        // link move, no wrap the long way round; the swept-ball guard
        // proves every emitted move. An open pair, a degenerate
        // revolution range, and the SpiralLap style keep the pass
        // family below.
        let mut continuous = false;
        let mut capped = false;
        if p.link_style == RotaryLinkStyle::Spiral
            && let Some((m0, m1)) = spiral_range(lap, count - 1)
            && band_is_full(ax, &basis, a, &b, step)
        {
            let wind = |mirror| {
                spiral_band(
                    ax, &basis, facets, &boxes, a, &b, &drop, m0, m1, count - 1, cell, r,
                    tol_chord, mirror,
                )
            };
            let out = orient_spiral(&sense, p.climb, k + 1, |o| &o.centers, wind)?;
            capped |= out.depth_capped;
            let centers = out.centers;
            if centers.is_empty() {
                return Err(GenError::Invalid(
                    "Rotary Flow: the spiral band held no station".into(),
                ));
            }
            if !opened {
                ld.open(&mut emit, &centers)?;
                opened = true;
            } else {
                let last = prev_last.ok_or_else(|| {
                    GenError::Invalid("Rotary Flow lost the last pass's end".into())
                })?;
                // Between bands the hop is the clearance cylinder.
                ld.exit(&mut emit, last)?;
                ld.link(&mut emit, last, &centers, p.clearance)?;
            }
            ld.helix(&mut emit, &centers, tol_chord)?;
            prev_last = centers.last().copied();
            let span = if shift.abs() > 1e-9 {
                format!("{shift:.2} rad of whole-turn alignment")
            } else {
                "no whole-turn alignment".into()
            };
            let tail = if lap {
                format!(
                    "; one guide chain, morphed a full revolution ({:.3} rad) in theta",
                    TAU
                )
            } else if k > 0 {
                format!(
                    "; the first revolution re-enters on the boundary chain shared with band {k}"
                )
            } else {
                String::new()
            };
            notes.push(format!(
                "Rotary Flow: band {} spans {width:.3} mm developed at R {r_ref:.3} mm; one \
                 continuous spiral of {} revolutions at a {step:.3} mm stepover, {span}{tail}",
                k + 1,
                m1 - m0,
            ));
            continuous = true;
        }
        let mut band: Vec<Vec<Point3>> = Vec::with_capacity(end - start);
        if !continuous {
            for i in start..end {
                let t = i as f64 / (count - 1) as f64;
                let out = flow_pass(ax, &basis, facets, &boxes, a, &b, t, r, tol_chord, &drop)?;
                capped |= out.depth_capped;
                band.push(out.centers);
            }
            let forward = orient_band(&sense, &mut band, p.climb, k + 1)?;
            // The #5084 spiral link: the seam ramp rides the band surface
            // (rotary_flow_ramp). A closed pair holds the lap-seam place;
            // an open one walks the straight diagonal. Where the ramp
            // cannot certify the way across, the Lift hop stands and the
            // notes say so (the GapLink ladder). The #5584 SpiralLap style
            // forces this ramp on a full band too.
            let spiral = matches!(
                p.link_style,
                RotaryLinkStyle::Spiral | RotaryLinkStyle::SpiralLap
            );
            for (e, centers) in band.iter().enumerate() {
                if centers.is_empty() {
                    continue;
                }
                if !opened {
                    ld.open(&mut emit, centers)?;
                    opened = true;
                } else if e == 0 {
                    // Between bands the hop is the clearance cylinder.
                    let last = prev_last.ok_or_else(|| {
                        GenError::Invalid("Rotary Flow lost the last pass's end".into())
                    })?;
                    ld.exit(&mut emit, last)?;
                    ld.link(&mut emit, last, centers, p.clearance)?;
                } else if spiral {
                    let last = prev_last.ok_or_else(|| {
                        GenError::Invalid("Rotary Flow lost the last pass's end".into())
                    })?;
                    let i_prev = start + e - 1;
                    match seam_link(
                        ax, &basis, facets, &boxes, a, &b, i_prev, count,
                        (forward[e - 1], forward[e]), cell, r, tol_chord, &drop,
                    ) {
                        SeamLink::Ramp {
                            centers: ramp,
                            depth_capped,
                        } => {
                            // The ramp's end and the next pass's first
                            // station are one place (exact for the
                            // diagonal, within the closure dust for the
                            // tail ramp): the pass continues the chain.
                            if depth_capped {
                                notes.push(format!(
                                    "Rotary Flow: the spiral seam between passes {} and {} of band \
                                 {} reached the chord depth cap at tolerance {tol_chord} mm - \
                                 check the picks",
                                    e,
                                    e + 1,
                                    k + 1
                                ));
                            }
                            emit.pass(&ramp)?;
                        }
                        SeamLink::Hop { why } => {
                            notes.push(format!(
                                "Rotary Flow: the spiral seam between passes {} and {} of band {} \
                             cannot stay on the surface ({why}) - it takes the retract hop",
                                e,
                                e + 1,
                                k + 1
                            ));
                            ld.retract(&mut emit, last, hop)?;
                            ld.link(&mut emit, last, centers, hop)?;
                        }
                    }
                } else {
                    let last = prev_last.ok_or_else(|| {
                        GenError::Invalid("Rotary Flow lost the last pass's end".into())
                    })?;
                    ld.retract(&mut emit, last, hop)?;
                    ld.link(&mut emit, last, centers, hop)?;
                }
                ld.pass(&mut emit, centers)?;
                prev_last = centers.last().copied();
            }
            let span = if shift.abs() > 1e-9 {
                format!("{shift:.2} rad of whole-turn alignment")
            } else {
                "no whole-turn alignment".into()
            };
            let tail = if lap {
                format!(
                    "; one guide chain, morphed a full revolution ({:.3} rad) in theta",
                    TAU
                )
            } else if k > 0 {
                format!("; the boundary chain shared with band {k} is cut once")
            } else {
                String::new()
            };
            notes.push(format!(
                "Rotary Flow: band {} spans {width:.3} mm developed at R {r_ref:.3} mm; {} flow \
             passes at a {step:.3} mm stepover, {span}{tail}",
                k + 1,
                band.len(),
            ));
        }
        // The depth-cap diagnostic rides both families - the pass
        // family's spans and the continuous spiral's alike: a capped
        // span is said in the notes, never silently absent (the Prime
        // Directive's own log law).
        if capped {
            notes.push(format!(
                "Rotary Flow: band {} reached the chord depth cap at tolerance {tol_chord} mm - \
                 check the picks",
                k + 1
            ));
        }
    }
    if let Some(last) = prev_last {
        ld.exit(&mut emit, last)?;
    }
    notes.extend(ld.notes());
    let path = emit.finish(notes)?;
    // The proof over every emitted move - cuts, plunges, retracts,
    // links and the exit: safe stations do not prove a safe sweep. An
    // arc move is proved through its own chord flattening at a
    // quarter of the chord budget - the fit's own gate - so the proof
    // reads the sweep the controller rides, not a coarser chord.
    prove_path("Rotary Flow", &path, facets, &boxes, r, tol_chord * 0.25)?;
    Ok(path)
}
