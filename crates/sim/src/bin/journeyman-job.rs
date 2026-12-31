//! journeyman-job - cut one Journeyman group's stock with
//! the `stock_sim` seam and compare it with another engine's stock mesh.
//!
//! Inputs, either:
//!   --camotics <job.camotics>   the CAMotics project our cut lane writes
//!                               (tools, workpiece box, resolution, the NC
//!                               file); the NC is the same G-code subset
//!                               CAMotics cuts (G0/G1/G2/G3, G17/18/19,
//!                               M6 Tn per move, metric). A canned cycle
//!                               (G73/G74/G76/G81-G89) or G91 is refused
//!                               by name with its NC line, never skipped.
//!   --rows <rows.txt>           posed 5-axis rows `x y z i j k feed`
//!                               (feed <= 0 is a rapid), with --tool,
//!                               --stock and --scale.
//! Options:
//!   --backend column|field      stock engine (default column)
//!   --cell <mm>                 override the cell (default: the project's
//!                               resolution, else 0.254)
//!   --ref-stl <stock.stl>       another engine's stock: per-column top
//!                               heights compared with ours
//!   --part-stl <part.stl>       the part: `Stock::deviate` against it
//!   --parts <spec.json>         several parts against the one cut: {"parts": [{"key", "stl"}]};
//!                               each part's deviate under vs_parts[key]
//!   --tol <mm>                  deviate tolerance (default 0.0254)
//!   --capabilities              print what this build can do (JSON) and stop
//!   --out-stl <file>            field arm only: write the stock surface, clipped to the blank
//!   --out-box x0,y0,z0,x1,y1,z1 with --out-stl: write only the stock inside this box and the blank (mm, marching
//!                               tetrahedra streamed by layer at the field cell), closed by
//!                               the box faces (a large stock whose whole grid is past the sample budget)
//!   --shank <mm>                field arm only: cut with this tool length above the tip
//!   --cutting-length project|T=mm,..|<mm>   column arm: check each cutting move for material
//!                               above the flutes (the project's tool length, per-tool lengths,
//!                               or one length for all)
//!                               and report shank strikes; the cut itself is unchanged
//!   --out-closed-stl <file>     column arm: write the stock as a closed mesh
//!   --matrix a,b,...            16 numbers, row-major: setup-to-part for --out-closed-stl
//!   --move-lines <file.json>    camotics input: write each op's per-move NC line numbers
//!   --progressive <spec.json>   column or field arm: after each operation (JOURNEYMAN OPERATION ID n in
//!                               the NC), read sample points of each placed part copy against
//!                               the stock; per-operation surface on the cut / past the line
//!   --tool flat|ball|bull D [corner]   rows input only
//!   --stock x0 y0 z0 x1 y1 z1   rows input only (same units as the rows)
//!   --scale <k>                 rows input only: multiply lengths (25.4)
//!   --stl-scale <k>             multiply --ref-stl / --part-stl lengths
//! An undercut cutter (a keyseat disc or a dovetail: a head wider than
//! its neck) is a tool record with an `undercut` entry, {"neck_diameter",
//! "neck_length"} (mm), beside its one head profile band; the field arm
//! cuts it with CamCraft's `Stock::simulate_undercut` (#1444), the column
//! arm refuses it by name.
//! Prints one JSON object on stdout.
//!
//! Provenance: our driver over CamCraft's own public `stock_sim` API; the
//! G-code reading is the RS-274 subset our post writes.

use camcraft_sim::cl::{Move, MoveKind};
use camcraft_sim::geometry::{Aabb, Point3, Triangle};
use camcraft_sim::geo2d::Point2;
use camcraft_sim::stock_sim::{iso, part_surface, Backend, SdfTool, SimOp, Stock, FIELD_BAND};
use camcraft_tools::undercut::{Head, Undercut};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::time::Instant;

#[derive(Clone, Copy, Debug)]
struct ToolShape {
    radius: f64,
    ball: bool,
    cone: Option<f64>,
    corner: Option<f64>,
}

fn die(msg: String) -> ! {
    eprintln!("journeyman-job: {msg}");
    std::process::exit(1);
}

fn read_stl(path: &str, k: f64) -> Vec<Triangle> {
    let b = std::fs::read(path).unwrap_or_else(|e| die(format!("cannot read {path}: {e}")));
    let ascii = b.starts_with(b"solid") && {
        let n = u32::from_le_bytes([b[80], b[81], b[82], b[83]]) as usize;
        b.len() != 84 + 50 * n
    };
    let mut out = Vec::new();
    if ascii {
        let s = String::from_utf8_lossy(&b);
        let mut v = Vec::with_capacity(3);
        for line in s.lines() {
            let t = line.trim_start();
            if let Some(r) = t.strip_prefix("vertex") {
                let p: Vec<f64> = r.split_whitespace().filter_map(|w| w.parse().ok()).collect();
                if p.len() == 3 {
                    v.push(Point3::new(p[0] * k, p[1] * k, p[2] * k));
                }
                if v.len() == 3 {
                    out.push(Triangle::new(v[0], v[1], v[2]));
                    v.clear();
                }
            }
        }
    } else {
        let n = u32::from_le_bytes([b[80], b[81], b[82], b[83]]) as usize;
        out.reserve(n);
        let f = |o: usize| f32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]) as f64 * k;
        for k in 0..n {
            let o = 84 + 50 * k + 12;
            let p = |j: usize| Point3::new(f(o + 12 * j), f(o + 12 * j + 4), f(o + 12 * j + 8));
            out.push(Triangle::new(p(0), p(1), p(2)));
        }
    }
    out
}

fn write_stl(path: &str, tris: &[Triangle]) {
    let mut b = vec![0u8; 80];
    b.extend_from_slice(&(tris.len() as u32).to_le_bytes());
    for t in tris {
        b.extend_from_slice(&[0u8; 12]);
        for p in [t.a, t.b, t.c] {
            for v in [p.x, p.y, p.z] {
                b.extend_from_slice(&(v as f32).to_le_bytes());
            }
        }
        b.extend_from_slice(&[0u8; 2]);
    }
    std::fs::write(path, b).unwrap_or_else(|e| die(format!("cannot write {path}: {e}")));
}

/// The stock mesh as the binary STL will hold it. A corner is written as its float32 value, so two corners closer
/// than one float32 step are distinct here and one corner in the file: their facets would be written with a repeated
/// corner, and their edges on three or more facets (at 150 mm the float32 step is
/// 15 um). When any facet collapses at float32, the corners are rounded to the float32 values they are written as and
/// CamCraft's own repair weld runs bit-exact on them (`repair::weld` at 0: one index per corner, collapsed, zero-area
/// and duplicate facets dropped). A mesh with none to collapse is written as it was, byte for byte. Returns the facets
/// written and the facets dropped. The file is still judged as written: the lane's check reads it.
fn write_stock_stl(path: &str, tris: &[Triangle]) -> Result<(usize, usize), String> {
    let q = |p: Point3| Point3::new(p.x as f32 as f64, p.y as f32 as f64, p.z as f32 as f64);
    let collapses = tris.iter().any(|t| {
        let (a, b, c) = (q(t.a), q(t.b), q(t.c));
        a == b || b == c || c == a
    });
    if !collapses {
        write_stl(path, tris);
        return Ok((tris.len(), 0));
    }
    let rounded: Vec<Triangle> = tris.iter().map(|t| Triangle::new(q(t.a), q(t.b), q(t.c))).collect();
    let welded = camcraft_sim::geometry::repair::weld(&camcraft_sim::geometry::Mesh::from_facets(rounded), 0.0)
        .map_err(|e| format!("the float32 weld refused the mesh: {e}"))?;
    write_stl(path, &welded.mesh.facets);
    Ok((welded.triangles_after, welded.dropped))
}

/// Columns across the blank: the ceiling, except that a blank side within 1e-9 (relative) of a whole number of cells
/// is that number. With the plain ceiling a side a few ulps long gets an extra row a few femtometres wide, whose
/// closed mesh collapses to zero-area facets and edges on six facets once corners within 1e-8 mm are welded. The
/// same count is offered to CamCraft's `Dexel::block` upstream; until it lands the driver counts for itself (only the
/// driver meshes to the blank edge, and it never reads the stock's extra column).
fn grid(b: [f64; 6], cell: f64) -> (usize, usize) {
    let across = |extent: f64| {
        let (r, k) = (extent / cell, (extent / cell).round());
        if k >= 1.0 && (r - k).abs() <= 1e-9 * k { k as usize } else { r.ceil() as usize }
    };
    (across(b[3] - b[0]), across(b[4] - b[1]))
}

/// Heights within `tol` of the lowest of their run are one height: the box's top `z1` where the run holds it, else
/// the run's lowest (the box's floor `z0` where the run holds it). A run is measured from its lowest value, so it
/// never chains wider than `tol`, and two heights left distinct are more than `tol` apart.
fn merge_heights(h: &[f64], z0: f64, z1: f64, tol: f64) -> Vec<f64> {
    use std::collections::HashMap;
    let mut vals: Vec<f64> = h.iter().copied().chain([z0, z1]).collect();
    vals.sort_by(|a, b| a.partial_cmp(b).unwrap());
    vals.dedup();
    let mut to: HashMap<u64, f64> = HashMap::new();
    let mut k = 0;
    while k < vals.len() {
        let e = k + vals[k..].iter().take_while(|v| **v - vals[k] <= tol).count();
        let run = &vals[k..e];
        let rep = if run.contains(&z1) && !run.contains(&z0) { z1 } else { run[0] };
        for v in run {
            to.insert(v.to_bits(), rep);
        }
        k = e;
    }
    h.iter().map(|v| to[&v.to_bits()]).collect()
}

