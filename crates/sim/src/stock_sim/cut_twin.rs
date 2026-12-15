//! The f32 cell cut (#2626, GPU stock sim S1): the CPU twin of the
//! per-cell removal kernel that a compute shader runs, in single
//! precision, on tile-relative coordinates.
//!
//! Provenance: the swept-solid distance laws of `field_cut` /
//! `field_sweep` (capsule closed form, upright flat cylinder in the
//! (rho, z) half-plane, golden section on a convex 1-D minimum),
//! re-stated in IEEE-754 single precision; the order-preserving
//! float-to-unsigned key is the standard radix-sort transform (flip
//! all bits of a negative, the sign bit of a positive). Nothing from
//! vendor binaries.
//!
//! ## The laws here
//!
//! - **Tile-relative.** Every coordinate the kernel sees is a world
//!   value minus the origin of its brick (`BRICK` cells a side),
//!   formed in f64 and rounded once to f32. A cell center is
//!   `(local + 0.5) * cell` with `local` in `0..BRICK`, so the f32
//!   values stay near the tile and the rounding scales with the move's
//!   reach from it, not with the world position.
//! - **Never more removal than the f64 law.** The kernel adds a
//!   margin to every distance before it claims: `TWIN_ULPS` f32
//!   epsilons of the tile's coordinate scale, plus the f64 golden
//!   section's own bracket on the path that uses it. The f32 cut is
//!   therefore never above the f64 cut; it sits below it by at most
//!   about twice that margin (`stock_cut_twin` pins both sides).
//! - **The max law on ordered keys.** A claim is `min(-phi, cap)`,
//!   written as `ordered_bits` and folded with an unsigned max - the
//!   one atomic a GPU has for this. The key keeps the order of every
//!   non-NaN f32, so the max of keys is the key of the max, and the
//!   fold commutes: any move order answers bit for bit the same.
//! - **No NaN is claimed.** A non-finite distance claims nothing.

use super::field::BRICK;

/// Rounding slack of the f32 distance, in f32 epsilons of the tile
/// scale: the endpoints round once (half an ulp each), and the
/// longest path (the flat's hypot of positive parts after a golden
/// section) takes about a dozen roundings. 32 covers both with room.
pub const TWIN_ULPS: f32 = 32.0;

/// The f64 golden section's final bracket, as a fraction of the path
/// length (`field_sweep::GS_RESIDUAL`): the f64 distance on that path
/// may read this much above the truth, so the twin's margin holds it.
const GS_RESIDUAL: f64 = 1e-6;

/// The tool of one twin chord (#2628: the tools of `field_sweep` the
/// kernel cuts; the dovetail and the lathe still refuse by name in
/// `twin_work`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TwinTool {
    /// Ball nose of radius `r`; the chord is the ball's CENTER path.
    Ball { r: f64 },
    /// Upright flat end mill: disc of `r`, flank `flank` up +Z; the
    /// chord is the TIP path.
    Flat { r: f64, flank: f64 },
    /// Taper (V-bit, chamfer mill): cone of top radius `r` with its
    /// apex at the tip, `cot` its half angle's cotangent; TIP path.
    Taper { r: f64, cot: f64 },
    /// Twist drill: the taper's cone to `r`, then a flute of `r` up to
    /// `flank`; TIP path.
    Drill { r: f64, cot: f64, flank: f64 },
    /// Bull nose: radius `r`, corner radius `corner`, flank `flank`;
    /// TIP path.
    Bull { r: f64, corner: f64, flank: f64 },
    /// Ball nose with a shank of `shank` above its center; CENTER path.
    Shanked { r: f64, shank: f64 },
}

/// The kernel's code of each tool (`TileChord::kind`, the WGSL `kind`).
pub const KIND_FLAT: u32 = 0;
pub const KIND_BALL: u32 = 1;
pub const KIND_TAPER: u32 = 2;
pub const KIND_DRILL: u32 = 3;
pub const KIND_BULL: u32 = 4;
pub const KIND_SHANKED: u32 = 5;

/// One linear chord in world coordinates (f64), as the CPU uploads it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TwinChord {
    pub a: [f64; 3],
    pub b: [f64; 3],
    pub tool: TwinTool,
    /// Extra claim margin (#2628): `0` for a straight move; for a chord
    /// that stands for a piece of an XY arc, the bound of
    /// `field_arc::arc_twin_chords` (the sagitta and a far smaller
    /// along-chord term): every pose of the piece lies within it of a
    /// chord pose, so a claim shrunk by it keeps the twin's removal
    /// under the true arc's.
    pub extra: f64,
}

