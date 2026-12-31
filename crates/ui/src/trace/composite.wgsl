// The traced stock composited into the 3D pass (M7.2 B3b). One
// fullscreen triangle; each fragment reads the trace frame's vec4
// (depth t, class, shade, status), rebuilds its hit point along the
// viewport's own ray, and writes that point's projected depth so the
// field's surface sorts against the models and lines like any mesh.
// Provenance: deferred-shading composite of a ray-marched depth image,
// textbook rasterization depth (z/w); our own WGSL.

struct C {
    mvp: mat4x4<f32>,
    eye: vec4<f32>,    // xyz eye, w tan(half vertical fov)
    fwd: vec4<f32>,    // xyz forward, w viewport width (px)
    right: vec4<f32>,  // xyz right, w viewport height (px)
    up: vec4<f32>,     // xyz up, w viewport px per trace px
    frame: vec4<f32>,  // trace width, trace height, ortho half height (0 = perspective)
    // fs_stock's verdict palette (M13.4 colour-vision remap)
    clean: vec4<f32>,
    rest: vec4<f32>,
    gouge: vec4<f32>,
    unjudged: vec4<f32>,
    // #5221: the playhead's work turn the frame was marched under -
    // origin xyz, w the signed angle (rad); then the line's unit
    // direction xyz, w 1 when a turn is applied. The march saw the
    // lattice's own (unturned) frame; the hit maps back through it.
    turn0: vec4<f32>,
    turn1: vec4<f32>,
    // #5354: xy the view's top-left pixel in the target (the target
    // covers the ground under the cards; the trace is the view's alone).
    at: vec4<f32>,
};
@group(0) @binding(0) var<uniform> c: C;
@group(0) @binding(1) var<storage, read> px: array<vec4<f32>>;

@vertex
fn vs_full(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let x = f32((i << 1u) & 2u);
    let y = f32(i & 2u);
    return vec4<f32>(x * 2.0 - 1.0, y * 2.0 - 1.0, 0.0, 1.0);
}

struct FOut {
    @location(0) color: vec4<f32>,
    @builtin(frag_depth) depth: f32,
};

@fragment
fn fs_composite(@builtin(position) frag: vec4<f32>) -> FOut {
    let vw = max(c.fwd.w, 1.0);
    let vh = max(c.right.w, 1.0);
    // #5354: the view's own pixel; outside the view nothing was marched.
    let pos = frag.xy - c.at.xy;
    if (pos.x < 0.0 || pos.y < 0.0 || pos.x >= vw || pos.y >= vh) {
        discard;
    }
    let k = max(c.up.w, 1.0);
    let tw = max(u32(c.frame.x), 1u);
    let th = max(u32(c.frame.y), 1u);
    let tx = min(u32(pos.x / k), tw - 1u);
    let ty = min(u32(pos.y / k), th - 1u);
    let s = px[ty * tw + tx];
    // Only a resolved hit draws; a miss shows what is behind, a budget
    // bail is counted by the status line, never painted as material.
    if (s.w != 1.0) {
        discard;
    }
    let u = 2.0 * pos.x / vw - 1.0;
    let v = 1.0 - 2.0 * pos.y / vh;
    // PreviewCamera::ray: the eye's cone, or (#609) in orthographic a
    // parallel ray along fwd from the pixel's point on the eye plane.
    let oh = c.frame.z;
    var origin = c.eye.xyz;
    var dir = c.fwd.xyz;
    if (oh > 0.0) {
        origin = c.eye.xyz + c.right.xyz * (u * oh * (vw / vh)) + c.up.xyz * (v * oh);
    } else {
        let a = c.eye.w * (vw / vh);
        dir = normalize(c.fwd.xyz + c.right.xyz * (u * a) + c.up.xyz * (v * c.eye.w));
    }
    var hit = origin + dir * s.x;
    // #5221: the frame was marched in the lattice's own frame (the
    // camera carried there by the playhead turn's inverse); the hit
    // maps back into the machine frame through the turn itself, so the
    // traced stock sorts against the turned part and the posed tool.
    if (c.turn1.w > 0.5) {
        let o = c.turn0.xyz;
        let t = c.turn0.w;
        let d = normalize(c.turn1.xyz);
        let w = hit - o;
        let k = cross(d, w);
        let e = dot(d, w) * (1.0 - cos(t));
        hit = o + w * cos(t) + k * sin(t) + d * e;
    }
    let clip = c.mvp * vec4<f32>(hit, 1.0);
    if (clip.w <= 0.0) {
        discard;
    }
    let d = clip.z / clip.w;
    if (d < 0.0 || d > 1.0) {
        discard;
    }
    // fs_stock's verdict palette, opaque: steel clean, amber rest, red
    // gouge, flat gray where no verdict was rendered (never green).
    var tint = c.clean.xyz;
    switch (i32(s.y + 0.5)) {
        case 1: { tint = c.rest.xyz; }
        case 2: { tint = c.gouge.xyz; }
        case 3: { tint = c.unjudged.xyz; }
        default: {}
    }
    let light = 0.2 + 0.8 * clamp(s.z, 0.0, 1.0);
    var o: FOut;
    o.color = vec4<f32>(tint * light, 1.0);
    o.depth = d;
    return o;
}