/// The column stock as a closed solid: per material column a top and a bottom face, and vertical walls where
/// neighbours differ, each wall split at every height standing on its two end lines so no edge has a T-junction.
/// A saddle corner (two diagonal columns above the other two over a band) would put four faces on one edge. It is
/// split, not raised: a sliver (a right triangle with legs of a sixteenth of a cell, standing on the higher of the
/// two low columns, from its top up to the lower of the two high ones) joins the two high columns at the corner, so
/// the corner edge carries two faces. No cell height changes; the material added is the slivers' volume, reported.
/// `m` is an optional row-major 4x4 applied to every vertex (the job's setup-to-part matrix).
fn write_skyline(path: &str, tops: &[f64], nx: usize, ny: usize, b: [f64; 6], cell: f64, m: Option<&[f64]>) -> Value {
    use std::collections::HashMap;
    use std::io::{Seek, SeekFrom, Write};
    let [x0, y0, z0, x1, y1, z1] = b;
    // Heights are taken at f32 (the STL's precision) so two heights the file cannot tell apart are one height here.
    let q = |v: f64| v as f32 as f64 + 0.0;
    let (z0, z1) = (q(z0), q(z1));
    let raw: Vec<f64> = tops.iter().map(|&t| if t.is_finite() && q(t) > z0 { q(t).min(z1) } else { z0 }).collect();
    // f32 still tells 0 from -6e-15, which a reader welding at the box's scale cannot: a wall that short collapses to
    // zero-area facets on edges of six. Heights within one f32 step of the box's largest height are one height.
    let h = merge_heights(&raw, z0, z1, f32::EPSILON as f64 * z0.abs().max(z1.abs()).max(1.0));
    let id = |i: usize, j: usize| j * nx + i;
    let xs: Vec<f64> = (0..=nx).map(|i| if i == nx { x1.min(x0 + nx as f64 * cell) } else { x0 + i as f64 * cell }).collect();
    let ys: Vec<f64> = (0..=ny).map(|j| if j == ny { y1.min(y0 + ny as f64 * cell) } else { y0 + j as f64 * cell }).collect();
    let cellh = |i: isize, j: isize| -> f64 {
        if i < 0 || j < 0 || i >= nx as isize || j >= ny as isize { z0 } else { h[j as usize * nx + i as usize] }
    };
    let corner = |i: usize, j: usize| -> Vec<f64> {
        let (i, j) = (i as isize, j as isize);
        let mut v = vec![z0, cellh(i - 1, j - 1), cellh(i, j - 1), cellh(i - 1, j), cellh(i, j)];
        v.sort_by(|a, b| a.partial_cmp(b).unwrap());
        v.dedup();
        v
    };
    // Saddles and their slivers. A station is a sliver's corner on one of its owner's two edges (eps from the
    // saddle corner): every face that meets its vertical line splits there.
    let eps = cell / 16.0;
    struct Sliver { corner: (usize, usize), owner: (usize, usize), lo: f64, hi: f64, st: [usize; 2] }
    struct Station { p: [f64; 2], along: f64, heights: Vec<f64>, sliver: usize }
    let mut slivers: Vec<Sliver> = Vec::new();
    let mut stations: Vec<Station> = Vec::new();
    // Edge keys: (0, i, j) horizontal y = ys[j], x from xs[i] to xs[i + 1]; (1, i, j) vertical x = xs[i], y from ys[j].
    let mut on_edge: HashMap<(u8, usize, usize), Vec<usize>> = HashMap::new();
    let sorted = |mut v: Vec<f64>| { v.sort_by(|a, b| a.partial_cmp(b).unwrap()); v.dedup(); v };
    for j in 1..ny {
        for i in 1..nx {
            let (a, bb, c, d) = (h[id(i - 1, j - 1)], h[id(i, j - 1)], h[id(i - 1, j)], h[id(i, j)]);
            let pick = if a.min(d) > bb.max(c) {
                Some((if bb >= c { (i, j - 1) } else { (i - 1, j) }, a.min(d)))
            } else if bb.min(c) > a.max(d) {
                Some((if a >= d { (i - 1, j - 1) } else { (i, j) }, bb.min(c)))
            } else {
                None
            };
            let Some(((li, lj), hi)) = pick else { continue };
            let s = slivers.len();
            let lo = h[id(li, lj)];
            let (ex, ekey) = if li == i { (xs[i] + eps, (0u8, i, j)) } else { (xs[i] - eps, (0u8, i - 1, j)) };
            let across_h = h[id(li, if lj == j { j - 1 } else { j })];
            stations.push(Station { p: [ex, ys[j]], along: ex, heights: sorted(vec![lo, hi, across_h]), sliver: s });
            on_edge.entry(ekey).or_default().push(stations.len() - 1);
            let (ey, vkey) = if lj == j { (ys[j] + eps, (1u8, i, j)) } else { (ys[j] - eps, (1u8, i, j - 1)) };
            let across_v = h[id(if li == i { i - 1 } else { i }, lj)];
            stations.push(Station { p: [xs[i], ey], along: ey, heights: sorted(vec![lo, hi, across_v]), sliver: s });
            on_edge.entry(vkey).or_default().push(stations.len() - 1);
            slivers.push(Sliver { corner: (i, j), owner: (li, lj), lo, hi, st: [stations.len() - 2, stations.len() - 1] });
        }
    }
    for v in on_edge.values_mut() {
        v.sort_by(|a, b| stations[*a].along.partial_cmp(&stations[*b].along).unwrap());
    }
    let own_at: HashMap<(usize, usize), usize> = slivers.iter().enumerate().map(|(k, s)| (s.corner, k)).collect();
    let xf = |p: [f64; 3]| -> [f32; 3] {
        match m {
            Some(m) => [
                (m[0] * p[0] + m[1] * p[1] + m[2] * p[2] + m[3]) as f32,
                (m[4] * p[0] + m[5] * p[1] + m[6] * p[2] + m[7]) as f32,
                (m[8] * p[0] + m[9] * p[1] + m[10] * p[2] + m[11]) as f32,
            ],
            None => [p[0] as f32, p[1] as f32, p[2] as f32],
        }
    };
    let f = std::fs::File::create(path).unwrap_or_else(|e| die(format!("cannot write {path}: {e}")));
    let mut w = std::io::BufWriter::with_capacity(1 << 22, f);
    w.write_all(&[0u8; 84]).unwrap();
    let mut n: u64 = 0;
    let mut tri = |w: &mut std::io::BufWriter<std::fs::File>, a: [f64; 3], b2: [f64; 3], c: [f64; 3]| {
        let mut rec = [0u8; 50];
        for (k, p) in [a, b2, c].iter().enumerate() {
            let q = xf(*p);
            for (l, v) in q.iter().enumerate() {
                rec[12 + 12 * k + 4 * l..16 + 12 * k + 4 * l].copy_from_slice(&v.to_le_bytes());
            }
        }
        w.write_all(&rec).unwrap();
        n += 1;
    };
    let empty: Vec<usize> = Vec::new();
    let edge_stations = |k: (u8, usize, usize)| on_edge.get(&k).unwrap_or(&empty);
    let mut volume = 0.0;
    for j in 0..ny {
        for i in 0..nx {
            let z = h[id(i, j)];
            if z <= z0 { continue; }
            let (xa, xb, ya, yb) = (xs[i], xs[i + 1], ys[j], ys[j + 1]);
            volume += (z - z0) * (xb - xa) * (yb - ya);
            let keys = [(0u8, i, j), (1u8, i + 1, j), (0u8, i, j + 1), (1u8, i, j)];
            if keys.iter().all(|k| edge_stations(*k).is_empty()) {
                tri(&mut w, [xa, ya, z], [xb, ya, z], [xb, yb, z]);
                tri(&mut w, [xa, ya, z], [xb, yb, z], [xa, yb, z]);
                tri(&mut w, [xa, ya, z0], [xb, yb, z0], [xb, ya, z0]);
                tri(&mut w, [xa, ya, z0], [xa, yb, z0], [xb, yb, z0]);
                continue;
            }
            // Top and bottom as fans from the cell centre over the boundary loop (CCW from +z), so every station
            // on this cell's edges is a vertex. The top skips a corner where this cell owns a sliver (its two
            // stations cut that corner off); the bottom carries only the stations of slivers that stand on z0.
            let cs = [[xa, ya], [xb, ya], [xb, yb], [xa, yb]];
            let ks = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)];
            let (mut top, mut bot) = (Vec::new(), Vec::new());
            for k in 0..4 {
                let owned = own_at.get(&ks[k]).is_some_and(|s| slivers[*s].owner == (i, j));
                if !owned { top.push(cs[k]); }
                bot.push(cs[k]);
                let list = edge_stations(keys[k]);
                let ordered: Vec<usize> = if k >= 2 { list.iter().rev().copied().collect() } else { list.clone() };
                for s in ordered {
                    let sl = &slivers[stations[s].sliver];
                    top.push(stations[s].p);
                    if sl.owner != (i, j) && sl.lo <= z0 { bot.push(stations[s].p); }
                }
            }
            let c = [(xa + xb) / 2.0, (ya + yb) / 2.0];
            for k in 0..top.len() {
                let (p, r) = (top[k], top[(k + 1) % top.len()]);
                tri(&mut w, [c[0], c[1], z], [p[0], p[1], z], [r[0], r[1], z]);
            }
            for k in 0..bot.len() {
                let (p, r) = (bot[k], bot[(k + 1) % bot.len()]);
                tri(&mut w, [c[0], c[1], z0], [r[0], r[1], z0], [p[0], p[1], z0]);
            }
        }
    }
    // One wall: end lines p (heights la) and q (heights lb), between lo and hi, facing `out`.
    let mut wall = |w: &mut std::io::BufWriter<std::fs::File>, p: [f64; 2], q: [f64; 2], la: &[f64], lb: &[f64], lo: f64, hi: f64, out: [f64; 2]| {
        let a: Vec<f64> = la.iter().copied().filter(|z| *z >= lo && *z <= hi).collect();
        let bq: Vec<f64> = lb.iter().copied().filter(|z| *z >= lo && *z <= hi).collect();
        // cross(q - p, +z) = (dy, -dx): flip when it points away from `out`.
        let flip = (q[1] - p[1]) * out[0] - (q[0] - p[0]) * out[1] < 0.0;
        let (mut ia, mut ib) = (0usize, 0usize);
        while ia + 1 < a.len() || ib + 1 < bq.len() {
            let adv_a = ib + 1 == bq.len() || (ia + 1 < a.len() && a[ia + 1] <= bq[ib + 1]);
            let (u, v, s) = if adv_a {
                let t = ([p[0], p[1], a[ia]], [q[0], q[1], bq[ib]], [p[0], p[1], a[ia + 1]]);
                ia += 1;
                t
            } else {
                let t = ([p[0], p[1], a[ia]], [q[0], q[1], bq[ib]], [q[0], q[1], bq[ib + 1]]);
                ib += 1;
                t
            };
            if flip { tri(w, u, s, v) } else { tri(w, u, v, s) }
        }
    };
    // Every cell edge, split at its stations. On the piece between a saddle corner and its sliver's station the
    // owner's side stands at the sliver's top.
    struct Pt { p: [f64; 2], heights: Vec<f64>, corner: Option<(usize, usize)>, sliver: Option<usize> }
    for kind in 0..2u8 {
        let (ni, nj) = if kind == 0 { (nx, ny + 1) } else { (nx + 1, ny) };
        for j in 0..nj {
            for i in 0..ni {
                // Sides a (below / left) and b (above / right); `out` when a stands higher.
                let (ca, cb, k1, p1, out) = if kind == 0 {
                    ((i as isize, j as isize - 1), (i as isize, j as isize), (i + 1, j), [xs[i + 1], ys[j]], [0.0, 1.0])
                } else {
                    ((i as isize - 1, j as isize), (i as isize, j as isize), (i, j + 1), [xs[i], ys[j + 1]], [1.0, 0.0])
                };
                let list = edge_stations((kind, i, j));
                let (ha0, hb0) = (cellh(ca.0, ca.1), cellh(cb.0, cb.1));
                if ha0 == hb0 && list.is_empty() { continue; }
                let mut pts = vec![Pt { p: [xs[i], ys[j]], heights: corner(i, j), corner: Some((i, j)), sliver: None }];
                for s in list {
                    pts.push(Pt { p: stations[*s].p, heights: stations[*s].heights.clone(), corner: None, sliver: Some(stations[*s].sliver) });
                }
                pts.push(Pt { p: p1, heights: corner(k1.0, k1.1), corner: Some(k1), sliver: None });
                for seg in pts.windows(2) {
                    let (mut ha, mut hb) = (ha0, hb0);
                    for (st, other) in [(&seg[0], &seg[1]), (&seg[1], &seg[0])] {
                        if let (Some(s), Some(k)) = (st.sliver, other.corner) {
                            let sl = &slivers[s];
                            if sl.corner == k {
                                let o = (sl.owner.0 as isize, sl.owner.1 as isize);
                                if o == ca { ha = sl.hi } else if o == cb { hb = sl.hi }
                            }
                        }
                    }
                    if ha == hb { continue; }
                    let o = if ha > hb { out } else { [-out[0], -out[1]] };
                    wall(&mut w, seg[0].p, seg[1].p, &seg[0].heights, &seg[1].heights, ha.min(hb), ha.max(hb), o);
                }
            }
        }
    }
    // The slivers' own faces: the top at the band's top, the face across the owner cell, and a bottom on z0.
    let oriented = |a: [f64; 3], b2: [f64; 3], c: [f64; 3], want: [f64; 3]| {
        let (u, v) = ([b2[0] - a[0], b2[1] - a[1], b2[2] - a[2]], [c[0] - a[0], c[1] - a[1], c[2] - a[2]]);
        let nrm = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        if nrm[0] * want[0] + nrm[1] * want[1] + nrm[2] * want[2] < 0.0 { (a, c, b2) } else { (a, b2, c) }
    };
    let mut sliver_vol = 0.0;
    for sl in &slivers {
        let p = [xs[sl.corner.0], ys[sl.corner.1]];
        let (e1, e2) = (stations[sl.st[0]].p, stations[sl.st[1]].p);
        let (a, b2, c) = oriented([p[0], p[1], sl.hi], [e1[0], e1[1], sl.hi], [e2[0], e2[1], sl.hi], [0.0, 0.0, 1.0]);
        tri(&mut w, a, b2, c);
        let out = [(e1[0] + e2[0]) / 2.0 - p[0], (e1[1] + e2[1]) / 2.0 - p[1], 0.0];
        let (a, b2, c) = oriented([e1[0], e1[1], sl.lo], [e2[0], e2[1], sl.lo], [e2[0], e2[1], sl.hi], out);
        tri(&mut w, a, b2, c);
        let (a, b2, c) = oriented([e1[0], e1[1], sl.lo], [e2[0], e2[1], sl.hi], [e1[0], e1[1], sl.hi], out);
        tri(&mut w, a, b2, c);
        if sl.lo <= z0 {
            let (a, b2, c) = oriented([p[0], p[1], z0], [e1[0], e1[1], z0], [e2[0], e2[1], z0], [0.0, 0.0, -1.0]);
            tri(&mut w, a, b2, c);
        }
        sliver_vol += 0.5 * eps * eps * (sl.hi - sl.lo);
    }
    w.flush().unwrap();
    let mut f = w.into_inner().unwrap();
    f.seek(SeekFrom::Start(80)).unwrap();
    f.write_all(&(n as u32).to_le_bytes()).unwrap();
    let band_max = slivers.iter().map(|s| s.hi - s.lo).fold(0.0f64, f64::max);
    json!({"path": path, "facets": n, "volume_mm3": volume + sliver_vol, "saddles": slivers.len(),
           "saddle_band_max_mm": band_max, "saddle_sliver_mm": eps, "saddle_sliver_mm3": sliver_vol,
           "saddle_cells_raised": 0, "saddle_raise_max_mm": 0.0,
           "saddle_basis": "each saddle corner split by a sliver (right triangle, legs a sixteenth of a cell) from the higher low column's top to the lower high column's top; no cell raised",
           "frame": if m.is_some() { "part (setup-to-part matrix applied)" } else { "setup" }})
}

#[cfg(test)]
mod skyline_tests {
    use super::{grid, write_skyline};
    use std::collections::HashMap;

    fn read(path: &std::path::Path) -> Vec<[[f32; 3]; 3]> {
        let b = std::fs::read(path).unwrap();
        let n = u32::from_le_bytes(b[80..84].try_into().unwrap()) as usize;
        assert_eq!(b.len(), 84 + 50 * n);
        (0..n).map(|t| {
            let r = &b[84 + 50 * t..];
            let v = |k: usize, l: usize| f32::from_le_bytes(r[12 + 12 * k + 4 * l..16 + 12 * k + 4 * l].try_into().unwrap());
            [[v(0, 0), v(0, 1), v(0, 2)], [v(1, 0), v(1, 1), v(1, 2)], [v(2, 0), v(2, 1), v(2, 2)]]
        }).collect()
    }

    /// Closed and oriented: every directed edge (by exact vertex) once, and its reverse once; no zero-area facet;
    /// returns the enclosed volume.
    fn closed_volume(tris: &[[[f32; 3]; 3]]) -> f64 {
        let key = |p: [f32; 3]| (p[0].to_bits(), p[1].to_bits(), p[2].to_bits());
        let mut edges: HashMap<_, i32> = HashMap::new();
        let mut vol = 0.0;
        for t in tris {
            let d = |a: usize, b: usize| [(t[b][0] - t[a][0]) as f64, (t[b][1] - t[a][1]) as f64, (t[b][2] - t[a][2]) as f64];
            let (u, v) = (d(0, 1), d(0, 2));
            let cr = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
            assert!(cr.iter().map(|c| c * c).sum::<f64>() > 0.0, "zero-area facet {t:?}");
            for k in 0..3 {
                *edges.entry((key(t[k]), key(t[(k + 1) % 3]))).or_default() += 1;
            }
            let p = |k: usize| [t[k][0] as f64, t[k][1] as f64, t[k][2] as f64];
            let (a, b, c) = (p(0), p(1), p(2));
            vol += (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0]) + a[2] * (b[0] * c[1] - b[1] * c[0])) / 6.0;
        }
        for (&(a, b), &n) in &edges {
            assert_eq!(n, 1, "directed edge used {n} times");
            assert_eq!(edges.get(&(b, a)).copied(), Some(1), "edge without its twin (open or T-junction)");
        }
        vol
    }

    #[test]
    fn random_skylines_with_saddles_are_closed_and_keep_their_volume() {
        let dir = std::env::temp_dir();
        let mut seed: u64 = 0x9E37_79B9_7F4A_7C15;
        let mut saddles = 0;
        for case in 0..60 {
            let (nx, ny) = (3 + case % 9, 2 + case % 7);
            let levels = [f64::NEG_INFINITY, 1.0, 2.5, 4.0, 18.3];
            let tops: Vec<f64> = (0..nx * ny).map(|_| {
                seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17;
                levels[(seed % levels.len() as u64) as usize]
            }).collect();
            let cell = 0.254;
            let b = [-1.0, 2.0, 0.0, -1.0 + nx as f64 * cell, 2.0 + ny as f64 * cell, 20.0];
            let path = dir.join(format!("jm-skyline-test-{}-{case}.stl", std::process::id()));
            let rep = write_skyline(path.to_str().unwrap(), &tops, nx, ny, b, cell, None);
            let vol = closed_volume(&read(&path));
            std::fs::remove_file(&path).ok();
            let cells: f64 = tops.iter().map(|t| if t.is_finite() { t.min(20.0) } else { 0.0 }).sum::<f64>() * cell * cell;
            let want = rep["volume_mm3"].as_f64().unwrap();
            assert!((vol - want).abs() < 1e-3 * want.max(1.0), "case {case}: mesh {vol} vs reported {want}");
            assert!((want - cells - rep["saddle_sliver_mm3"].as_f64().unwrap()).abs() < 1e-6, "case {case}");
            assert_eq!(rep["saddle_cells_raised"].as_u64(), Some(0));
            saddles += rep["saddles"].as_u64().unwrap();
        }
        assert!(saddles > 20, "the random grids must exercise saddles ({saddles})");
    }

    /// A 12.7 mm blank side read back from a rigid move two ulps long (50 cells of 0.254 plus about 1e-14):
    /// the closed mesh keeps every facet's three corners apart after a 1e-8 mm weld (as trimesh and Manifold weld).
    #[test]
    fn a_blank_side_a_few_ulps_long_keeps_the_closed_mesh_valid_after_a_weld() {
        let cell = 0.254;
        let b = [-1.0, -f64::from_bits(12.7f64.to_bits() + 2), 0.0, -1.0 + 4.0 * cell, -0.0, 5.0];
        let (nx, ny) = grid(b, cell);
        let tops: Vec<f64> = (0..nx * ny).map(|k| if k % 7 == 3 { 2.0 } else { 4.0 }).collect();
        let path = std::env::temp_dir().join(format!("jm-skyline-ulps-{}.stl", std::process::id()));
        write_skyline(path.to_str().unwrap(), &tops, nx, ny, b, cell, None);
        let tris = read(&path);
        std::fs::remove_file(&path).ok();
        closed_after_weld(&tris);
        assert_eq!(ny, 50);
        closed_volume(&tris);
    }

    /// Column tops a few femtometres apart (a face at z = 0 cut to -6e-15 by rounding next to one left at 0, and one
    /// a micrometre under the box top, inside one f32 step of the box's largest height): one height each, so no wall a weld collapses, and the volume is the merged one.
    #[test]
    fn heights_a_few_femtometres_apart_are_one_height() {
        let (cell, nx, ny) = (0.254, 6, 5);
        let b = [-1.0, -1.0, -31.75, -1.0 + nx as f64 * cell, -1.0 + ny as f64 * cell, 1.27];
        let tops: Vec<f64> = (0..nx * ny).map(|k| [0.0, -6e-15, 0.0, 1.27 - 1e-6, -6e-15, -10.0][k % 6]).collect();
        let path = std::env::temp_dir().join(format!("jm-skyline-fs-{}.stl", std::process::id()));
        let rep = write_skyline(path.to_str().unwrap(), &tops, nx, ny, b, cell, None);
        let tris = read(&path);
        std::fs::remove_file(&path).ok();
        closed_after_weld(&tris);
        let vol = closed_volume(&tris);
        let want: f64 = tops.iter().map(|t| if *t > -1.0 { if *t > 1.0 { 33.02 } else { 31.75 } } else { 21.75 }).sum::<f64>() * cell * cell;
        assert!((vol - want).abs() < 1e-3 && (rep["volume_mm3"].as_f64().unwrap() - want).abs() < 1e-6, "{vol} {want}");
    }

    /// After welding corners within 1e-8 mm (as trimesh and Manifold do): no facet loses a corner, and every edge
    /// is on exactly two facets, once each way.
    fn closed_after_weld(tris: &[[[f32; 3]; 3]]) {
        let weld = |p: [f32; 3]| p.map(|v| (v as f64 * 1e8).round() as i64);
        let mut edges: HashMap<([i64; 3], [i64; 3]), i32> = HashMap::new();
        for t in tris {
            let k = [weld(t[0]), weld(t[1]), weld(t[2])];
            assert!(k[0] != k[1] && k[1] != k[2] && k[0] != k[2], "facet collapses at the weld: {t:?}");
            for e in 0..3 {
                *edges.entry((k[e], k[(e + 1) % 3])).or_default() += 1;
            }
        }
        for (&(a, b2), &n) in &edges {
            assert_eq!((n, edges.get(&(b2, a)).copied()), (1, Some(1)), "welded edge on more than two facets");
        }
    }
}

