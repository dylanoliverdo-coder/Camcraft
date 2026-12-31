//! The Ø8 shank of a tilted CM-0600-90 against a solid box, by solid
//! geometry alone: no law of the verifier is asked (#9000).
//!
//! Provenance: our own fixture; a cylinder sampled against a box.

use super::{model, Point3, World};

/// The feeds of S1 at which the shank stands inside the box, by index. The
/// shank starts 10 mm over the tip. The box is square, `2 * half` wide,
/// from Z0 to `top`. A point counts from 0.1 mm inside; the Ø6 kerf of the
/// flutes is left out. The path is in world coordinates, so the frame
/// gives only the lean of the tool.
pub fn feeds_with_the_shank_inside(world: &World, half: f64, top: f64) -> Vec<usize> {
    let e = model::find_by_name(world, "S1").expect("op");
    let frame = model::operation_of(world, &e).expect("operation").params.tilt().expect("tilt").frame().expect("frame");
    let path = model::toolpath_of(world, &e).expect("cached path").path;
    let zero = frame.to_world(Point3::new(0.0, 0.0, 0.0));
    let mut shank = Vec::new();
    for ring in 0..=4 {
        for up in 0..=60 {
            for turn in 0..72 {
                let (r, a) = (3.05 + 0.225 * f64::from(ring), (5.0 * f64::from(turn)).to_radians());
                let q = frame.to_world(Point3::new(r * a.cos(), r * a.sin(), 10.05 + 0.25 * f64::from(up)));
                shank.push((q.x - zero.x, q.y - zero.y, q.z - zero.z));
            }
        }
    }
    let inside = |x: f64, y: f64, z: f64| {
        shank.iter().any(|s| {
            let (x, y, z) = (x + s.0, y + s.1, z + s.2);
            (half - x.abs()).min(half - y.abs()).min(z).min(top - z) > 0.1
        })
    };
    let mut feeds = Vec::new();
    for (i, m) in path.moves.iter().enumerate().filter(|(_, m)| m.feed.is_some()) {
        let on = |a: f64, b: f64, k: u32| a + (b - a) * f64::from(k) / 40.0;
        if (0..=40).any(|k| inside(on(m.from.x, m.to.x, k), on(m.from.y, m.to.y, k), on(m.from.z, m.to.z, k))) {
            feeds.push(i);
        }
    }
    feeds
}