/// One chord as the kernel reads it inside one tile: f32, relative to
/// the tile origin, with its claim margin.
#[derive(Clone, Copy, Debug)]
pub struct TileChord {
    pub a: [f32; 3],
    pub b: [f32; 3],
    pub r: f32,
    /// Flank length (flat, drill, bull); `0` for the others.
    pub flank: f32,
    /// One of the `KIND_*` codes.
    pub kind: u32,
    /// Cotangent of the half angle (taper, drill); `0` otherwise.
    pub cot: f32,
    /// Corner radius (bull); `0` otherwise.
    pub corner: f32,
    /// Shank length above the center (shanked ball); `0` otherwise.
    pub shank: f32,
    pub margin: f32,
}

impl TileChord {
    /// The chord seen from the tile whose world origin is `origin`.
    #[must_use]
    pub fn of(ch: &TwinChord, origin: [f64; 3], cell: f64) -> TileChord {
        let rel = |p: [f64; 3]| [p[0] - origin[0], p[1] - origin[1], p[2] - origin[2]];
        let (ra, rb) = (rel(ch.a), rel(ch.b));
        // (kind, r, flank, cot, corner, shank, and whether a golden
        // section can answer: its bracket joins the margin)
        let (kind, r, flank, cot, corner, shank, searched) = match ch.tool {
            TwinTool::Ball { r } => (KIND_BALL, r, 0.0, 0.0, 0.0, 0.0, false),
            TwinTool::Flat { r, flank } => (KIND_FLAT, r, flank, 0.0, 0.0, 0.0, true),
            TwinTool::Taper { r, cot } => (KIND_TAPER, r, 0.0, cot, 0.0, 0.0, true),
            TwinTool::Drill { r, cot, flank } => (KIND_DRILL, r, flank, cot, 0.0, 0.0, true),
            TwinTool::Bull { r, corner, flank } => (KIND_BULL, r, flank, 0.0, corner, 0.0, true),
            TwinTool::Shanked { r, shank } => (KIND_SHANKED, r, 0.0, 0.0, 0.0, shank, false),
        };
        // the tool's own reach: the drill's cone may stand above its
        // flank, the taper's top is r * cot up
        let height = flank.max(r * cot).max(shank);
        let reach = ra.iter().chain(rb.iter()).fold(0.0f64, |m, v| m.max(v.abs()));
        let scale = reach + r + height + f64::from(BRICK) * cell;
        let mut margin = f64::from(TWIN_ULPS) * f64::from(f32::EPSILON) * scale + ch.extra.max(0.0);
        if searched {
            let d = [rb[0] - ra[0], rb[1] - ra[1], rb[2] - ra[2]];
            margin += (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() * GS_RESIDUAL;
        }
        let f = |p: [f64; 3]| [p[0] as f32, p[1] as f32, p[2] as f32];
        TileChord {
            a: f(ra),
            b: f(rb),
            r: r as f32,
            flank: flank as f32,
            kind,
            cot: cot as f32,
            corner: corner as f32,
            shank: shank as f32,
            // rounded UP so the margin never shrinks in the cast
            margin: (margin as f32) * (1.0 + f32::EPSILON),
        }
    }
}

/// The cell cut at tile-relative center `q`: `Some(min(-phi, cap))`
/// when the biased distance `phi` is under `cap`, `None` otherwise
/// (the f64 claim's two rejects) and for any non-finite value.
#[must_use]
pub fn cell_cut(tc: &TileChord, q: [f32; 3], cap: f32) -> Option<f32> {
    let d = match tc.kind {
        KIND_BALL => super::cut_twin_dist::ball_dist(tc, q),
        KIND_SHANKED => super::cut_twin_dist::shanked_dist(tc, q),
        _ => super::cut_twin_dist::swept_dist(tc, q),
    };
    let phi = d + tc.margin;
    if !phi.is_finite() || phi >= cap {
        return None;
    }
    Some((-phi).min(cap))
}

/// The order-preserving key of an f32: for any two non-NaN values,
/// `x < y` gives `ordered_bits(x) < ordered_bits(y)` (`-0.0` sorts
/// just under `+0.0`). A negative flips every bit; a positive sets
/// the sign bit.
#[must_use]
pub fn ordered_bits(v: f32) -> u32 {
    let b = v.to_bits();
    if b & 0x8000_0000 != 0 {
        !b
    } else {
        b | 0x8000_0000
    }
}

/// The inverse of [`ordered_bits`].
#[must_use]
pub fn from_ordered_bits(u: u32) -> f32 {
    if u & 0x8000_0000 != 0 {
        f32::from_bits(u & 0x7fff_ffff)
    } else {
        f32::from_bits(!u)
    }
}