/// Rim copies of a band's cone (see `profile_atoms`).
const PHI: usize = 24;

/// Our CAMotics fork's revolved profile bands `[z0, z1, inner r0, inner r1, outer r0, outer r1]` (mm, tip at z = 0)
/// as CamCraft column atoms, each with the lift of the moves it is swept along. A band that widens upward (or
/// keeps its radius) is the flat disc of its lower radius lifted to z0, plus, where it widens, the sharp cone of
/// its slope swept around that disc's rim: the frustum is exactly the disc's Minkowski sum with the cone, so `PHI`
/// copies on the rim are an inner approximation within r0 (1 - cos(pi / PHI)) radially. A band narrower above than
/// below (an undercut) or with an inner radius (a hollow tool) cannot stand on the column engine's upright atoms
/// and is refused by name. None when the record has no bands.
fn profile_atoms(rec: &Value) -> Option<Result<Vec<(ToolShape, [f64; 3])>, String>> {
    let rows = rec["profile_bands"].as_array()?;
    if rows.is_empty() {
        return None;
    }
    let mut bands: Vec<[f64; 6]> = Vec::new();
    for r in rows {
        let v: Vec<f64> = r.as_array().map(|a| a.iter().filter_map(Value::as_f64).collect()).unwrap_or_default();
        if v.len() != 6 {
            return Some(Err("a profile band needs six numbers".into()));
        }
        bands.push([v[0], v[1], v[2], v[3], v[4], v[5]]);
    }
    bands.sort_by(|a, b| a[0].partial_cmp(&b[0]).unwrap_or(std::cmp::Ordering::Equal));
    let mut atoms = Vec::new();
    let mut below = 0.0f64;
    for &[z0, z1, i0, i1, r0, r1] in &bands {
        if i0 > 0.0 || i1 > 0.0 {
            return Some(Err(format!("hollow profile band (inner radius {i0} to {i1} mm): not an upright solid")));
        }
        if r1 + 1e-9 < r0 || r0 + 1e-9 < below {
            return Some(Err(format!("undercut profile band (radius {r0} to {r1} mm over z {z0} to {z1} mm): narrower above than below")));
        }
        below = r1;
        if r0 > 1e-9 {
            atoms.push((ToolShape { radius: r0, ball: false, cone: None, corner: None }, [0.0, 0.0, z0]));
        }
        if r1 > r0 + 1e-9 {
            let cone = ToolShape { radius: r1 - r0, ball: false, cone: Some((z1 - z0) / (r1 - r0)), corner: None };
            if r0 <= 1e-9 {
                atoms.push((cone, [0.0, 0.0, z0]));
            } else {
                for k in 0..PHI {
                    let a = std::f64::consts::TAU * k as f64 / PHI as f64;
                    atoms.push((cone, [r0 * a.cos(), r0 * a.sin(), z0]));
                }
            }
        }
    }
    Some(Ok(atoms))
}

/// An undercut cutter record as CamCraft's own `Undercut` (#1444) and its neck length: the head from the record's one
/// profile band from the tip (a disc, or a frustum narrowing upward at the band's own slope), the neck from its
/// `undercut` entry (the recorded neck or arbor diameter and its length above the head). None when the record has no
/// `undercut` entry; a reason when the entry and the band do not make an undercut cutter.
fn undercut_of(rec: &Value) -> Option<Result<(Undercut, f64), String>> {
    let u = rec.get("undercut")?;
    let band: Vec<f64> = match rec["profile_bands"].as_array().map(Vec::as_slice) {
        Some([b]) => b.as_array().map(|a| a.iter().filter_map(Value::as_f64).collect()).unwrap_or_default(),
        _ => Vec::new(),
    };
    let [z0, z1, i0, i1, r0, r1] = band[..] else {
        return Some(Err("an undercut cutter needs its head as one profile band of six numbers".into()));
    };
    if !band.iter().all(|v| v.is_finite()) || z0.abs() > 1e-9 || z1 <= z0 || i0 != 0.0 || i1 != 0.0 || r0 <= 0.0
        || r1 > r0 + 1e-9 || r1 < 0.0
    {
        return Some(Err(format!(
            "undercut head band (z {z0} to {z1} mm, radius {r0} to {r1} mm) is not a disc or a frustum narrowing upward from the tip"
        )));
    }
    // A band states no corner radius (#8135, #4004), so the head is the sharp one it draws.
    let head = if r0 - r1 <= 1e-9 { Head::Disc { corner_r: 0.0 } } else { Head::Dove { cot: (r0 - r1) / (z1 - z0), corner_r: 0.0 } };
    let (Some(neck_d), Some(neck_len)) = (u["neck_diameter"].as_f64(), u["neck_length"].as_f64()) else {
        return Some(Err("an undercut entry needs neck_diameter and neck_length (mm)".into()));
    };
    if !(neck_d.is_finite() && neck_d > 0.0 && neck_len.is_finite() && neck_len > 0.0) {
        return Some(Err(format!("undercut neck {neck_d} mm across, {neck_len} mm long: needs positive finite sizes")));
    }
    // Said here, before the cut, so --check names it (`simulate_undercut` refuses a neck not under the head too).
    if neck_d / 2.0 > r1 + 1e-9 || neck_d / 2.0 >= r0 {
        return Some(Err(format!(
            "undercut neck radius {} mm is not under the head (radius {r0} mm at the tip, {r1} mm at its top)",
            neck_d / 2.0
        )));
    }
    Some(Ok((Undercut { r: r0, height: z1, neck_r: neck_d / 2.0, head }, neck_len)))
}

/// The moves carried by `d` (tip positions and XY arc centres).
fn lifted(moves: &[Move], d: [f64; 3]) -> Vec<Move> {
    moves
        .iter()
        .map(|m| {
            let mut m = *m;
            m.from = Point3::new(m.from.x + d[0], m.from.y + d[1], m.from.z + d[2]);
            m.to = Point3::new(m.to.x + d[0], m.to.y + d[1], m.to.z + d[2]);
            if let Some(a) = m.arc.as_mut() {
                a.center = Point2::new(a.center.x + d[0], a.center.y + d[1]);
            }
            m
        })
        .collect()
}

/// CAMotics tool record -> the stock_sim atom. `conical` is a cone of
/// height `length` to `diameter` (the virtual sharp leads); `ballnose`
/// the sphere; `snubnose` a bull nose; anything else the flat cylinder
/// (a tapped-thread record cuts its major-diameter cylinder here).
fn camotics_tool(t: &Value) -> Option<ToolShape> {
    let d = t["diameter"].as_f64()?;
    if d <= 0.0 {
        return None;
    }
    let r = d / 2.0;
    let shape = t["shape"].as_str().unwrap_or("cylindrical");
    Some(match shape {
        "ballnose" => ToolShape { radius: r, ball: true, cone: None, corner: None },
        "conical" => {
            let h = t["length"].as_f64().unwrap_or(r);
            ToolShape { radius: r, ball: false, cone: Some(h / r), corner: None }
        }
        "snubnose" => {
            let sd = t["snub_diameter"].as_f64().unwrap_or(d);
            let corner = ((d - sd) / 2.0).max(1e-6).min(r);
            ToolShape { radius: r, ball: false, cone: None, corner: Some(corner) }
        }
        _ => match t["corner_radius"].as_f64() {
            // Our CAMotics fork's bull nose: a cylinder with a corner radius.
            Some(c) if c > 0.0 && c < r => ToolShape { radius: r, ball: false, cone: None, corner: Some(c) },
            Some(c) if c >= r => ToolShape { radius: r, ball: true, cone: None, corner: None },
            _ => ToolShape { radius: r, ball: false, cone: None, corner: None },
        },
    })
}

fn word(line: &str, c: char) -> Option<f64> {
    let mut it = line.char_indices().peekable();
    while let Some((i, ch)) = it.next() {
        if ch == c {
            let rest = &line[i + 1..];
            let end = rest
                .find(|x: char| !(x.is_ascii_digit() || x == '.' || x == '-' || x == '+'))
                .unwrap_or(rest.len());
            if end > 0 {
                return rest[..end].parse().ok();
            }
        }
    }
    None
}

/// Chord an arc in plane (u, v) with normal coordinate w: points from a to b
/// about centre c, sagitta <= tol.
fn arc_points(a: [f64; 3], b: [f64; 3], c: [f64; 2], ccw: bool, plane: (usize, usize, usize), tol: f64) -> Vec<[f64; 3]> {
    let (u, v, w) = plane;
    let r = ((a[u] - c[0]).powi(2) + (a[v] - c[1]).powi(2)).sqrt();
    let a0 = (a[v] - c[1]).atan2(a[u] - c[0]);
    let mut a1 = (b[v] - c[1]).atan2(b[u] - c[0]);
    let tau = std::f64::consts::TAU;
    if ccw {
        while a1 <= a0 + 1e-12 { a1 += tau; }
    } else {
        while a1 >= a0 - 1e-12 { a1 -= tau; }
    }
    let sweep = a1 - a0;
    let step = if r > tol { 2.0 * (1.0 - tol / r).acos() } else { sweep.abs() };
    let n = ((sweep.abs() / step.max(1e-6)).ceil() as usize).clamp(1, 100_000);
    (1..=n)
        .map(|k| {
            let t = k as f64 / n as f64;
            let ang = a0 + sweep * t;
            let mut p = [0.0; 3];
            p[u] = c[0] + r * ang.cos();
            p[v] = c[1] + r * ang.sin();
            p[w] = a[w] + (b[w] - a[w]) * t;
            if k == n { p = b; }
            p
        })
        .collect()
}

/// Every G number on a line ("G81G99" and "G81 G99" alike), as integers; G-words with a fraction are kept as
/// their integer part times 10 plus the tenth (G90.1 -> 901) so they never read as a whole code.
fn g_words(line: &str) -> Vec<u32> {
    let b = line.as_bytes();
    let mut out = Vec::new();
    for (i, &c) in b.iter().enumerate() {
        if (c == b'G' || c == b'g') && (i == 0 || !b[i - 1].is_ascii_alphanumeric() || b[i - 1].is_ascii_digit()) {
            let rest = &line[i + 1..];
            let end = rest.find(|x: char| !(x.is_ascii_digit() || x == '.')).unwrap_or(rest.len());
            let w = &rest[..end];
            match w.split_once('.') {
                Some((a, f)) => if let (Ok(a), Ok(f)) = (a.parse::<u32>(), f.parse::<u32>()) { out.push(a * 10 + f) },
                None => if let Ok(a) = w.parse::<u32>() { out.push(a) },
            }
        }
    }
    out
}

/// A word whose motion this reader does not expand: cutting it would silently skip or misplace material, so the
/// program is refused by name (the lane routes such a program to CAMotics).
fn refused_word(g: u32) -> Option<&'static str> {
    match g {
        73 | 74 | 76 | 81..=89 => Some("canned cycle (not expanded upstream; this reader cuts G0/G1/G2/G3 only)"),
        91 => Some("incremental positioning (this reader reads absolute G90 only)"),
        _ => None,
    }
}

/// One run of moves of one tool within one operation, in program order.
type NcOp = (i64, Option<i64>, Vec<Move>, Vec<usize>);

