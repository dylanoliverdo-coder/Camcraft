//! An independent reading of one copy of a pattern folder (#9212): the moves
//! of a path against a height field of the stock that stands there. It reads
//! the moves and the stock only. Provenance: our own tests.

use camcraft_app::cl::{MoveKind, Toolpath};
use camcraft_app::geo2d::Point2;

const N: usize = 220;
/// The cell (mm): the field is a square of 44 mm about the origin.
const C: f64 = 0.2;

pub struct Field(Vec<f64>);

/// What a path does to the stock of one copy (mm).
#[derive(Default, Debug, Clone, Copy)]
pub struct Seen {
    /// The deepest that a rapid goes into the stock.
    pub rapid: f64,
    /// The longest straight feed down with the axis of the tool in the stock.
    pub plunge: f64,
    /// The highest side that a feed cuts.
    pub side: f64,
}

impl Field {
    pub fn new(top: f64) -> Self {
        Self(vec![top; N * N])
    }

    fn step(&mut self, [x, y, z]: [f64; 3], r: f64) -> (f64, bool) {
        let half = N as f64 * C * 0.5;
        let (mut deep, mut axis) = (0.0f64, false);
        let from = |v: f64| ((v - r + half) / C).floor().max(0.0) as usize;
        let to = |v: f64| (((v + r + half) / C).ceil().max(0.0) as usize).min(N);
        for j in from(y)..to(y) {
            for i in from(x)..to(x) {
                let d = ((i as f64 + 0.5) * C - half - x).hypot((j as f64 + 0.5) * C - half - y);
                let top = &mut self.0[j * N + i];
                if d <= r && *top > z + 1e-6 {
                    if d <= r - 0.05 {
                        deep = deep.max(*top - z);
                    }
                    axis |= d <= 0.5;
                    *top = z;
                }
            }
        }
        (deep, axis)
    }

    /// The path cuts the stock with a flat tool of radius `r`.
    pub fn cut(&mut self, path: &Toolpath, r: f64) -> Seen {
        let mut seen = Seen::default();
        for m in &path.moves {
            let upright = m.arc.is_none() && (m.to.x - m.from.x).hypot(m.to.y - m.from.y) < 1e-6;
            let chords = if upright { vec![(Point2::new(m.from.x, m.from.y), Point2::new(m.to.x, m.to.y))] } else { m.chords(0.01) };
            let flat: f64 = chords.iter().map(|(a, b)| (b.x - a.x).hypot(b.y - a.y)).sum();
            let (mut gone, mut rapid, mut plunge) = (0.0, 0.0, 0.0);
            for (a, b) in chords {
                let long = (b.x - a.x).hypot(b.y - a.y);
                let z = |g: f64| if flat > 1e-9 { m.from.z + (m.to.z - m.from.z) * g / flat } else { m.from.z };
                let (za, zb) = if upright { (m.from.z, m.to.z) } else { (z(gone), z(gone + long)) };
                gone += long;
                let l = long.hypot(zb - za);
                let n = (l / C).ceil().max(1.0) as usize;
                for q in 1..=n {
                    let t = q as f64 / n as f64;
                    let (deep, axis) = self.step([a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t, za + (zb - za) * t], r);
                    match (m.kind == MoveKind::Rapid, upright) {
                        (true, true) => rapid += deep,
                        (true, false) => rapid = f64::max(rapid, deep),
                        (false, true) => plunge += if axis { l / n as f64 } else { 0.0 },
                        (false, false) => seen.side = seen.side.max(deep),
                    }
                }
            }
            (seen.rapid, seen.plunge) = (seen.rapid.max(rapid), seen.plunge.max(plunge));
        }
        seen
    }
}
