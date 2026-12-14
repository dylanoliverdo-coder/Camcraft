//! Provenance: local offline support diagnosis with the upstream stock_sim API.
//! Query CamCraft's own retained sweeps at support contacts.
//! Diagnostics only. Never substitutes a few samples for fixture verification.
use camcraft_sim::{
    cl::{ArcMove, ArcPlane, Move, MoveKind},
    geo2d::Point2,
    geometry::Point3,
    stock_sim::{Body, CarriedStock, CarryTurn, Dexel, SimOp, auto_cell},
};
use serde::Deserialize;
use serde_json::json;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Arc {
    center: [f64; 2],
    ccw: bool,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Motion {
    kind: String,
    from: [f64; 3],
    to: [f64; 3],
    feed: Option<f64>,
    arc: Option<Arc>,
}
impl Motion {
    fn convert(&self) -> Result<Move, String> {
        let kind = match self.kind.as_str() {
            "rapid" => MoveKind::Rapid,
            "feed" => MoveKind::Feed,
            "plunge" => MoveKind::Plunge,
            _ => return Err("unsupported motion".into()),
        };
        let pt = |[x, y, z]: [f64; 3]| Point3::new(x, y, z);
        let mut m = Move::new(kind, pt(self.from), pt(self.to), self.feed);
        if let Some(a) = &self.arc {
            m.arc = Some(ArcMove {
                center: Point2::new(a.center[0], a.center[1]),
                ccw: a.ccw,
                plane: ArcPlane::Xy,
            });
        }
        if !m.is_finite() {
            return Err("invalid motion".into());
        }
        Ok(m)
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Cut {
    kind: String,
    radius: f64,
    drill_deg: Option<f64>,
    moves: Vec<Motion>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Stage {
    matrix: [[f64; 3]; 3],
    offset: [f64; 3],
    cuts: Vec<Cut>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Probe {
    lo: [f64; 3],
    hi: [f64; 3],
    incoming_radius: f64,
    stages: Vec<Stage>,
    points: Vec<[f64; 2]>,
    boxes: Vec<[[f64; 3]; 2]>,
}
fn run(p: Probe) -> Result<serde_json::Value, String> {
    let [x, y, z] = p.lo;
    let [u, v, w] = p.hi;
    let mut r = p.incoming_radius;
    let mut count = 0;
    if p.points.is_empty()
        || p.boxes.is_empty()
        || p.stages.len() < 2
        || p.stages.last().is_some_and(|s| !s.cuts.is_empty())
    {
        return Err("need ordered prior work, a final uncut index and contact queries".into());
    }
    if !(u > x && v > y && w > z && r > 0.) {
        return Err("invalid stock or incoming radius".into());
    }
    for c in p.stages.iter().flat_map(|s| &s.cuts) {
        if c.radius <= 0. || c.moves.is_empty() {
            return Err("missing cut".into());
        }
        r = r.min(c.radius);
    }
    let cell = auto_cell(r, u - x, v - y);
    let dex = Dexel::block(x, y, u, v, w, cell).map_err(|e| e.to_string())?;
    let mut stock = CarriedStock::Column(Body::on_floor(dex, z));
    for (i, s) in p.stages.iter().enumerate() {
        if i > 0 {
            stock = stock.carry_through(&CarryTurn::from_matrix(s.matrix, s.offset)?)?;
        } else if s.offset != [0.; 3] || s.matrix != [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]] {
            return Err("need stock in first frame".into());
        }
        for c in &s.cuts {
            let moves = c
                .moves
                .iter()
                .map(Motion::convert)
                .collect::<Result<Vec<_>, _>>()?;
            let cone = match (c.kind.as_str(), c.drill_deg) {
                ("drill", Some(a)) if a > 0. && a < 180. => Some(1. / (a.to_radians() * 0.5).tan()),
                ("end_mill", None) | ("drill", Some(180.)) => None,
                _ => return Err("require square end mill or explicit drill point".into()),
            };
            let op = SimOp {
                moves: &moves,
                radius: c.radius,
                cone,
                ball: false,
                corner: None,
            };
            if cone.is_some() {
                stock.simulate_drill(&[op])
            } else {
                stock.simulate(&[op])
            }
            .map_err(|e| e.to_string())?;
            count += moves.len();
        }
    }
    let b = stock.into_body()?;
    if count == 0 || !b.has_continuous_history() {
        return Err("missing sweep history or probes".into());
    }
    // Read the complete support block, not just the centre of the rail.
    // An ambiguous tile never counts as clearance. Do not call an
    // unresolved subdivision an interference measurement either.

    let mut boxes = vec![];
    for [[x, y, z], [u, v, w]] in p.boxes {
        if !(x < u && y < v && z < w) {
            return Err("invalid support bounds".into());
        }
        let mut budget = 50_000_000;
        let mut nodes = 0;
        let mut witness = None;
        let result = cover(
            &b,
            [[x, u], [y, v], [z, w]],
            &mut nodes,
            &mut budget,
            &mut witness,
        );
        boxes.push(json!({"witness":witness,"status":result,"regions":nodes}));
    }
    let mut rows = vec![];
    for [x, y] in p.points {
        let k = b.dex.col(Point2::new(x, y)).ok_or("outside grid")?;
        let c = b.dex.center(k % b.dex.nx, k / b.dex.nx);
        let grid = b.material_spans_at(k)?;
        let retained = b.continuous_spans_at(c.x, c.y);
        rows.push(json!({
            "centre":[c.x,c.y], "grid":grid, "retained":retained.as_ref().ok(),
            "unmeasured":retained.as_ref().err(), "uses_retained":b.needs_continuous_column(k)
        }));
    }
    Ok(json!({"moves":count,"pitch":cell,"regions":boxes,"samples":rows,"diagnostic_only":true}))
}

// Like stock_sim::carried_boundary_scan, bisect ambiguous rectangles.
// For this diagnostic there is deliberately no point-based acquittal at
// the leaves. Only exact RegionStock::Empty over every tile can answer
// empty. A small or exhausted query remains unresolved.
fn cover(
    b: &Body,
    rect: [[f64; 2]; 3],
    nodes: &mut usize,
    budget: &mut u64,
    witness: &mut Option<[[f64; 2]; 3]>,
) -> &'static str {
    use camcraft_sim::stock_sim::RegionStock;
    if *nodes >= 4096 || *budget == 0 {
        return "unread";
    }
    *nodes += 1;
    let [[x, u], [y, v], [z, w]] = rect;
    match b.classify_region((x, u), (y, v), (z, w), 0., 0., budget) {
        RegionStock::Empty => "empty",
        RegionStock::Full(spans) => {
            for (a, b) in spans {
                let lo = a.max(z);
                let hi = b.min(w);
                if hi > lo {
                    *witness = Some([[x, u], [y, v], [lo, hi]]);
                    return "material";
                }
            }
            "unread"
        }
        RegionStock::Unread(_) => "unread",
        RegionStock::Mixed(..) => {
            let k = usize::from(v - y > u - x);
            let [lo, hi] = rect[k];
            let mid = 0.5 * (lo + hi);
            if hi - lo <= 0.001 || !(lo < mid && mid < hi) {
                return "mixed";
            }
            let mut left = rect;
            left[k][1] = mid;
            let mut right = rect;
            right[k][0] = mid;
            let l = cover(b, left, nodes, budget, witness);
            if l == "material" || l == "unread" {
                return l;
            }
            let r = cover(b, right, nodes, budget, witness);
            if r == "empty" { l } else { r }
        }
    }
}
fn main() -> Result<(), String> {
    let p = serde_json::from_reader(std::io::stdin().lock()).map_err(|e| e.to_string())?;
    println!("{}", run(p)?);
    Ok(())
}

// Source: two manufactured synthetic stock histories. The same fixture
// position meets the first face and would intrude into the second.
#[cfg(test)]
mod tests {
    use super::*;

    fn input(edge: f64) -> Probe {
        let feed = |x, y, a, z| Motion {
            from: [x, y, z],
            to: [x, a, z],
            feed: Some(200.),
            kind: "feed".to_string(),
            arc: None,
        };
        let mut moves = vec![feed(-4. + edge, -5., 28., -5.)];
        // Many cuts far from the witness force the documented carried
        // hull fallback, without changing the local contact.
        moves.extend((0..1200).map(|_| feed(30., 40., 100., -10.)));
        Probe {
            lo: [-3.2, 0., -10.],
            hi: [40., 100., 0.],
            incoming_radius: 1.5,
            stages: vec![
                Stage {
                    matrix: [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]],
                    offset: [0.; 3],
                    cuts: vec![Cut {
                        radius: 4.,
                        moves,
                        drill_deg: None,
                        kind: "end_mill".into(),
                    }],
                },
                Stage {
                    matrix: [[0., 1., 0.], [0., 0., 1.], [1., 0., 0.]],
                    offset: [0.; 3],
                    cuts: vec![],
                },
            ],
            points: vec![[10., -2.]],
            boxes: vec![[[1., -3., -2.], [19., -1., 0.]]],
        }
    }

    #[test]
    fn two_different_seats_can_have_the_same_raster_floor() {
        let mut floors = vec![];
        for edge in [0., -0.05] {
            let answer = run(input(edge)).expect("carry");
            let q = &answer["samples"][0];
            if edge < 0. {
                assert_ne!(answer["regions"][0]["status"], "empty");
            } else {
                assert_eq!(answer["regions"][0]["status"], "empty");
            }
            assert_eq!(q["uses_retained"], true, "the fixture must read the retained side cut, even on a budget hull");
            let floor = q["retained"][0][0].as_f64().expect("retained");
            assert!((floor - edge).abs() < 0.0002, "{floor}");
            floors.push(q["grid"][0][0].as_f64().expect("column"));
        }
        assert!(floors[0] < -0.05 && floors[0] == floors[1]);
    }

    #[test]
    fn no_samples_no_diagnostic() {
        let mut p = input(0.);
        p.points.clear();
        assert!(run(p).is_err());
    }
    #[test]
    fn unknown_point_is_not_a_flat_mill() {
        let mut p = input(0.);
        p.stages[0].cuts[0].kind = "drill".into();
        assert!(run(p).is_err());
    }

    #[test]
    fn no_skipped_unknown_move() {
        let mut p = input(0.);
        p.stages[0].cuts[0].moves[0].kind = "unknown".into();
        assert!(run(p).is_err());
    }
}