/// Our post's G-code -> runs of moves per (tool number, operation), in program order: the moves and, for each move,
/// its 1-based NC line. The operation is the id in our post's `(JOURNEYMAN OPERATION ID n)` comment (None before
/// the first one).
/// The project's own oriented path (CAMotics `path`: one dict per move, X Y Z in mm, `tool`, `type`
/// rapid|cutting, `feed`, `operation_id`, `line`, and `tool_orientation` [x, y, z, w], the unit quaternion
/// that turns the vertical tool onto the move's tool axis). Indexed and posed jobs carry their tilt here and
/// not in the NC file. Each move's axis is q applied to +Z; an upright axis stays None (the column case).
fn read_path(path: &[Value], max_seg: f64) -> Vec<NcOp> {
    let mut ops: Vec<NcOp> = Vec::new();
    let mut prev: Option<Point3> = None;
    for (i, d) in path.iter().enumerate() {
        let c = |k: &str| d[k].as_f64().unwrap_or_else(|| die(format!("path move {i}: no {k}")));
        let p = Point3::new(c("X"), c("Y"), c("Z"));
        let Some(a) = prev.replace(p) else { continue };
        if (a.x - p.x).abs() + (a.y - p.y).abs() + (a.z - p.z).abs() <= 1e-12 { continue; }
        let tool = d["tool"].as_i64().unwrap_or(0);
        let op = d["operation_id"].as_i64();
        let ln = d["line"].as_u64().unwrap_or(0) as usize;
        let cutting = d["type"].as_str() != Some("rapid");
        let feed = d["feed"].as_f64().filter(|f| *f > 0.0);
        let mut m = Move::new(if cutting { MoveKind::Feed } else { MoveKind::Rapid }, a, p, if cutting { feed } else { None });
        if let Some(q) = d["tool_orientation"].as_array() {
            let q: Vec<f64> = q.iter().map(|v| v.as_f64().unwrap_or(f64::NAN)).collect();
            if q.len() != 4 || q.iter().any(|v| !v.is_finite()) { die(format!("path move {i}: tool_orientation is not 4 numbers")); }
            let n = (q.iter().map(|v| v * v).sum::<f64>()).sqrt();
            if (n - 1.0).abs() > 1e-6 { die(format!("path move {i}: tool_orientation is not a unit quaternion")); }
            let (x, y, z, w) = (q[0] / n, q[1] / n, q[2] / n, q[3] / n);
            let ax = [2.0 * (x * z + w * y), 2.0 * (y * z - w * x), 1.0 - 2.0 * (x * x + y * y)];
            if !(ax[0].abs() < 1e-12 && ax[1].abs() < 1e-12 && ax[2] > 0.0) { m = m.with_axis(ax); }
        }
        // A long cut in pieces of at most max_seg (the field arm refuses a chord whose window passes 4M cells).
        let len = ((p.x - a.x).powi(2) + (p.y - a.y).powi(2) + (p.z - a.z).powi(2)).sqrt();
        let n = if cutting { ((len / max_seg).ceil() as usize).max(1) } else { 1 };
        let lerp = |f: f64| Point3::new(a.x + (p.x - a.x) * f, a.y + (p.y - a.y) * f, a.z + (p.z - a.z) * f);
        for s in 0..n {
            let end = if s + 1 == n { p } else { lerp((s + 1) as f64 / n as f64) };
            let mut piece = Move::new(m.kind, lerp(s as f64 / n as f64), end, m.feed);
            if let Some(ax) = m.axis { piece = piece.with_axis(ax); }
            match ops.last_mut() {
                Some((t, o, v, l)) if *t == tool && *o == op => { v.push(piece); l.push(ln); }
                _ => ops.push((tool, op, vec![piece], vec![ln])),
            }
        }
    }
    ops
}

/// The NC file's moves for the field arm, each cutting move longer than `max_seg` in pieces of at most `max_seg`:
/// the field arm refuses a chord whose swept window passes its cell cap, and `read_path` splits an oriented path the
/// same way. An XY arc splits into arcs on its own circle (the field arm sweeps an upright tool's XY arc on the true
/// circle), by `arc_chords`' own sweep law: sweep in (0, 2pi] in the arc's direction, radius linear in the sweep,
/// a zero sweep left as it is. An arc in another plane becomes its chords at `chord_tol` (the field arm cuts it on
/// its chords either way), each split. Rapids, and every move when `max_seg` is not finite, stay as they are.
fn split_long(ops: Vec<NcOp>, max_seg: f64, chord_tol: f64) -> Vec<NcOp> {
    if !(max_seg.is_finite() && max_seg > 0.0) {
        return ops;
    }
    ops.into_iter()
        .map(|(t, op, mv, lines)| {
            let (out, ls) = fit_pieces(mv, lines, max_seg, chord_tol);
            (t, op, out, ls)
        })
        .collect()
}

/// The longest piece of a cutting move whose added window stays within half of the field arm's per-move ceiling
/// (CamCraft `field_cut.rs` `MAX_CELLS_PER_MOVE`, 1 << 22 cells; #4179). The window a piece adds beyond the tool at
/// rest is at most the box of the tool's widest footprint `2 r` swept the piece's length along every axis, as tall
/// as the blank, less that box at rest; both are padded two cells a side, and half the ceiling is left for the band
/// and the rounding to cells. A fixed length is not enough: the work grows with the footprint, so a 127 mm disc
/// passes the ceiling in under 5 mm of plunge where an ordinary endmill takes a long pass. Never longer than
/// `max_seg`, never shorter than one cell.
fn footprint_seg(r: f64, b: [f64; 6], cell: f64, max_seg: f64) -> f64 {
    let budget = 0.5 * (1u64 << 22) as f64;
    let (w, h) = (2.0 * r.max(0.0) + 4.0 * cell, (b[5] - b[2]).max(0.0) + 4.0 * cell);
    let added = |l: f64| ((w + l) * (w + l) * (h + l) - w * w * h) / cell.powi(3);
    if added(max_seg) <= budget {
        return max_seg;
    }
    let (mut lo, mut hi) = (0.0f64, max_seg);
    for _ in 0..60 {
        let m = 0.5 * (lo + hi);
        if added(m) <= budget { lo = m } else { hi = m }
    }
    lo.max(cell)
}

/// A tool record's widest radius: half its `diameter`, or its widest profile band radius (fields 4 and 5).
fn widest_radius(rec: &Value) -> f64 {
    let bands = rec["profile_bands"].as_array().map_or(0.0, |bs| {
        bs.iter().filter_map(Value::as_array).flat_map(|b| b.iter().skip(4).filter_map(Value::as_f64)).fold(0.0, f64::max)
    });
    (rec["diameter"].as_f64().unwrap_or(0.0) / 2.0).max(bands)
}

/// Each cutting move of `mv` in pieces of at most `seg` (`split_move`), each piece keeping its move's NC line.
fn fit_pieces(mv: Vec<Move>, lines: Vec<usize>, seg: f64, chord_tol: f64) -> (Vec<Move>, Vec<usize>) {
    let (mut out, mut ls) = (Vec::with_capacity(mv.len()), Vec::with_capacity(lines.len()));
    for (m, ln) in mv.into_iter().zip(lines) {
        for piece in split_move(&m, seg, chord_tol) {
            out.push(piece);
            ls.push(ln);
        }
    }
    (out, ls)
}

fn split_move(m: &Move, max_seg: f64, chord_tol: f64) -> Vec<Move> {
    if m.kind == MoveKind::Rapid {
        return vec![*m];
    }
    let posed = |piece: Move| match m.axis {
        Some(ax) => piece.with_axis(ax),
        None => piece,
    };
    let line = |a: Point3, b: Point3| -> Vec<Move> {
        let len = ((b.x - a.x).powi(2) + (b.y - a.y).powi(2) + (b.z - a.z).powi(2)).sqrt();
        let n = ((len / max_seg).ceil() as usize).max(1);
        let lerp = |f: f64| Point3::new(a.x + (b.x - a.x) * f, a.y + (b.y - a.y) * f, a.z + (b.z - a.z) * f);
        (0..n)
            .map(|k| {
                let from = if k == 0 { a } else { lerp(k as f64 / n as f64) };
                let to = if k + 1 == n { b } else { lerp((k + 1) as f64 / n as f64) };
                posed(Move::new(m.kind, from, to, m.feed))
            })
            .collect()
    };
    match m.arc {
        None => line(m.from, m.to),
        Some(arc) if arc.plane.is_xy() => {
            let c = arc.center;
            let (ra, rb) = ((m.from.x - c.x).hypot(m.from.y - c.y), (m.to.x - c.x).hypot(m.to.y - c.y));
            let a0 = (m.from.y - c.y).atan2(m.from.x - c.x);
            let a1 = (m.to.y - c.y).atan2(m.to.x - c.x);
            let d = (if arc.ccw { a1 - a0 } else { a0 - a1 }).rem_euclid(std::f64::consts::TAU);
            if !(d.is_finite() && d > 0.0) || ra.max(rb) <= f64::EPSILON {
                return vec![*m];
            }
            let n = ((d * ra.max(rb) / max_seg).ceil() as usize).max(1);
            if n == 1 {
                return vec![*m];
            }
            let dir = if arc.ccw { 1.0 } else { -1.0 };
            let at = |k: usize| {
                if k == 0 {
                    return m.from;
                }
                if k == n {
                    return m.to;
                }
                let f = k as f64 / n as f64;
                let (th, r) = (a0 + dir * d * f, ra + (rb - ra) * f);
                Point3::new(c.x + r * th.cos(), c.y + r * th.sin(), m.from.z + (m.to.z - m.from.z) * f)
            };
            (0..n).map(|k| posed(Move::new(m.kind, at(k), at(k + 1), m.feed).with_arc(c, arc.ccw))).collect()
        }
        Some(_) => m.segments3(chord_tol).into_iter().flat_map(|(a, b)| line(a, b)).collect(),
    }
}

fn read_nc(path: &str) -> Vec<NcOp> {
    let src = std::fs::read_to_string(path).unwrap_or_else(|e| die(format!("cannot read {path}: {e}")));
    let mut ops: Vec<NcOp> = Vec::new();
    let (mut pos, mut have) = ([0.0f64; 3], false);
    let (mut tool, mut modal, mut plane) = (0i64, 0u8, 17u8);
    let mut op: Option<i64> = None;
    let mut feed = 1000.0;
    let mut ln = 0usize;
    let push = |tool: i64, op: Option<i64>, m: Move, ln: usize, ops: &mut Vec<NcOp>| match ops.last_mut() {
        Some((t, o, v, l)) if *t == tool && *o == op => { v.push(m); l.push(ln); }
        _ => ops.push((tool, op, vec![m], vec![ln])),
    };
    for raw in src.lines() {
        ln += 1;
        if let Some(i) = raw.find("JOURNEYMAN OPERATION ID") {
            op = raw[i + 23..].trim().trim_end_matches(')').trim().parse::<i64>().ok().or(op);
        }
        let line = match raw.find('(') { Some(i) => &raw[..i], None => raw }.trim();
        if line.is_empty() { continue; }
        if let Some((g, why)) = g_words(line).into_iter().find_map(|g| refused_word(g).map(|w| (g, w))) {
            let g = if g > 100 { format!("G{}.{}", g / 10, g % 10) } else { format!("G{g}") };
            die(format!("refused: {g} at NC line {ln}: {why}"));
        }
        if line.contains("M6") || line.starts_with('T') {
            if let Some(t) = word(line, 'T') { tool = t.round() as i64; }
        }
        for g in [17u8, 18, 19] {
            if line.split_whitespace().any(|w| w == format!("G{g}")) { plane = g; }
        }
        for w in line.split_whitespace() {
            match w { "G0" | "G00" => modal = 0, "G1" | "G01" => modal = 1, "G2" | "G02" => modal = 2, "G3" | "G03" => modal = 3, _ => {} }
        }
        if let Some(f) = word(line, 'F') { feed = f; }
        let (x, y, z) = (word(line, 'X'), word(line, 'Y'), word(line, 'Z'));
        if x.is_none() && y.is_none() && z.is_none() { continue; }
        let to = [x.unwrap_or(pos[0]), y.unwrap_or(pos[1]), z.unwrap_or(pos[2])];
        if !have { pos = to; have = true; continue; }
        let p3 = |p: [f64; 3]| Point3::new(p[0], p[1], p[2]);
        let cutting = tool != 0 && modal != 0;
        let kind = if !cutting { MoveKind::Rapid } else { MoveKind::Feed };
        let fd = if cutting { Some(feed) } else { None };
        if modal >= 2 {
            let (i, j, k) = (word(line, 'I').unwrap_or(0.0), word(line, 'J').unwrap_or(0.0), word(line, 'K').unwrap_or(0.0));
            let ccw = modal == 3;
            let full = (to[0] - pos[0]).abs() < 1e-9 && (to[1] - pos[1]).abs() < 1e-9 && (to[2] - pos[2]).abs() < 1e-9;
            if plane == 17 && !full {
                let c = Point2::new(pos[0] + i, pos[1] + j);
                push(tool, op, Move::new(kind, p3(pos), p3(to), fd).with_arc(c, ccw), ln, &mut ops);
            } else {
                let (pl, c) = match plane {
                    18 => ((2usize, 0usize, 1usize), [pos[2] + k, pos[0] + i]),
                    19 => ((1, 2, 0), [pos[1] + j, pos[2] + k]),
                    _ => ((0, 1, 2), [pos[0] + i, pos[1] + j]),
                };
                // G18 views from +Y: Z->X is CCW (RS-274), handled by the (z, x) pair.
                let mut prev = pos;
                for p in arc_points(pos, to, c, ccw, pl, 0.002) {
                    push(tool, op, Move::new(kind, p3(prev), p3(p), fd), ln, &mut ops);
                    prev = p;
                }
            }
        } else if to != pos {
            push(tool, op, Move::new(kind, p3(pos), p3(to), fd), ln, &mut ops);
        }
        pos = to;
    }
    ops
}

/// `--progressive`: each part copy's surface read toolpath by toolpath against the stock the group's earlier
/// toolpaths left (the column engine's stock: one material height per column). A copy is a set of surface samples
/// (point, outward normal, area, face index, setup frame mm). After each operation a sample is past the line when
/// the material `line` inside its surface is gone, and on the cut when the material `line` outside is gone while
/// the inside one stands. Each sample keeps the first operation that made it so; the state before the first
/// operation is kept apart (never counted to a toolpath).
struct PartCopy {
    key: String,
    s: Vec<[f32; 8]>,          // x y z nx ny nz area face (face as f32 bits)
    past: Vec<u32>,            // first evaluation index past the line (u32::MAX: never)
    on: Vec<u32>,              // first evaluation index on the cut
    unmeasured: Vec<bool>,     // the inside or outside point is in another X tile or off the stock's columns
    seen: Vec<bool>,           // the sample lies in some X tile (one outside the stock's X range is never read)
}

struct Progressive {
    line: f64,
    z0: f64,
    copies: Vec<PartCopy>,
    order: Vec<i64>,           // operation ids, program order
    bounds: [f64; 4],          // the whole stock's x0 x1 y0 y1: beyond them there is no material
    field: bool,               // the stock is the field arm (signed distance), not columns
}

const BEFORE: u32 = u32::MAX - 1;
const NEVER: u32 = u32::MAX;

