//! #8796: each stage of the viewport shader translates to GLSL ES 3.00, the
//! language of WebGL2. The browser app stops at start-up when one does not:
//! `Device::create_render_pipeline` panics there. Not on macOS: wgpu has no
//! GL backend there, so its naga has no GLSL writer. And no fragment stage
//! reads the w of its position, which differs between the backends.
//! Provenance: our own test, on naga's public API (through wgpu).
//!
//! Gate map (M4.4): covers ui::viewport (init, wide, arrow, shader).

use egui_wgpu::wgpu::naga;
use naga::back::glsl;
use naga::valid::{Capabilities, ValidationFlags, Validator};
use naga::{Binding, BuiltIn, Expression, ShaderStage, SwizzleComponent, TypeInner};

/// Translate each entry point of `wgsl`; the names that passed, or the
/// first stage that WebGL2 refuses.
fn to_webgl2(wgsl: &str) -> Result<Vec<String>, String> {
    let module = naga::front::wgsl::parse_str(wgsl).map_err(|e| e.emit_to_string(wgsl))?;
    let info = Validator::new(ValidationFlags::all(), Capabilities::empty()).validate(&module).map_err(|e| format!("{e:?}"))?;
    let options = glsl::Options { version: glsl::Version::new_gles(300), ..Default::default() };
    let mut done = Vec::new();
    for entry in &module.entry_points {
        let stage = glsl::PipelineOptions { shader_stage: entry.stage, entry_point: entry.name.clone(), multiview: None };
        let mut out = String::new();
        glsl::Writer::new(&mut out, &module, &info, &options, &stage, naga::proc::BoundsCheckPolicies::default())
            .and_then(|mut w| w.write())
            .map_err(|e| format!("{}: {e}", entry.name))?;
        done.push(entry.name.clone());
    }
    Ok(done)
}

#[test]
fn each_viewport_shader_stage_translates_to_webgl2() {
    let done = to_webgl2(&super::source()).expect("WebGL2 takes each stage");
    for stage in ["vs_main", "fs_main", "vs_wide", "fs_wide", "vs_arrow", "fs_arrow", "vs_occluded", "fs_occluded", "vs_shadow", "fs_shadow"] {
        assert!(done.iter().any(|d| d == stage), "{stage} was translated: {done:?}");
    }
}

/// The check sees the fault of #8796: a screen-linear varying is refused.
#[test]
fn a_linear_varying_is_refused_by_name() {
    let wgsl = "
struct O { @builtin(position) p: vec4<f32>, @location(0) @interpolate(linear) d: f32 };
@vertex fn vs_bad() -> O { return O(vec4<f32>(0.0), 1.0); }
";
    let why = to_webgl2(wgsl).expect_err("GLSL ES has no noperspective");
    assert!(why.contains("vs_bad") && why.contains("NOPERSPECTIVE"), "{why}");
}

/// The fragment stages of `wgsl` that read the w of their position. It is
/// 1 / w on Vulkan, Metal and GL. On Direct3D it is w, and naga 30 passes it
/// through (gfx-rs/wgpu issue 4963), so a value made with it differs there.
fn reads_position_w(wgsl: &str) -> Vec<String> {
    let module = naga::front::wgsl::parse_str(wgsl).unwrap_or_else(|e| panic!("{}", e.emit_to_string(wgsl)));
    let is_position = |b: &Option<Binding>| matches!(b, Some(Binding::BuiltIn(BuiltIn::Position { .. })));
    let reads = |f: &naga::Function| {
        let position = |h| match f.expressions[h] {
            Expression::FunctionArgument(n) => is_position(&f.arguments[n as usize].binding),
            Expression::AccessIndex { base, index } => match f.expressions[base] {
                Expression::FunctionArgument(n) => match &module.types[f.arguments[n as usize].ty].inner {
                    TypeInner::Struct { members, .. } => is_position(&members[index as usize].binding),
                    _ => false,
                },
                _ => false,
            },
            _ => false,
        };
        f.expressions.iter().any(|(_, e)| match e {
            Expression::AccessIndex { base, index: 3 } => position(*base),
            Expression::Swizzle { size, vector, pattern } => position(*vector) && pattern[..*size as usize].contains(&SwizzleComponent::W),
            _ => false,
        })
    };
    module.entry_points.iter().filter(|e| e.stage == ShaderStage::Fragment && reads(&e.function)).map(|e| e.name.clone()).collect()
}

/// Review of #8803: with `clip.w` in `fs_wide` the wide lines were not drawn
/// in a perspective view on Direct3D 12. No run on Linux shows that.
#[test]
fn no_fragment_stage_reads_the_w_of_its_position() {
    assert_eq!(reads_position_w(&super::source()), Vec::<String>::new());
    // The check sees each way to read it, and leaves the pixel place alone.
    let wgsl = "
struct I { @builtin(position) clip: vec4<f32>, @location(0) d: f32 };
@fragment fn member(in: I) -> @location(0) vec4<f32> { return vec4<f32>(in.d * in.clip.w); }
@fragment fn swizzled(in: I) -> @location(0) vec4<f32> { return vec4<f32>(in.clip.zw, 0.0, 1.0); }
@fragment fn bare(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> { return vec4<f32>(p.w); }
@fragment fn place(in: I) -> @location(0) vec4<f32> { return vec4<f32>(in.clip.xy, in.d, 1.0); }
";
    assert_eq!(reads_position_w(wgsl), ["member", "swizzled", "bare"]);
}
