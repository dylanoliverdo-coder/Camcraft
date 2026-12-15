//! The filled direction arrows of the toolpaths (#2261). Each arrow is
//! one instance of the overlay segment layout: the anchor on the path
//! and a point behind it on the same move, with the arrow colour. The
//! vertex shader builds one filled triangle on the screen, centred on the
//! anchor and pointing along the move, at a fixed size in pixels, so the
//! arrow stays small at each zoom level. The fragment shader fades the
//! edges over one pixel. The anchor takes the overlay's lift toward the
//! eye, so an arrow sits on its path and is not buried in a face.
//! Provenance: a screen-space billboard triangle with a barycentric edge
//! fade, standard real-time rendering practice (public graphics
//! literature). Our own code.

/// The arrow length in half line widths: 14 half widths (seven line
/// widths) make a 10.5 px arrow on the default 1.5 px line.
pub const ARROW_HALF_WIDTHS: f32 = 14.0;
/// The shortest and longest arrow the shader draws, in pixels.
pub const ARROW_MIN_PX: f32 = 10.0;
pub const ARROW_MAX_PX: f32 = 32.0;
/// The arrow's base, as a part of its length.
pub const ARROW_BASE: f32 = 0.8;

/// Appended to the viewport shader after `WIDE_SHADER`: it uses `struct
/// U`, `u.vp` (target size, half width, half width + 1 px) and `lifted`.
pub(super) fn arrow_shader() -> String {
    format!(
        "
const ARROW_HALF_WIDTHS: f32 = {ARROW_HALF_WIDTHS:?};
const ARROW_MIN_PX: f32 = {ARROW_MIN_PX:?};
const ARROW_MAX_PX: f32 = {ARROW_MAX_PX:?};
const ARROW_BASE: f32 = {ARROW_BASE:?};
{ARROW_WGSL}"
    )
}

const ARROW_WGSL: &str = "
struct ArrowOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) rgb: vec3<f32>,
    @location(1) bary: vec3<f32>,
};

@vertex
fn vs_arrow(@builtin(vertex_index) vi: u32,
            @location(0) a: vec3<f32>, @location(1) b: vec3<f32>,
            @location(2) rgb_a: vec4<f32>, @location(3) rgb_b: vec4<f32>) -> ArrowOut {
    var out: ArrowOut;
    out.rgb = rgb_a.rgb;
    out.bary = vec3<f32>(f32(vi == 0u), f32(vi == 1u), f32(vi == 2u));
    let qa = lifted(a);
    let qb = lifted(b);
    let half_vp = u.vp.xy * 0.5;
    let sa = qa.xy / max(qa.w, 1e-9) * half_vp;
    let sb = qb.xy / max(qb.w, 1e-9) * half_vp;
    let len = length(sa - sb);
    // Behind the eye, or a move that points at the eye: no arrow (a dot
    // would point nowhere).
    if (qa.z < 0.0 || qb.z < 0.0 || len < 1e-4) {
        out.clip = vec4<f32>(0.0, 0.0, -1.0, 1.0);
        return out;
    }
    let d = (sa - sb) / len;
    let n = vec2<f32>(-d.y, d.x);
    let size = clamp(u.vp.z * ARROW_HALF_WIDTHS, ARROW_MIN_PX, ARROW_MAX_PX);
    // Corner 0 is the tip; 1 and 2 are the base.
    var off = d * size * 0.5;
    if (vi == 1u) { off = -d * size * 0.5 + n * size * ARROW_BASE * 0.5; }
    if (vi == 2u) { off = -d * size * 0.5 - n * size * ARROW_BASE * 0.5; }
    out.clip = qa + vec4<f32>(off / half_vp * qa.w, 0.0, 0.0);
    return out;
}

@fragment
fn fs_arrow(in: ArrowOut) -> @location(0) vec4<f32> {
    let e = min(in.bary.x, min(in.bary.y, in.bary.z));
    let cover = clamp(e / max(fwidth(e), 1e-6) + 0.5, 0.0, 1.0);
    return vec4<f32>(in.rgb, cover);
}
";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shader_carries_the_rust_sizes() {
        let s = arrow_shader();
        assert!(s.contains("const ARROW_MIN_PX: f32 = 10.0;"), "{s}");
        assert!(s.contains("const ARROW_MAX_PX: f32 = 32.0;"));
        assert!(s.contains("fn vs_arrow") && s.contains("fn fs_arrow"));
    }

    #[test]
    fn the_default_line_draws_a_small_arrow() {
        // The default line is 1.5 px: half width 0.75.
        let px = (0.75 * ARROW_HALF_WIDTHS).clamp(ARROW_MIN_PX, ARROW_MAX_PX);
        assert!((10.0..=12.0).contains(&px), "{px} px");
    }
}