impl Progressive {
    fn load(path: &str, z0: f64, op_ids: &[Option<i64>]) -> Self {
        let spec: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap_or_else(|e| die(format!("{path}: {e}"))))
            .unwrap_or_else(|e| die(format!("{path}: {e}")));
        let line = spec["line_mm"].as_f64().filter(|l| *l > 0.0).unwrap_or_else(|| die("progressive: line_mm".into()));
        let mut copies = Vec::new();
        for c in spec["copies"].as_array().unwrap_or_else(|| die("progressive: copies".into())) {
            let f = c["samples"].as_str().unwrap_or_else(|| die("progressive: samples".into()));
            let b = std::fs::read(f).unwrap_or_else(|e| die(format!("{f}: {e}")));
            if b.len() % 32 != 0 { die(format!("{f}: not 32-byte samples")); }
            let s: Vec<[f32; 8]> = b.chunks_exact(32).map(|r| {
                let mut a = [0f32; 8];
                for (k, v) in a.iter_mut().enumerate() { *v = f32::from_le_bytes(r[4 * k..4 * k + 4].try_into().unwrap()); }
                a
            }).collect();
            let n = s.len();
            copies.push(PartCopy { key: c["key"].as_str().unwrap_or("?").to_string(), s, past: vec![NEVER; n], on: vec![NEVER; n],
                               unmeasured: vec![false; n], seen: vec![false; n] });
        }
        let mut order = Vec::new();
        for id in op_ids.iter().flatten() { if !order.contains(id) { order.push(*id); } }
        Progressive { line, z0, copies, order, bounds: [f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY], field: false }
    }

    /// Read every sample whose point lies in this X tile against the tile's stock; `at` is the evaluation index.
    fn eval(&mut self, stock: &Stock, tx0: f64, tx1: f64, last_tile: bool, at: u32) {
        let (line, z0, [bx0, bx1, by0, by1]) = (self.line, self.z0, self.bounds);
        let in_tile = |x: f64| x >= tx0 && (x < tx1 || (last_tile && x <= tx1));
        let beyond = |r: [f64; 3]| r[0] < bx0 || r[0] > bx1 || r[1] < by0 || r[1] > by1;
        for c in &mut self.copies {
            for k in 0..c.s.len() {
                let s = c.s[k];
                if !in_tile(s[0] as f64) { continue; }
                c.seen[k] = true;
                if c.unmeasured[k] { continue; }
                let p = [s[0] as f64, s[1] as f64, s[2] as f64];
                let nrm = [s[3] as f64, s[4] as f64, s[5] as f64];
                let q = |sgn: f64| [p[0] + sgn * line * nrm[0], p[1] + sgn * line * nrm[1], p[2] + sgn * line * nrm[2]];
                let (qi, qo) = (q(-1.0), q(1.0));
                // a point in another X tile of the stock is not read here; one beyond the stock has no material
                if (!in_tile(qi[0]) && !beyond(qi)) || (!in_tile(qo[0]) && !beyond(qo)) { c.unmeasured[k] = true; continue; }
                // Gone: beyond the stock, below its bottom, or above the column's top (no top: off the grid,
                // unmeasured); on the field arm, outside the material (signed distance >= 0; NaN: unmeasured).
                let mut off = false;
                let mut gone = |r: [f64; 3]| -> bool {
                    if r[2] < z0 || beyond(r) { return true; }
                    if let Some(f) = stock.field() {
                        let d = f.distance(Point3::new(r[0], r[1], r[2]));
                        if d.is_nan() { off = true; return true; }
                        return d >= 0.0;
                    }
                    let t = stock.top(r[0], r[1]);
                    if t.is_nan() { off = true; return true; }
                    !(r[2] < t)
                };
                let (gi, go) = (gone(qi), gone(qo));
                if off { c.unmeasured[k] = true; continue; }
                if gi && c.past[k] == NEVER { c.past[k] = at; }
                if go && !gi && c.on[k] == NEVER { c.on[k] = at; }
            }
        }
    }

    /// Per copy, per operation in program order: surface newly on the cut and newly past the line (mm2), faces
    /// first entered, faces first cut to size (some of the face on the cut and none of it past the line, at the
    /// first operation where that holds), plus what stood before the first operation.
    fn report(&self) -> Value {
        let n = self.order.len() as u32;
        let mut copies = serde_json::Map::new();
        for c in &self.copies {
            let face = |k: usize| c.s[k][7].to_bits();
            let (mut on_a, mut past_a) = (vec![0.0f64; n as usize], vec![0.0f64; n as usize]);
            let (mut before_on, mut before_past, mut unmeasured_a, mut area) = (0.0, 0.0, 0.0, 0.0);
            let mut faces: BTreeMap<u32, (u32, u32)> = BTreeMap::new();   // face -> (first past, first on by a toolpath)
            for k in 0..c.s.len() {
                let a = c.s[k][6] as f64;
                area += a;
                if c.unmeasured[k] || !c.seen[k] { unmeasured_a += a; continue; }
                let e = faces.entry(face(k)).or_insert((NEVER, NEVER));
                // A face any of whose surface was past the line before the first toolpath stays BEFORE.
                match c.past[k] {
                    BEFORE => { before_past += a; e.0 = BEFORE; }
                    NEVER => {}
                    i => { past_a[i as usize] += a; if e.0 != BEFORE { e.0 = e.0.min(i); } }
                }
                match c.on[k] { BEFORE => before_on += a, NEVER => {}, i => { on_a[i as usize] += a; e.1 = e.1.min(i); } }
            }
            let (mut entered, mut to_size) = (vec![0u32; n as usize], vec![0u32; n as usize]);
            for (_, &(fp, fo)) in &faces {
                if fp < n { entered[fp as usize] += 1; }
                // cut to size at the first toolpath that brings some of it on the cut while none of it is past
                if fo < n && (fp == NEVER || (fp != BEFORE && fp > fo)) { to_size[fo as usize] += 1; }
            }
            let rows: Vec<Value> = (0..n as usize).map(|i| json!({"operation_id": self.order[i],
                "surface_newly_on_cut_mm2": on_a[i], "surface_newly_past_mm2": past_a[i],
                "faces_newly_entered": entered[i], "faces_first_cut_to_size": to_size[i]})).collect();
            copies.insert(c.key.clone(), json!({"per_toolpath": rows, "samples": c.s.len(), "faces": faces.len(),
                "surface_mm2": area, "unmeasured_mm2": unmeasured_a, "before_first_toolpath_on_cut_mm2": before_on,
                "before_first_toolpath_past_mm2": before_past}));
        }
        json!({"line_mm": self.line, "operations": self.order, "copies": copies,
               "stock": if self.field { "field" } else { "column" },
               "basis": "column stock (one material height per column; on the field arm: the signed-distance solid, material where the distance is negative) after each operation; a surface sample is past the line when the material line_mm inside it is gone, on the cut when the material line_mm outside is gone and the inside stands; areas are the samples' own; a face is entered at its first sample past the line, cut to size at the first operation that puts some of it on the cut while none of it is past; volume into a copy not measured"})
    }
}

/// oriented-path: --camotics cuts a project's oriented `path` (indexed / posed moves) on the field arm, --max-seg
/// pieces; field-blank-clip: the field arm's --out-stl is clipped to the blank; field-progressive: --progressive
/// counts on the field arm; check: --check reads the job through every refusal made before cutting (tool shapes,
/// posed moves, path, grid, cutting lengths), prints one JSON line and exits 0 without cutting, so a caller asks
/// this build whether it will cut a job instead of keeping its own copy of the rules.
const CAPABILITIES: [&str; 5] = ["oriented-path", "field-blank-clip", "field-progressive", "check", "undercut"];

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut opt: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut i = 0;
    while i < args.len() {
        let k = args[i].trim_start_matches("--").to_string();
        let n = match k.as_str() { "tool" => 3, "stock" => 6, "check" | "capabilities" => 0, _ => 1 };
        let mut v = Vec::new();
        for j in 0..n {
            if let Some(a) = args.get(i + 1 + j) {
                if j > 0 && a.starts_with("--") { break; }
                v.push(a.clone());
            }
        }
        i += 1 + v.len();
        opt.insert(k, v);
    }
    let get = |k: &str| opt.get(k).and_then(|v| v.first()).cloned();
    let num = |s: &str| s.parse::<f64>().unwrap_or_else(|_| die(format!("not a number: {s}")));
    if opt.contains_key("capabilities") {
        // What this build can do, for the build record (journeyman/record.py) and the lane's engine choice.
        println!("{}", json!({"capabilities": CAPABILITIES}));
        return;
    }
    let backend = match get("backend").as_deref() {
        None | Some("column") => Backend::Column,
        Some("field") => Backend::Field { band: FIELD_BAND },
        Some(o) => die(format!("unknown backend {o}")),
    };
    let stl_k = get("stl-scale").map(|s| num(&s)).unwrap_or(1.0);
    let t0 = Instant::now();
    // Per op: the CAMotics tool number and its cutting length (the project's `length`, which our lane writes from
    // the tool's flute height); None where the project's length is not a flute (a conical record's is its cone).
    let mut cut_lens: Vec<(i64, Option<f64>)> = Vec::new();
    let mut profiled: Vec<i64> = Vec::new();
    // Tools whose cutting pieces are shorter than --max-seg, sized from their footprint (footprint_seg): (tool, mm).
    let mut fitted: Vec<(i64, f64)> = Vec::new();
    // Per op: each move's 1-based NC line (empty for rows input), so a reported move names its program line.
    let mut op_lines: Vec<Vec<usize>> = Vec::new();
    // Per op: its operation id (our post's comment; None for rows input) and whether it is the first atom of its
    // run (the atom that carries the shank check).
    let mut op_ids: Vec<Option<i64>> = Vec::new();
    let mut first_atom: Vec<bool> = Vec::new();
    // Per op: the undercut cutter and neck length it is cut with (field arm only), None for every other tool.
    let mut cutters: Vec<Option<(Undercut, f64)>> = Vec::new();
    let (bounds, cell, ops): ([f64; 6], f64, Vec<(ToolShape, Vec<Move>)>) = if let Some(p) = get("camotics") {
        let proj: Value = serde_json::from_str(&std::fs::read_to_string(&p).unwrap_or_else(|e| die(format!("{p}: {e}"))))
            .unwrap_or_else(|e| die(format!("{p}: {e}")));
        if proj["units"].as_str() != Some("metric") { die("only metric projects".into()); }
        let w = &proj["workpiece"]["bounds"];
        let f = |a: &str, k: usize| w[a][k].as_f64().unwrap_or_else(|| die("workpiece bounds".into()));
        let b = [f("min", 0), f("min", 1), f("min", 2), f("max", 0), f("max", 1), f("max", 2)];
        let cell = get("cell").map(|s| num(&s)).or(proj["resolution"].as_f64()).unwrap_or(0.254);
        // A project with its own oriented path (indexed / posed jobs) is cut from that path; else from its NC file.
        let max_seg = get("max-seg").map(|s| num(&s)).unwrap_or(f64::INFINITY);
        let source = match proj["path"].as_array().filter(|p| !p.is_empty()) {
            Some(path) => read_path(path, max_seg),
            // The field arm cuts an NC file in pieces of at most --max-seg too (an undercut job, upright, is the
            // NC file on the field arm); the column arm is given no --max-seg and reads every move whole.
            None => split_long(
                read_nc(proj["files"][0].as_str().unwrap_or_else(|| die("no NC file".into()))),
                max_seg,
                cell * 0.25,
            ),
        };
        let mut ops = Vec::new();
        for (t, opid, mv, lines) in source {
            let rec = &proj["tools"][t.to_string()];
            // The field arm's pieces sized from this tool's footprint where --max-seg alone leaves a piece's window
            // past the ceiling (#4179); every other tool keeps its --max-seg pieces as they are.
            let seg = if max_seg.is_finite() { footprint_seg(widest_radius(rec), b, cell, max_seg) } else { max_seg };
            let (mv, lines) = if seg < max_seg {
                if !fitted.iter().any(|(ft, _)| *ft == t) { fitted.push((t, seg)); }
                fit_pieces(mv, lines, seg, cell * 0.25)
            } else {
                (mv, lines)
            };
            let len = rec["length"].as_f64().filter(|l| *l > 0.0 && rec["shape"].as_str() != Some("conical"));
            match undercut_of(rec) {
                Some(Err(e)) => die(format!("tool {t}: {e}")),
                Some(Ok(u)) => {
                    if !matches!(backend, Backend::Field { .. }) {
                        die(format!("tool {t}: an undercut cutter (head wider than its neck) is cut on the field engine only (--backend field); the column engine cannot keep the roof over it"));
                    }
                    if get("shank").is_some() {
                        die(format!("tool {t}: --shank with an undercut cutter is not built (its neck is its shank)"));
                    }
                    if mv.iter().any(|m| m.axis.is_some()) {
                        // `simulate_undercut` cuts upright only; said here so --check names it before any cut.
                        die(format!("tool {t}: an undercut cutter on posed moves is not cut (CamCraft's undercut cut is upright only)"));
                    }
                    // The head's tip radius names the op; the strike check is column-only.
                    cut_lens.push((t, None));
                    op_lines.push(lines);
                    op_ids.push(opid);
                    first_atom.push(true);
                    cutters.push(Some(u));
                    ops.push((ToolShape { radius: u.0.r, ball: false, cone: None, corner: None }, mv));
                    continue;
                }
                None => {}
            }
            match profile_atoms(rec) {
                Some(Err(e)) => die(format!("tool {t}: {e}")),
                Some(Ok(atoms)) => {
                    if atoms.iter().any(|(_, d)| *d != [0.0; 3]) && mv.iter().any(|m| m.axis.is_some()) {
                        die(format!("tool {t}: a stacked profile is lifted along +Z; posed moves would need it along their own axis"));
                    }
                    if !profiled.contains(&t) { profiled.push(t); }
                    // The first atom carries the shank check (its own tip); the rest are the same tool's form.
                    for (k, (ts, d)) in atoms.into_iter().enumerate() {
                        cut_lens.push((t, if k == 0 { len } else { None }));
                        op_lines.push(lines.clone());
                        op_ids.push(opid);
                        first_atom.push(k == 0);
                        cutters.push(None);
                        ops.push((ts, if d == [0.0; 3] { mv.clone() } else { lifted(&mv, d) }));
                    }
                    continue;
                }
                None => {}
            }
            match camotics_tool(rec) {
                Some(ts) => {
                    cut_lens.push((t, len));
                    op_lines.push(lines);
                    op_ids.push(opid);
                    first_atom.push(true);
                    cutters.push(None);
                    ops.push((ts, mv));
                }
                None => {
                    if mv.iter().any(|m| m.kind != MoveKind::Rapid) && t != 0 {
                        die(format!("tool {t} has no usable shape"));
                    }
                }
            }
        }
        (b, cell, ops)
    } else if let Some(p) = get("rows") {
        let k = get("scale").map(|s| num(&s)).unwrap_or(1.0);
        let tv = opt.get("tool").cloned().unwrap_or_else(|| die("--tool needed".into()));
        let r = num(&tv[1]) * k / 2.0;
        let ts = match tv[0].as_str() {
            "ball" => ToolShape { radius: r, ball: true, cone: None, corner: None },
            "bull" => ToolShape { radius: r, ball: false, cone: None, corner: Some(num(&tv[2]) * k) },
            _ => ToolShape { radius: r, ball: false, cone: None, corner: None },
        };
        let sv = opt.get("stock").cloned().unwrap_or_else(|| die("--stock needed".into()));
        let b: Vec<f64> = sv.iter().map(|s| num(s) * k).collect();
        let cell = get("cell").map(|s| num(&s)).unwrap_or(0.254);
        let max_seg = get("max-seg").map(|s| num(&s)).unwrap_or(f64::INFINITY);
        let src = std::fs::read_to_string(&p).unwrap_or_else(|e| die(format!("{p}: {e}")));
        let mut mv = Vec::new();
        let mut prev: Option<Point3> = None;
        for line in src.lines() {
            let v: Vec<f64> = line.split_whitespace().filter_map(|w| w.parse().ok()).collect();
            if v.len() < 7 { continue; }
            let p = Point3::new(v[0] * k, v[1] * k, v[2] * k);
            if let Some(a) = prev {
                if (a.x - p.x).abs() + (a.y - p.y).abs() + (a.z - p.z).abs() > 1e-9 {
                    let kind = if v[6] > 0.0 { MoveKind::Feed } else { MoveKind::Rapid };
                    let fd = if v[6] > 0.0 { Some(v[6] * k) } else { None };
                    let ax = [v[3], v[4], v[5]];
                    let upright = ax[0].abs() < 1e-12 && ax[1].abs() < 1e-12 && ax[2] > 0.0;
                    // --max-seg: the field arm refuses a chord whose window passes 4M cells; split long cuts.
                    let len = ((p.x - a.x).powi(2) + (p.y - a.y).powi(2) + (p.z - a.z).powi(2)).sqrt();
                    let n = if kind == MoveKind::Rapid { 1 } else { ((len / max_seg).ceil() as usize).max(1) };
                    for s in 0..n {
                        let f0 = s as f64 / n as f64;
                        let f1 = (s + 1) as f64 / n as f64;
                        let lerp = |f: f64| Point3::new(a.x + (p.x - a.x) * f, a.y + (p.y - a.y) * f, a.z + (p.z - a.z) * f);
                        let mut m = Move::new(kind, lerp(f0), if s + 1 == n { p } else { lerp(f1) }, fd);
                        if !upright { m = m.with_axis(ax); }
                        mv.push(m);
                    }
                }
            }
            prev = Some(p);
        }
        cutters.push(None);
        ([b[0], b[1], b[2], b[3], b[4], b[5]], cell, vec![(ts, mv)])
    } else {
        die("need --camotics or --rows".into())
    };
    let read_s = t0.elapsed().as_secs_f64();
    let [x0, y0, z0, x1, y1, z1] = bounds;
    let moves: usize = ops.iter().map(|o| o.1.len()).sum();
    let feeds: usize = ops.iter().map(|o| o.1.iter().filter(|m| m.kind != MoveKind::Rapid).count()).sum();
    let posed: usize = ops.iter().map(|o| o.1.iter().filter(|m| m.axis.is_some()).count()).sum();
    let (nx, ny) = grid(bounds, cell);
    if ny > 4000 { die(format!("{ny} rows of cells: tile in Y not built")); }
    // stock_sim caps a grid at 4096 cells per axis; a wider stock is cut in X tiles (every column is
    // independent in the height field, and each tile gets the whole program).
    let ntx = nx.div_ceil(4000).max(1);
    let per = nx.div_ceil(ntx);
    let sim_ops: Vec<SimOp> = ops
        .iter()
        .map(|(t, m)| SimOp { moves: m, radius: t.radius, ball: t.ball, cone: t.cone, corner: t.corner })
        .collect();
    let mut tops = vec![f64::NAN; nx * ny];
    let (mut sim_s, mut tops_s) = (0.0, 0.0);
    let mut sim: Result<(), String> = Ok(());
    let mut stocks: Vec<Stock> = Vec::new();
    // --cutting-length: `project` (each tool's project length), `T=mm,T=mm` (per tool number; a tool not named is
    // not checked), or one length in mm for every tool.
    let per_tool: BTreeMap<i64, f64> = get("cutting-length").filter(|s| s.contains('=')).map(|s| s.split(',').map(|kv| {
        let (k, v) = kv.split_once('=').unwrap_or_else(|| die(format!("cutting length {kv}: want T=mm")));
        (k.trim().parse::<i64>().unwrap_or_else(|_| die(format!("tool number {k}"))), num(v.trim()))
    }).collect()).unwrap_or_default();
    let strike_len: Option<Option<f64>> = get("cutting-length").map(|s| if s == "project" || s.contains('=') { None } else { Some(num(&s)) });
    if opt.contains_key("check") {
        // Every refusal of the job's content above has had its chance; below this the cut starts (a --progressive
        // record is read below, and the lane never passes one to a check).
        println!("{}", json!({"check": "ok", "ops": ops.len(), "moves": moves, "feeds": feeds, "posed": posed,
                               "cells": [nx, ny], "read_s": read_s}));
        return;
    }
    if !per_tool.is_empty() {
        // Every run of a named tool is checked on its first atom (a profile tool's other atoms are its form).
        for (k, c) in cut_lens.iter_mut().enumerate() {
            c.1 = if first_atom.get(k).copied().unwrap_or(true) { per_tool.get(&c.0).copied() } else { None };
        }
    }
    // tool number -> (cutting length, strike moves, worst excess mm, first (op, move), the moves seen across X tiles)
    let mut strikes: BTreeMap<i64, (f64, usize, f64, (usize, usize), std::collections::BTreeSet<(usize, usize)>)> = BTreeMap::new();
    let mut prog = get("progressive").map(|p| Progressive { bounds: [x0, x1, y0, y1], field: matches!(backend, Backend::Field { .. }), ..Progressive::load(&p, z0, &op_ids) });
    for tx in 0..ntx {
        let (i0, i1) = (tx * per, ((tx + 1) * per).min(nx));
        let (tx0, tx1) = (x0 + i0 as f64 * cell, x0 + i1 as f64 * cell);
        let t1 = Instant::now();
        let mut stock = Stock::block(backend, tx0, y0, tx1, y1, z1, cell).unwrap_or_else(|e| die(e.to_string()));
        let shank = get("shank").map(|s| num(&s));
        let any_undercut = cutters.iter().any(Option::is_some);
        match (&mut stock, shank) {
            // An undercut cutter (field arm only; the column arm refused it above): op by op, each undercut op by
            // CamCraft's `simulate_undercut` (head and neck), every other op as `Stock::simulate` cuts it; with
            // --progressive each copy is read after the last atom of every operation, as on the field arm below.
            (Stock::Field(_), _) if any_undercut => {
                let last_tile = tx + 1 == ntx;
                if let Some(p) = prog.as_mut() { p.eval(&stock, tx0, tx1, last_tile, BEFORE); }
                for oi in 0..ops.len() {
                    let done = match &cutters[oi] {
                        Some((u, neck_len)) => stock.simulate_undercut(&ops[oi].1, u, *neck_len),
                        None => stock.simulate(&sim_ops[oi..oi + 1]),
                    };
                    if let Err(e) = done { sim = Err(e.to_string()); break; }
                    if let (Some(p), Some(id)) = (prog.as_mut(), op_ids.get(oi).copied().flatten())
                        && (oi + 1 == ops.len() || op_ids.get(oi + 1).copied().flatten() != Some(id))
                    {
                        let at = p.order.iter().position(|x| *x == id).unwrap_or(0) as u32;
                        p.eval(&stock, tx0, tx1, last_tile, at);
                    }
                }
            }
            // --shank: the field arm cuts each tool with its real length above the tip (a finite
            // solid), not the world-diagonal flank `Stock::simulate` gives it; a tilted tool's
            // window then stays payable.
            (Stock::Field(f), Some(len)) => {
                let tol = (f.cell() * 0.25).max(1e-9);
                for (t, m) in &ops {
                    let tool = if t.ball {
                        SdfTool::Shanked { r: t.radius, shank: len }
                    } else if let Some(c) = t.corner {
                        SdfTool::BullNose { r: t.radius, corner: c, flank: len.max(c) }
                    } else if let Some(cot) = t.cone {
                        SdfTool::Drill { r: t.radius, cot, flank: len.max(t.radius * cot) }
                    } else {
                        SdfTool::Flat { r: t.radius, flank: len }
                    };
                    for chunk in m.chunks(4096) {
                        if let Err(e) = f.subtract_batch(chunk, &tool, tol) { sim = Err(e.to_string()); break; }
                    }
                }
            }
            // --cutting-length project|<mm>: the column atoms are endless upward (material above the flutes is cut
            // as if the shank were flute). Cut exactly that, and before each cutting move read the stock top at the
            // tip centre and 8 points on 0.9 of the radius, at the move's start, middle and end: material standing
            // more than one cell above tip + cutting length there is a shank strike, recorded per tool. A lower
            // bound (sampled points, not the whole swept disc); never a lid left in the stock.
            // --progressive (alone or with the strike check): the same cut op by op, each copy read after the last
            // atom of every operation.
            (Stock::Column(_), _) if strike_len.is_some() || prog.is_some() => {
                let fixed = strike_len.flatten();
                let last_tile = tx + 1 == ntx;
                if let Some(p) = prog.as_mut() { p.eval(&stock, tx0, tx1, last_tile, BEFORE); }
                'ops: for (oi, (t, m)) in ops.iter().enumerate() {
                    let (tn, own) = cut_lens.get(oi).copied().unwrap_or((-1, None));
                    let len = if strike_len.is_some() { fixed.or(own) } else { None };
                    if strike_len.is_none() {
                        if let Err(e) = stock.simulate(&sim_ops[oi..oi + 1]) { sim = Err(e.to_string()); break 'ops; }
                    }
                    for (k, mv) in m.iter().enumerate().filter(|_| strike_len.is_some()) {
                        if let (Some(len), true) = (len, mv.kind != MoveKind::Rapid) {
                            let mut worst = 0.0f64;
                            for f in [0.0, 0.5, 1.0] {
                                let c = [mv.from.x + (mv.to.x - mv.from.x) * f, mv.from.y + (mv.to.y - mv.from.y) * f,
                                         mv.from.z + (mv.to.z - mv.from.z) * f];
                                for s in 0..9 {
                                    let (dx, dy) = if s == 0 { (0.0, 0.0) } else {
                                        let a = std::f64::consts::TAU * (s - 1) as f64 / 8.0;
                                        (0.9 * t.radius * a.cos(), 0.9 * t.radius * a.sin())
                                    };
                                    let top = stock.top(c[0] + dx, c[1] + dy);
                                    if top.is_finite() { worst = worst.max(top - (c[2] + len)); }
                                }
                            }
                            if worst > cell {
                                let e = strikes.entry(tn).or_insert((len, 0usize, 0.0f64, (oi, k), std::collections::BTreeSet::new()));
                                if e.4.insert((oi, k)) { e.1 += 1; }
                                e.2 = e.2.max(worst);
                            }
                        }
                        let one = [SimOp { moves: std::slice::from_ref(mv), radius: t.radius, ball: t.ball, cone: t.cone, corner: t.corner }];
                        if let Err(e) = stock.simulate(&one) { sim = Err(e.to_string()); break 'ops; }
                    }
                    // The last atom of an operation: read every copy against the stock it leaves.
                    if let (Some(p), Some(id)) = (prog.as_mut(), op_ids.get(oi).copied().flatten()) {
                        if oi + 1 == ops.len() || op_ids.get(oi + 1).copied().flatten() != Some(id) {
                            let at = p.order.iter().position(|x| *x == id).unwrap_or(0) as u32;
                            p.eval(&stock, tx0, tx1, last_tile, at);
                        }
                    }
                }
            }
            // --progressive on the field arm: the same cut op by op, each copy read against the field's material
            // (signed distance) after the last atom of every operation.
            (Stock::Field(_), _) if prog.is_some() => {
                let last_tile = tx + 1 == ntx;
                if let Some(p) = prog.as_mut() { p.eval(&stock, tx0, tx1, last_tile, BEFORE); }
                for oi in 0..ops.len() {
                    if let Err(e) = stock.simulate(&sim_ops[oi..oi + 1]) { sim = Err(e.to_string()); break; }
                    if let (Some(p), Some(id)) = (prog.as_mut(), op_ids.get(oi).copied().flatten()) {
                        if oi + 1 == ops.len() || op_ids.get(oi + 1).copied().flatten() != Some(id) {
                            let at = p.order.iter().position(|x| *x == id).unwrap_or(0) as u32;
                            p.eval(&stock, tx0, tx1, last_tile, at);
                        }
                    }
                }
            }
            _ => {
                if let Err(e) = stock.simulate(&sim_ops) { sim = Err(e.to_string()); }
            }
        }
        sim_s += t1.elapsed().as_secs_f64();
        let t2 = Instant::now();
        for iy in 0..ny {
            for ix in i0..i1 {
                let (cx, cy) = (x0 + (ix as f64 + 0.5) * cell, y0 + (iy as f64 + 0.5) * cell);
                tops[iy * nx + ix] = stock.top(cx, cy);
            }
        }
        tops_s += t2.elapsed().as_secs_f64();
        stocks.push(stock);
    }
    let mut tool_names: Vec<String> = ops
        .iter()
        .map(|(t, _)| format!("r{:.4} ball{} cone{:?} corner{:?}", t.radius, t.ball, t.cone, t.corner))
        .collect();
    tool_names.sort();
    tool_names.dedup();
    let mut out = json!({
        "backend": format!("{backend:?}"), "cell_mm": cell, "bounds": bounds, "ops": ops.len(),
        "moves": moves, "cutting_moves": feeds, "posed_moves": posed, "read_s": read_s, "simulate_s": sim_s,
        "tools": tool_names, "x_tiles": ntx,
    });
    if let Err(e) = sim {
        out["error"] = json!(e);
        println!("{out}");
        std::process::exit(3);
    }
    let a2 = cell * cell;
    let mut removed = 0.0;
    let mut through = 0usize;
    for &t in &tops {
        if t.is_finite() {
            if t < z1 { removed += (z1 - t.max(z0)) * a2; }
            if t <= z0 { through += 1; }
        } else {
            removed += (z1 - z0) * a2;
            through += 1;
        }
    }
    out["tops_s"] = json!(tops_s);
    out["grid"] = json!([nx, ny]);
    if let Some(p) = get("out-closed-stl") {
        let m: Option<Vec<f64>> = opt.get("matrix").map(|v| v[0].split(',').map(|s| num(s.trim())).collect());
        let t6 = Instant::now();
        out["closed_mesh"] = write_skyline(&p, &tops, nx, ny, bounds, cell, m.as_deref());
        out["closed_mesh"]["seconds"] = json!(t6.elapsed().as_secs_f64());
    }
    if let Some(p) = get("move-lines") {
        let per: Vec<Value> = op_lines.iter().enumerate()
            .map(|(oi, l)| json!({"op": oi, "tool": cut_lens.get(oi).map(|c| c.0), "nc_lines": l})).collect();
        std::fs::write(&p, json!({"basis": "per op, in cut order: the 1-based NC line of each move (an arc chorded into several moves repeats its line)", "ops": per}).to_string())
            .unwrap_or_else(|e| die(format!("{p}: {e}")));
        out["move_lines"] = json!(p);
    }
    if strike_len.is_some() {
        let rows: Vec<Value> = strikes.iter().map(|(t, (len, n, w, first, _))| json!({
            "tool": t, "cutting_length_mm": len, "strike_moves": n, "worst_above_flutes_mm": w,
            "first_op": first.0, "first_move": first.1,
            "first_nc_line": op_lines.get(first.0).and_then(|l| l.get(first.1))})).collect();
        let checked: std::collections::BTreeSet<i64> = cut_lens.iter().filter(|c| c.1.is_some()).map(|c| c.0).collect();
        let mut unchecked: Vec<i64> = cut_lens.iter().map(|c| c.0).filter(|t| !checked.contains(t)).collect();
        unchecked.dedup();
        out["shank_strike"] = json!({
            "basis": "stock top at the tip centre and 8 points on 0.9 radius, at each cutting move's start, middle and end, before the move; material more than one cell above tip + cutting length is a strike; a lower bound",
            "cutting_length": get("cutting-length"), "tools_struck": rows, "tools_not_checked": unchecked,
            "stock": "the column engine cuts above the flutes as if the shank were flute: no lid is left"});
    }
    if !profiled.is_empty() {
        out["profile_tools"] = json!({"tools": profiled, "rim_copies": PHI,
            "basis": "profile bands as a flat disc per band plus its cone swept on the disc rim (inner approximation within r0 (1 - cos(pi / rim_copies)) radially)"});
    }
    if !fitted.is_empty() {
        out["fitted_pieces"] = json!({"tools": fitted.iter().map(|(t, l)| json!({"tool": t, "piece_mm": l})).collect::<Vec<_>>(),
            "basis": "pieces shorter than --max-seg so each piece's added window stays within half of the field ceiling (1 << 22 cells), the window bounded by the tool's widest footprint swept along every axis and as tall as the blank (footprint_seg)"});
    }
    if let Some(p) = &prog { out["progressive"] = p.report(); }
    out["removed_mm3"] = json!(removed);
    out["remaining_mm3"] = json!((x1 - x0) * (y1 - y0) * (z1 - z0) - removed);
    out["through_columns"] = json!(through);
    if let Some(r) = get("ref-stl") {
        let t3 = Instant::now();
        let tris = read_stl(&r, stl_k);
        // Nudged off the lattice by microns: our cell centres can fall exactly on the edges of a mesh made on
        // the same 0.254 grid, where the facet test admits neither neighbour (a false "air" column).
        let rt = part_surface(&tris, x0 + 1.37e-3 * cell, y0 + 2.11e-3 * cell, cell, nx, ny);
        let (mut n, mut both_air, mut air_mismatch) = (0usize, 0usize, 0usize);
        let mut d: Vec<f64> = Vec::with_capacity(nx * ny);
        let mut vol_ref = 0.0;
        for k in 0..nx * ny {
            // Only columns whose centre lies inside the box (the ceil lattice overshoots the far edges).
            let (cx, cy) = (x0 + ((k % nx) as f64 + 0.5) * cell, y0 + ((k / nx) as f64 + 0.5) * cell);
            if cx > x1 || cy > y1 { continue; }
            let ours = if tops[k].is_finite() && tops[k] > z0 + 1e-9 { Some(tops[k].min(z1)) } else { None };
            let theirs = if rt[k].is_finite() && rt[k] > z0 + 1e-9 { Some(rt[k].min(z1)) } else { None };
            if let Some(t) = theirs { vol_ref += (t - z0) * a2; }
            match (ours, theirs) {
                (Some(a), Some(b)) => { n += 1; d.push(a - b); }
                (None, None) => both_air += 1,
                _ => {
                    air_mismatch += 1;
                    if std::env::var_os("JJ_DEBUG").is_some() && air_mismatch % 50000 == 1 {
                        eprintln!("air mismatch at ({cx:.3}, {cy:.3}): ours {} ref {}", tops[k], rt[k]);
                    }
                }
            }
        }
        let mut ad: Vec<f64> = d.iter().map(|v| v.abs()).collect();
        ad.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let q = |p: f64| if ad.is_empty() { f64::NAN } else { ad[((ad.len() - 1) as f64 * p) as usize] };
        let within = |t: f64| ad.iter().filter(|v| **v <= t).count() as f64 / ad.len().max(1) as f64;
        let ours_vol: f64 = tops.iter().map(|t| if t.is_finite() && *t > z0 { (t.min(z1) - z0) * a2 } else { 0.0 }).sum();
        out["vs_ref"] = json!({
            "ref_facets": tris.len(), "columns_both_material": n, "columns_both_air": both_air,
            "columns_air_mismatch": air_mismatch, "mean_signed_mm": d.iter().sum::<f64>() / d.len().max(1) as f64,
            "abs_p50_mm": q(0.5), "abs_p99_mm": q(0.99), "abs_max_mm": q(1.0),
            "within_0.01mm": within(0.01), "within_0.05mm": within(0.05), "within_cell": within(cell),
            "ref_column_volume_mm3": vol_ref, "our_column_volume_mm3": ours_vol,
            "seconds": t3.elapsed().as_secs_f64(),
        });
    }
    let tol = get("tol").map(|s| num(&s)).unwrap_or(0.0254);
    let deviate_one = |path: &str| -> serde_json::Value {
        let t4 = Instant::now();
        let part = read_stl(path, stl_k);
        let dvs: Result<Vec<_>, _> = stocks.iter().map(|st| st.deviate(&part, tol)).collect();
        match dvs.map(|v| v.into_iter().reduce(|mut a, b| { a.rest_cells += b.rest_cells; a.gouge_cells += b.gouge_cells; a.rest_volume += b.rest_volume; a.gouge_volume += b.gouge_volume; a.max_rest = a.max_rest.max(b.max_rest); a.max_gouge = a.max_gouge.max(b.max_gouge); a }).unwrap()) {
            Ok(dv) => json!({
                "tol_mm": tol, "part_facets": part.len(), "rest_cells": dv.rest_cells, "gouge_cells": dv.gouge_cells,
                "rest_mm3": dv.rest_volume, "gouge_mm3": dv.gouge_volume, "max_rest_mm": dv.max_rest,
                "max_gouge_mm": dv.max_gouge, "clean": dv.is_clean(), "seconds": t4.elapsed().as_secs_f64(),
            }),
            Err(e) => json!({"error": e.to_string()}),
        }
    };
    if let Some(p) = get("part-stl") {
        out["vs_part"] = deviate_one(&p);
    }
    // Several parts against the one cut stock: {"parts": [{"key": k, "stl": path}, ...]} -> vs_parts {k: ...}.
    if let Some(p) = get("parts") {
        let spec: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(&p).unwrap_or_else(|e| die(format!("cannot read {p}: {e}"))),
        )
        .unwrap_or_else(|e| die(format!("{p}: {e}")));
        let mut by_key = serde_json::Map::new();
        for part in spec["parts"].as_array().unwrap_or_else(|| die(format!("{p}: no parts list"))) {
            let (Some(k), Some(s)) = (part["key"].as_str(), part["stl"].as_str()) else {
                die(format!("{p}: each part needs key and stl"))
            };
            by_key.insert(k.to_string(), deviate_one(s));
        }
        out["vs_parts"] = serde_json::Value::Object(by_key);
    }
    if let Some(p) = get("out-stl") {
        let t5 = Instant::now();
        match stocks[0].field().filter(|_| stocks.len() == 1) {
            // The field block runs ten spans below the top (the stock is open below on both arms), so the closed
            // mesh is always clipped to the blank; --out-box narrows it further.
            Some(f) => match {
                let mut v = vec![x0, y0, z0, x1, y1, z1];
                if let Some(s) = get("out-box") {
                    let b: Vec<f64> = s.split(',').map(num).collect();
                    if b.len() != 6 {
                        die(format!("--out-box wants 6 numbers xmin,ymin,zmin,xmax,ymax,zmax, not {s}"));
                    }
                    for k in 0..3 { v[k] = v[k].max(b[k]); v[k + 3] = v[k + 3].min(b[k + 3]); }
                    if (0..3).any(|k| v[k] >= v[k + 3]) { die(format!("--out-box {s} does not meet the blank")); }
                }
                let clip = Aabb { min: Point3::new(v[0], v[1], v[2]), max: Point3::new(v[3], v[4], v[5]) };
                out["mesh_box_mm"] = json!(v);
                iso::extract_clipped_streamed(f, f.cell(), clip)
            } {
                Ok(tris) => match write_stock_stl(&p, &tris) {
                    Ok((written, dropped)) => {
                        out["mesh"] = json!({"facets": tris.len(), "open_edges": iso::open_edges(&tris), "unpaired_edges": iso::unpaired_edges(&tris),
                            "stl_facets": written, "stl_dropped_at_float32": dropped, "seconds": t5.elapsed().as_secs_f64()});
                    }
                    Err(e) => out["mesh"] = json!({"error": e}),
                },
                Err(e) => out["mesh"] = json!({"error": e.to_string()}),
            },
            None => out["mesh"] = json!({"error": "column arm has no closed mesh export; use --backend field"}),
        }
    }
    out["total_s"] = json!(t0.elapsed().as_secs_f64());
    println!("{out}");
}

#[cfg(test)]
mod progressive_tests {
    use super::*;

    fn pass(stock: &mut Stock, xs: &[f64], z: f64) {
        let moves: Vec<Move> = xs.iter().map(|&x| Move::new(MoveKind::Feed, Point3::new(x, -3.0, z), Point3::new(x, 23.0, z), Some(500.0))).collect();
        stock.simulate(&[SimOp { moves: &moves, radius: 2.0, ball: false, cone: None, corner: None }]).unwrap();
    }

    /// A block 20 x 20 x 10 mm; the part's top face at z 5 (face 1, 54 samples of 1 mm2) and a wall at x 15 facing +x
    /// (face 2, 27 samples). Operation 10 faces to z 5, 20 cuts the wall to z 2, 30 dips to z 4 over x 5-10.
    #[test]
    fn three_operations_read_in_order() {
        three_operations_on(Backend::Column);
    }

    /// The field arm reads the same count from its signed-distance solid on the same upright cut.
    #[test]
    fn three_operations_read_in_order_on_the_field_arm() {
        three_operations_on(Backend::Field { band: FIELD_BAND });
    }

    fn three_operations_on(backend: Backend) {
        let mut s = Vec::new();
        for x in [6.0, 7.0, 8.0, 12.0, 13.0, 14.0] { for y in 6..15 { s.push([x as f32, y as f32, 5.0, 0.0, 0.0, 1.0, 1.0, f32::from_bits(1)]); } }
        for z in [2.5f32, 3.5, 4.5] { for y in 6..15 { s.push([15.0, y as f32, z, 1.0, 0.0, 0.0, 1.0, f32::from_bits(2)]); } }
        let n = s.len();
        let field = matches!(backend, Backend::Field { .. });
        let mut p = Progressive { line: 0.3, z0: 0.0, order: vec![10, 20, 30], bounds: [0.0, 20.0, 0.0, 20.0], field,
            copies: vec![PartCopy { key: "a".into(), s, past: vec![NEVER; n], on: vec![NEVER; n], unmeasured: vec![false; n],
                                    seen: vec![false; n] }] };
        let mut stock = Stock::block(backend, 0.0, 0.0, 20.0, 20.0, 10.0, 0.1).unwrap();
        p.eval(&stock, 0.0, 20.0, true, BEFORE);
        pass(&mut stock, &std::array::from_fn::<f64, 12, _>(|k| 2.0 * k as f64 - 1.0), 5.0); // -1 to 21 mm, every 2 mm
        p.eval(&stock, 0.0, 20.0, true, 0);
        pass(&mut stock, &[17.0, 19.0, 21.0], 2.0);
        p.eval(&stock, 0.0, 20.0, true, 1);
        pass(&mut stock, &[7.0, 8.0], 4.0);
        p.eval(&stock, 0.0, 20.0, true, 2);
        let r = p.report();
        let rows = &r["copies"]["a"]["per_toolpath"];
        let f = |i: usize, k: &str| rows[i][k].as_f64().unwrap();
        assert_eq!((f(0, "surface_newly_on_cut_mm2"), f(1, "surface_newly_on_cut_mm2"), f(2, "surface_newly_on_cut_mm2")), (54.0, 27.0, 0.0));
        assert_eq!((f(0, "surface_newly_past_mm2"), f(1, "surface_newly_past_mm2"), f(2, "surface_newly_past_mm2")), (0.0, 0.0, 27.0));
        assert_eq!((f(0, "faces_first_cut_to_size"), f(1, "faces_first_cut_to_size"), f(2, "faces_first_cut_to_size")), (1.0, 1.0, 0.0));
        assert_eq!((f(0, "faces_newly_entered"), f(2, "faces_newly_entered")), (0.0, 1.0));
        assert_eq!(r["copies"]["a"]["unmeasured_mm2"].as_f64(), Some(0.0));
        assert_eq!(r["copies"]["a"]["before_first_toolpath_on_cut_mm2"].as_f64(), Some(0.0));
    }

    /// A sample beyond the stock in X lies in no tile: it is unmeasured, never read as untouched.
    #[test]
    fn a_sample_off_the_stock_is_unmeasured() {
        let s = vec![[30.0f32, 5.0, 5.0, 0.0, 0.0, 1.0, 2.0, f32::from_bits(1)], [5.0, 5.0, 5.0, 0.0, 0.0, 1.0, 1.0, f32::from_bits(1)]];
        let mut p = Progressive { line: 0.3, z0: 0.0, order: vec![10], bounds: [0.0, 20.0, 0.0, 20.0], field: false,
            copies: vec![PartCopy { key: "a".into(), s, past: vec![NEVER; 2], on: vec![NEVER; 2], unmeasured: vec![false; 2],
                                    seen: vec![false; 2] }] };
        let stock = Stock::block(Backend::Column, 0.0, 0.0, 20.0, 20.0, 10.0, 0.1).unwrap();
        p.eval(&stock, 0.0, 20.0, true, BEFORE);
        p.eval(&stock, 0.0, 20.0, true, 0);
        assert_eq!(p.report()["copies"]["a"]["unmeasured_mm2"].as_f64(), Some(2.0));
    }

    /// A part face lying on the stock's side: the point outside it is beyond the stock (no material), so the face is
    /// on the cut before the first toolpath, not unmeasured.
    #[test]
    fn a_face_on_the_stock_side_is_on_the_cut_before_any_toolpath() {
        let s = vec![[20.0f32, 5.0, 5.0, 1.0, 0.0, 0.0, 1.0, f32::from_bits(1)], [0.0, 5.0, 5.0, -1.0, 0.0, 0.0, 1.0, f32::from_bits(2)]];
        let mut p = Progressive { line: 0.3, z0: 0.0, order: vec![10], bounds: [0.0, 20.0, 0.0, 20.0], field: false,
            copies: vec![PartCopy { key: "a".into(), s, past: vec![NEVER; 2], on: vec![NEVER; 2], unmeasured: vec![false; 2],
                                    seen: vec![false; 2] }] };
        let stock = Stock::block(Backend::Column, 0.0, 0.0, 20.0, 20.0, 10.0, 0.1).unwrap();
        p.eval(&stock, 0.0, 20.0, true, BEFORE);
        let r = &p.report()["copies"]["a"];
        assert_eq!((r["unmeasured_mm2"].as_f64(), r["before_first_toolpath_on_cut_mm2"].as_f64()), (Some(0.0), Some(2.0)));
    }
}

#[cfg(test)]
mod per_move_tests {
    use super::*;

    /// The strike check cuts one move per call: the stock must be the bulk cut's to the bit, and 4000 calls must stay
    /// linear (each call used to copy the whole cut history: quadratic in the moves).
    #[test]
    fn one_move_per_call_is_the_bulk_cut() {
        let moves: Vec<Move> = (0..4000).map(|k| {
            let (y, z) = (0.25 + (k % 200) as f64 * 0.1, 9.0 - (k / 200) as f64 * 0.2);
            Move::new(MoveKind::Feed, Point3::new(-1.0, y, z), Point3::new(21.0, y, z), Some(500.0))
        }).collect();
        fn op(m: &[Move]) -> SimOp<'_> { SimOp { moves: m, radius: 0.5, ball: false, cone: None, corner: None } }
        let mut bulk = Stock::block(Backend::Column, 0.0, 0.0, 20.0, 20.0, 10.0, 0.1).unwrap();
        bulk.simulate(&[op(&moves)]).unwrap();
        let mut each = Stock::block(Backend::Column, 0.0, 0.0, 20.0, 20.0, 10.0, 0.1).unwrap();
        let t = Instant::now();
        for m in &moves { each.simulate(&[op(std::slice::from_ref(m))]).unwrap(); }
        let secs = t.elapsed().as_secs_f64();
        for i in 0..200 { for j in 0..200 {
            let (x, y) = (0.05 + i as f64 * 0.1, 0.05 + j as f64 * 0.1);
            assert_eq!(bulk.top(x, y).to_bits(), each.top(x, y).to_bits(), "column ({x}, {y})");
        } }
        assert!(secs < 10.0, "4000 one-move calls took {secs} s");
    }
}

#[cfg(test)]
mod path_tests {
    use super::*;

    #[test]
    fn the_oriented_path_carries_each_moves_tool_axis() {
        let h = std::f64::consts::FRAC_1_SQRT_2;
        let path: Vec<Value> = serde_json::from_value(serde_json::json!([
            {"X": 0.0, "Y": 0.0, "Z": 10.0, "tool": 0, "type": "rapid", "feed": 0.0, "operation_id": 1, "line": 2},
            {"X": 5.0, "Y": 0.0, "Z": 10.0, "tool": 3, "type": "cutting", "feed": 100.0, "operation_id": 1, "line": 3,
             "tool_orientation": [h, 0.0, 0.0, h]},
            {"X": 9.0, "Y": 0.0, "Z": 10.0, "tool": 3, "type": "cutting", "feed": 100.0, "operation_id": 2, "line": 4,
             "tool_orientation": [0.0, 0.0, 0.0, 1.0]},
            {"X": 9.0, "Y": 4.0, "Z": 10.0, "tool": 3, "type": "cutting", "feed": 100.0, "operation_id": 2, "line": 5,
             "tool_orientation": [0.0, h, 0.0, h]}
        ])).unwrap();
        let ops = read_path(&path, f64::INFINITY);
        assert_eq!(ops.len(), 2, "one run per (tool, operation)");
        let a = ops[0].2[0].axis.expect("90 deg about X is posed");
        assert!(a[0].abs() < 1e-12 && (a[1] + 1.0).abs() < 1e-12 && a[2].abs() < 1e-12, "{a:?}");
        assert!(ops[1].2[0].axis.is_none(), "the identity pose is upright");
        let b = ops[1].2[1].axis.expect("90 deg about Y is posed");
        assert!((b[0] - 1.0).abs() < 1e-12 && b[1].abs() < 1e-12 && b[2].abs() < 1e-12, "{b:?}");
        assert_eq!(ops[1].3, vec![4, 5], "each move keeps its NC line");
    }
}

#[cfg(test)]
mod undercut_tests {
    use super::*;

    fn rec(bands: serde_json::Value, undercut: serde_json::Value) -> Value {
        serde_json::json!({"shape": "cylindrical", "diameter": 12.7, "length": 1.5875, "profile_bands": bands, "undercut": undercut})
    }

    #[test]
    fn a_disc_band_and_its_neck_read_as_a_keyseat() {
        let r = rec(serde_json::json!([[0.0, 2.0, 0.0, 0.0, 5.0, 5.0]]), serde_json::json!({"neck_diameter": 4.0, "neck_length": 20.0}));
        let (u, len) = undercut_of(&r).unwrap().unwrap();
        assert_eq!((u.r, u.height, u.neck_r, u.head, len), (5.0, 2.0, 2.0, Head::Disc { corner_r: 0.0 }, 20.0));
    }

    #[test]
    fn a_band_narrowing_upward_reads_as_a_dovetail_at_its_own_slope() {
        // A 45 degree dovetail whose flank stops at its neck: 6.35 mm at the tip, 4.7625 mm at 1.5875 mm.
        let r = rec(serde_json::json!([[0.0, 1.5875, 0.0, 0.0, 6.35, 4.7625]]), serde_json::json!({"neck_diameter": 9.525, "neck_length": 40.0}));
        let (u, _) = undercut_of(&r).unwrap().unwrap();
        let Head::Dove { cot, .. } = u.head else { panic!("{u:?}") };
        assert!((cot - 1.0).abs() < 1e-12, "{cot}");
        assert!((u.rho(u.height) - u.neck_r).abs() < 1e-9, "the flank meets the neck");
    }

    #[test]
    fn records_that_are_not_an_undercut_cutter_are_said() {
        assert!(undercut_of(&serde_json::json!({"profile_bands": [[0.0, 2.0, 0.0, 0.0, 5.0, 5.0]]})).is_none());
        let neck = serde_json::json!({"neck_diameter": 4.0, "neck_length": 20.0});
        for (bands, why) in [
            (serde_json::json!([[0.0, 2.0, 0.0, 0.0, 5.0, 5.0], [2.0, 9.0, 0.0, 0.0, 2.0, 2.0]]), "one profile band"),
            (serde_json::json!([[0.0, 2.0, 0.0, 0.0, 3.0, 5.0]]), "narrowing upward"),
            (serde_json::json!([[1.0, 2.0, 0.0, 0.0, 5.0, 5.0]]), "narrowing upward"),
        ] {
            let e = undercut_of(&rec(bands, neck.clone())).unwrap().unwrap_err();
            assert!(e.contains(why), "{e}");
        }
        let disc = serde_json::json!([[0.0, 2.0, 0.0, 0.0, 5.0, 5.0]]);
        let e = undercut_of(&rec(disc.clone(), serde_json::json!({"neck_diameter": 4.0}))).unwrap().unwrap_err();
        assert!(e.contains("neck_length"), "{e}");
        let e = undercut_of(&rec(disc, serde_json::json!({"neck_diameter": 10.0, "neck_length": 20.0}))).unwrap().unwrap_err();
        assert!(e.contains("not under the head"), "{e}");
    }
}

#[cfg(test)]
mod split_tests {
    use super::*;

    fn feed(a: Point3, b: Point3) -> Move {
        Move::new(MoveKind::Feed, a, b, Some(300.0))
    }

    fn joined(v: &[Move]) -> bool {
        v.windows(2).all(|w| w[0].to == w[1].from)
    }

    #[test]
    fn a_long_line_is_cut_in_pieces_no_longer_than_max_seg_ending_where_it_ended() {
        let m = feed(Point3::new(0.0, 0.0, 1.0), Point3::new(12.0, 0.0, -2.0));
        let v = split_move(&m, 5.0, 0.01);
        assert_eq!(v.len(), 3);
        assert!(joined(&v) && v[0].from == m.from && v[2].to == m.to);
        assert!(v.iter().all(|p| p.arc.is_none() && p.feed == m.feed && (p.to.x - p.from.x).abs() <= 5.0 + 1e-12));
    }

    #[test]
    fn rapids_short_moves_and_an_infinite_max_seg_stay_whole() {
        let a = Point3::new(0.0, 0.0, 0.0);
        let rapid = Move::new(MoveKind::Rapid, a, Point3::new(100.0, 0.0, 0.0), None);
        assert_eq!(split_move(&rapid, 5.0, 0.01), vec![rapid]);
        let short = feed(a, Point3::new(4.0, 0.0, 0.0));
        assert_eq!(split_move(&short, 5.0, 0.01), vec![short]);
        let ops: Vec<NcOp> = vec![(4, Some(1), vec![feed(a, Point3::new(100.0, 0.0, 0.0))], vec![7])];
        assert_eq!(split_long(ops.clone(), f64::INFINITY, 0.01), ops);
    }

    #[test]
    fn every_piece_keeps_its_nc_line() {
        let a = Point3::new(0.0, 0.0, 0.0);
        let ops: Vec<NcOp> = vec![(4, Some(1), vec![feed(a, Point3::new(11.0, 0.0, 0.0)), feed(Point3::new(11.0, 0.0, 0.0), Point3::new(12.0, 0.0, 0.0))], vec![7, 8])];
        let out = split_long(ops, 5.0, 0.01);
        assert_eq!(out[0].2.len(), 4);
        assert_eq!(out[0].3, vec![7, 7, 7, 8]);
    }

    #[test]
    fn an_xy_arc_splits_into_arcs_on_its_own_circle_with_the_helix_z_shared_out() {
        // A clockwise half circle of radius 10 about the origin, from (10, 0) to (-10, 0) through (0, -10), z 0 to -3.
        let m = feed(Point3::new(10.0, 0.0, 0.0), Point3::new(-10.0, 0.0, -3.0)).with_arc(Point2::new(0.0, 0.0), false);
        let v = split_move(&m, 5.0, 0.01);
        assert_eq!(v.len(), (std::f64::consts::PI * 10.0 / 5.0).ceil() as usize);
        assert!(joined(&v) && v[0].from == m.from && v.last().unwrap().to == m.to);
        for (k, piece) in v.iter().enumerate() {
            assert_eq!(piece.arc, m.arc);
            assert!((piece.to.x.hypot(piece.to.y) - 10.0).abs() < 1e-9, "piece {k} leaves the circle");
            assert!(piece.to.y <= 1e-9, "piece {k} runs the wrong way round: {:?}", piece.to);
            assert!((piece.to.z + 3.0 * (k + 1) as f64 / v.len() as f64).abs() < 1e-9);
        }
    }

    #[test]
    fn a_zero_sweep_arc_stays_as_it_is_and_another_plane_rides_its_chords() {
        let a = Point3::new(10.0, 0.0, 0.0);
        let zero = feed(a, a).with_arc(Point2::new(0.0, 0.0), true);
        assert_eq!(split_move(&zero, 5.0, 0.01), vec![zero]);
        let xz = feed(Point3::new(10.0, 0.0, 0.0), Point3::new(-10.0, 0.0, 0.0))
            .with_arc_in(Point2::new(0.0, 0.0), true, camcraft_sim::cl::ArcPlane::Xz);
        let v = split_move(&xz, 5.0, 0.01);
        assert!(v.len() > 1 && joined(&v) && v.iter().all(|p| p.arc.is_none()));
        assert!(v[0].from == xz.from && v.last().unwrap().to == xz.to);
    }
}

#[cfg(test)]
mod float32_stl_tests {
    use super::*;

    // A tetrahedron near 150 mm, where one float32 step is 15.3 um.
    fn tetra() -> [Point3; 4] {
        [Point3::new(150.0, 150.0, 150.0), Point3::new(160.0, 150.0, 150.0), Point3::new(150.0, 160.0, 150.0), Point3::new(150.0, 150.0, 160.0)]
    }

    fn facets(p: &[Point3]) -> Vec<Triangle> {
        [[0, 2, 1], [0, 1, 3], [1, 2, 3], [0, 3, 2]].iter().map(|f| Triangle::new(p[f[0]], p[f[1]], p[f[2]])).collect()
    }

    fn as_written(tris: &[Triangle]) -> Vec<Triangle> {
        let q = |p: Point3| Point3::new(p.x as f32 as f64, p.y as f32 as f64, p.z as f32 as f64);
        tris.iter().map(|t| Triangle::new(q(t.a), q(t.b), q(t.c))).collect()
    }

    fn written(tris: &[Triangle], name: &str) -> (Vec<u8>, (usize, usize)) {
        let path = std::env::temp_dir().join(format!("jm-float32-{}-{name}.stl", std::process::id()));
        let path = path.to_str().unwrap().to_string();
        let r = write_stock_stl(&path, tris).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        std::fs::remove_file(&path).ok();
        (bytes, r)
    }

    #[test]
    fn corners_closer_than_a_float32_step_are_welded_and_the_file_is_closed() {
        // Edge 0-1 split at a corner 3 um from corner 0: closed in f64, and the two facets on that corner collapse in
        // float32.
        let p = tetra();
        let a = Point3::new(150.0 + 3e-6, 150.0, 150.0);
        let tris = vec![
            Triangle::new(p[0], p[2], a), Triangle::new(a, p[2], p[1]),
            Triangle::new(p[0], a, p[3]), Triangle::new(a, p[1], p[3]),
            Triangle::new(p[1], p[2], p[3]), Triangle::new(p[0], p[3], p[2]),
        ];
        assert_eq!(iso::unpaired_edges(&tris), 0, "closed in f64");
        assert!(iso::unpaired_edges(&as_written(&tris)) > 0, "written as it is, the file is not closed");
        let (bytes, (n, dropped)) = written(&tris, "close");
        assert_eq!((n, dropped), (4, 2));
        let back: Vec<Triangle> = bytes[84..].chunks(50).map(|r| {
            let f = |o: usize| f32::from_le_bytes([r[o], r[o + 1], r[o + 2], r[o + 3]]) as f64;
            let c = |j: usize| Point3::new(f(12 + 12 * j), f(16 + 12 * j), f(20 + 12 * j));
            Triangle::new(c(0), c(1), c(2))
        }).collect();
        assert_eq!(back.len(), 4);
        assert_eq!((iso::open_edges(&back), iso::unpaired_edges(&back)), (0, 0), "the file as written is closed");
    }

    #[test]
    fn a_mesh_with_nothing_to_weld_writes_byte_identical() {
        let tris = facets(&tetra());
        let (bytes, r) = written(&tris, "clean");
        assert_eq!(r, (4, 0));
        let path = std::env::temp_dir().join(format!("jm-float32-{}-plain.stl", std::process::id()));
        let path = path.to_str().unwrap().to_string();
        write_stl(&path, &tris);
        let plain = std::fs::read(&path).unwrap();
        std::fs::remove_file(&path).ok();
        assert_eq!(bytes, plain);
    }
}

#[cfg(test)]
mod footprint_tests {
    use super::*;

    #[test]
    fn a_wide_disc_gets_pieces_under_the_ceiling_and_an_endmill_keeps_max_seg() {
        // A made-up blank 30 mm tall at cell 0.254: a 130 mm disc at 5 mm pieces adds
        // about 5M cells beyond the tool at rest, past the 1 << 22 ceiling; an endmill 12.7 mm across stays at 5 mm.
        let b = [0.0, 0.0, -25.0, 600.0, 300.0, 5.0];
        let disc = footprint_seg(65.0, b, 0.254, 5.0);
        assert!(disc > 0.254 && disc < 4.0, "{disc}");
        let (w, h) = (130.0 + 4.0 * 0.254, 30.0 + 4.0 * 0.254);
        let added = ((w + disc) * (w + disc) * (h + disc) - w * w * h) / 0.254f64.powi(3);
        assert!(added <= 0.5 * (1u64 << 22) as f64 + 1.0, "{added}");
        assert_eq!(footprint_seg(6.35, b, 0.254, 5.0), 5.0);
        assert_eq!(footprint_seg(65.0, b, 0.254, f64::INFINITY).is_finite(), true);
    }

    #[test]
    fn the_widest_radius_reads_the_diameter_and_the_profile_bands() {
        let rec: Value = serde_json::from_str(r#"{"diameter": 10.0, "profile_bands": [[0, 2, 0, 0, 7, 6]]}"#).unwrap();
        assert_eq!(widest_radius(&rec), 7.0);
        let rec: Value = serde_json::from_str(r#"{"diameter": 130.0}"#).unwrap();
        assert_eq!(widest_radius(&rec), 65.0);
    }

    #[test]
    fn fitted_pieces_keep_their_lines_and_end_where_the_move_ended() {
        let m = Move::new(MoveKind::Feed, Point3::new(0.0, 0.0, 5.0), Point3::new(0.0, 0.0, -15.0), Some(100.0));
        let r = Move::new(MoveKind::Rapid, Point3::new(0.0, 0.0, 30.0), Point3::new(0.0, 0.0, 5.0), None);
        let (v, ls) = fit_pieces(vec![r, m], vec![7, 8], 1.5, 0.01);
        assert_eq!(v[0], r);
        assert_eq!(v.len(), 1 + 14);
        assert_eq!(ls, [vec![7], vec![8; 14]].concat());
        assert!(v[1..].iter().all(|p| (p.to.z - p.from.z).abs() <= 1.5 + 1e-12));
        assert_eq!(v.last().unwrap().to, m.to);
    }
}
