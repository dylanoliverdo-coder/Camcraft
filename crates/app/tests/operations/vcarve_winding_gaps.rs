//! #9200: what looks like a wrong winding and is none. A void under Bottom, a
//! gap that no cutter sees and a stray facet in the material carve as before. An inward
//! floor behind each of them is still refused.
//!
//! Provenance: the issue's own block, built in code, and our own box.step; no
//! vendor material.
//!
//! Gate map (#9200): covers app::operation::vcarve_stock,
//! app::operation::vcarve_winding, app::pick::winding.

use super::*;

/// The path of the V-Carve of `source` over `part`.
pub(super) fn path(part: Vec<Triangle>, source: impl Fn(&World) -> SrcRef, tag: &str) -> Vec<Point3> {
    let (world, mut h) = job(part);
    let source = source(&world);
    h.execute(&world, CreateOperation::new(&world, "V", VBIT, source, carve(true, false)).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "V").unwrap_or_else(|e| panic!("{tag}: {e}")));
    let e = model::find_by_name(&world, "V").expect("op");
    model::toolpath_of(&world, &e).expect("a path").path.moves.iter().map(|m| m.to).collect()
}

pub(super) type Source = fn(&World) -> SrcRef;

/// `part` carves as the clean mesh does.
pub(super) fn carves_as(clean: &[Triangle], part: &[Triangle], tag: &str) {
    let sources: [(&str, Source); 3] =
        [("whole", |_| whole()), ("stock", |_| SrcRef::Stock), ("pick", top_face)];
    for (name, source) in sources {
        let tag = format!("{tag}-{name}");
        assert_eq!(path(clean.to_vec(), source, &tag), path(part.to_vec(), source, &tag), "{tag}: the same path");
    }
}

pub(super) fn block() -> Vec<Triangle> {
    grid(&[], 10.0, 10.0)
}

/// One facet at the height `z` is split at the middle of its long edge, and
/// the facet beside it is not.
fn divided(mut f: Vec<Triangle>, z: f64) -> Vec<Triangle> {
    let i = f.iter().position(|t| [t.a, t.b, t.c].iter().all(|p| (p.z - z).abs() < 1e-9)).expect("a flat facet");
    // The corners a and c are the ends of the diagonal of the cell.
    let Triangle { a, b, c, .. } = f.swap_remove(i);
    let m = Point3::new((a.x + c.x) / 2.0, (a.y + c.y) / 2.0, a.z);
    f.extend([Triangle::new(a, b, m), Triangle::new(b, c, m)]);
    f
}

/// One corner of one bottom facet is moved by `off`.
pub(super) fn off(mut f: Vec<Triangle>, off: f64) -> Vec<Triangle> {
    let t = f.iter_mut().find(|t| [t.a, t.b, t.c].iter().all(|p| p.z == -10.0)).expect("a bottom facet");
    t.a.x += off;
    f
}

/// No facet pairs with its neighbour at such a gap, and each one is wound the
/// right way.
#[test]
fn a_mesh_with_a_gap_that_no_cutter_sees_carves_as_the_clean_mesh() {
    let letter = || grid(L, 10.0, -10.0);
    carves_as(&block(), &divided(block(), -10.0), "t-vertex");
    carves_as(&block(), &off(block(), 0.002), "corner");
    for (part, tag) in [(divided(letter(), -10.0), "t"), (off(letter(), 2e-4), "0.2um"), (off(letter(), 0.002), "2um")] {
        assert_eq!(path(letter(), |_| whole(), tag), path(part, |_| whole(), tag), "{tag}: the same path");
    }
}

/// It has no volume, so it has no outside. Over Bottom, a pick on the stock
/// reads a level one as a finished floor: that is #9193, not this rule.
#[test]
fn a_stray_facet_in_the_material_is_not_judged() {
    let p = Point3::new;
    for (z, tag) in [(9.9, "level"), (5.0, "leaning")] {
        let mut part = block();
        part.push(Triangle::new(p(5.0, -5.0, z), p(9.0, 5.0, 9.9), p(9.0, -5.0, 9.9)));
        assert_eq!(path(block(), |_| whole(), tag), path(part, |_| whole(), tag), "{tag}: the same path");
    }
    let mut part = block();
    part.push(Triangle::new(p(5.0, -5.0, 0.0), p(9.0, 5.0, 0.0), p(9.0, -5.0, 0.0)));
    carves_as(&block(), &part, "stray-under");
}

/// The floor of an engraving, with a gap at each side of it. The narrow gap is
/// closed, and the two sides of the floor are told.
#[test]
fn an_inward_floor_that_is_cut_loose_is_refused() {
    let engraved = || grid(L, 9.8, 10.0);
    let floor = |t: &Triangle| [t.a, t.b, t.c].iter().all(|p| p.z == 9.8);
    let lifted = |by: f64| -> Vec<Triangle> {
        let up = |p: Point3| Point3::new(p.x, p.y, p.z + by);
        let lift = |t: Triangle| if floor(&t) { Triangle::new(up(t.a), up(t.c), up(t.b)) } else { t };
        engraved().into_iter().map(lift).collect()
    };
    for source in [whole(), SrcRef::Stock] {
        let stock = source == SrcRef::Stock;
        let cases = [
            (divided(inward(engraved(), &[9.8]), 9.8), BOTH_WAYS, "divided"),
            (lifted(0.002), BOTH_WAYS, "narrow"),
            // Just over the widest gap that is closed: the limit of #9263.
            (lifted(0.0055), "a body with an open shell", "just-over"),
            (lifted(0.05), "a body with an open shell", "wide"),
        ];
        for (part, words, tag) in cases {
            let (world, h) = job(part);
            refused_in(&world, h, source.clone(), carve(true, false), words, &format!("loose-{tag}-{stock}"));
        }
    }
}

/// The letter goes through the block, and a loose plate that looks down is its
/// floor: over Bottom, at Bottom and under it. The block is closed, and the
/// plate has no volume.
#[test]
fn a_loose_inward_plate_as_the_floor_of_a_letter_is_refused() {
    // A little smaller than the letter: no edge meets a wall.
    let inset = |p: Point3| Point3::new(20.0 + (p.x - 20.0) * 0.98, p.y * 0.98, p.z);
    for z in [9.85, 9.8, 5.0] {
        let plate = |t: &Triangle| [t.a, t.b, t.c].iter().all(|p| p.z == z);
        let mut part = grid(L, -10.0, 10.0);
        let floor = inward(grid(L, z, 10.0), &[z]).into_iter().filter(plate);
        part.extend(floor.map(|t| Triangle::new(inset(t.a), inset(t.b), inset(t.c))));
        for source in [whole(), SrcRef::Stock] {
            let tag = format!("plate-{z}-{}", source == SrcRef::Stock);
            let (world, h) = job(part.clone());
            refused_in(&world, h, source, carve(true, false), "a body with an open shell", &tag);
        }
    }
}

/// An inward shell of a block.
fn hollow(lo: Point3, hi: Point3) -> impl Iterator<Item = Triangle> {
    cube(lo, hi).facets.to_vec().into_iter().map(|t| Triangle::new(t.a, t.c, t.b))
}

/// The source itself, a whole model or a stock with its shape: a body wholly
/// under Bottom is not cut, so it is not judged.
#[test]
fn a_body_under_bottom_is_not_judged_in_the_source_itself() {
    let p = Point3::new;
    let mut void = block();
    void.extend(hollow(p(5.0, -5.0, 0.0), p(15.0, 5.0, 5.0)));
    let mut both_ways = block();
    both_ways.extend(down(inward(grid(L, 9.8, 10.0), &[9.8]), 25.0));
    for (part, tag) in [(void, "void"), (both_ways, "both-ways")] {
        carves_as(&block(), &part, tag);
        for source in [whole(), SrcRef::Stock] {
            let (world, mut h) = copy_job(part.clone());
            posts(&world, &mut h, source, carve(true, false), &format!("copy-{tag}"));
        }
    }
}

/// The carve goes into a void that is over Bottom.
#[test]
fn a_void_over_bottom_is_refused() {
    let p = Point3::new;
    for (z0, z1, tag) in [(9.0, 9.9, "thin"), (5.0, 9.9, "deep")] {
        let mut part = block();
        part.extend(hollow(p(5.0, -5.0, z0), p(15.0, 5.0, z1)));
        for source in [whole(), SrcRef::Stock] {
            for (made, (world, h)) in [("box", job(part.clone())), ("copy", copy_job(part.clone()))] {
                let tag = format!("void-{tag}-{made}-{}", source == SrcRef::Stock);
                refused_in(&world, h, source.clone(), carve(true, false), "a closed hollow space over Bottom", &tag);
            }
        }
    }
}

/// A void beside an inward floor does not hide that floor.
#[test]
fn an_inward_floor_over_a_void_is_refused() {
    let p = Point3::new;
    for source in [whole(), SrcRef::Stock] {
        let mut part = inward(grid(L, 9.8, 10.0), &[9.8]);
        part.extend(hollow(p(2.0, -5.0, -5.0), p(12.0, 5.0, 9.9)));
        let tag = format!("floor-void-{}", source == SrcRef::Stock);
        let (world, h) = job(part);
        refused_in(&world, h, source, carve(true, false), "so an engraving in it can be missed", &tag);
    }
}

/// box.step at 20 mm, as a `BREP_WITH_VOIDS`: the void is the same box at half
/// size, Z 5 to 15, its lines numbered from 1000.
fn step_with_void() -> String {
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/box.step");
    let base = std::fs::read_to_string(file).expect("box.step");
    let scaled = |l: &str, by: f64, plus: f64| -> String {
        let Some((head, tail)) = l.split_once("CARTESIAN_POINT('', (") else {
            return l.replace(", 1.0);", &format!(", {by:?});"));
        };
        let (at, rest) = tail.split_once(')').expect("a point");
        let at: Vec<String> = at.split(',').map(|v| format!("{:?}", v.trim().parse::<f64>().expect("a number") * by + plus)).collect();
        format!("{head}CARTESIAN_POINT('', ({}){rest}", at.join(", "))
    };
    let number = |l: &str| l.split(" = ").next().and_then(|n| n.strip_prefix('#')?.parse::<u32>().ok());
    let far = |l: &str| {
        let mut parts = l.split('#');
        let mut out = parts.next().unwrap_or_default().to_owned();
        for part in parts {
            let digits = part.find(|c: char| !c.is_ascii_digit()).unwrap_or(part.len());
            let n: u32 = part[..digits].parse().expect("a line number");
            out.push_str(&format!("#{}{}", n + 1000, &part[digits..]));
        }
        out
    };
    let solid: Vec<&str> = base.lines().filter(|l| number(l).is_some_and(|n| n >= 17)).collect();
    let mut out: Vec<String> = Vec::new();
    for l in base.lines() {
        if l.starts_with("#16 = MANIFOLD_SOLID_BREP") {
            out.push("#16 = BREP_WITH_VOIDS('', #17, (#2000));".into());
            out.push("#2000 = ORIENTED_CLOSED_SHELL('', *, #1017, .F.);".into());
            out.extend(solid.iter().map(|l| scaled(&far(l), 10.0, 5.0)));
        } else if number(l).is_some_and(|n| n >= 17) {
            out.push(scaled(l, 20.0, 0.0));
        } else {
            out.push(l.into());
        }
    }
    out.join("\n")
}

/// The import keeps the void of a STEP solid, Z 5 to 15. The carve over it
/// posts, and the carve into it is refused.
#[test]
fn a_step_solid_with_a_void_carves_over_the_void_only() {
    let text = step_with_void();
    for stock in [false, true] {
        let hollow_job = || {
            let world = camcraft_app::world::new_world();
            let mut h = History::default();
            h.execute(&world, ImportModel::from_bytes("hollow.step", text.as_bytes(), None).expect("the import"));
            let (name, e) = model::model_entities(&world).into_iter().next().expect("the model");
            assert_eq!(model::facets_of(&world, &e).expect("facets").len(), 24, "a box and its void");
            let shape = StockShape::FromModel { source: name.clone() };
            h.execute(&world, SetStock::new(&world, shape, Location::default()).expect("stock"));
            let t = catalog().into_iter().find(|(n, _)| *n == VBIT).map(|(_, t)| t).expect("catalog");
            h.execute(&world, AddTool::new(&world, VBIT, t).expect("tool"));
            (world, h, if stock { SrcRef::Stock } else { SrcRef::Entity(name) })
        };
        let (world, mut h, source) = hollow_job();
        posts(&world, &mut h, source, carve_from(20.0, 19.0), &format!("step-void-{stock}"));
        let (world, h, source) = hollow_job();
        let tag = format!("step-into-{stock}");
        refused_in(&world, h, source, carve_from(20.0, 10.0), "a closed hollow space over Bottom", &tag);
    }
}

/// An open body that is not in one plane can be a solid with a hole in it, so a
/// closed body beside it does not make it a loose fragment.
#[test]
fn an_open_shell_beside_a_closed_body_is_refused() {
    let beside = cube(Point3::new(50.0, -10.0, -10.0), Point3::new(60.0, 10.0, 10.0)).facets.to_vec();
    let mut closed = block();
    closed.extend(beside.iter().copied());
    assert!(!path(closed, |_| whole(), "closed").is_empty(), "two closed bodies carve");
    let mut open = block();
    open.extend(beside.into_iter().filter(|t| [t.a, t.b, t.c].iter().any(|p| p.z > -10.0)));
    let (world, h) = job(open);
    refused_in(&world, h, whole(), carve(true, false), "a body with an open shell", "open-beside");
}

/// A whole model is judged under Top only: a body over Top is not cut.
#[test]
fn a_body_over_top_that_is_wound_both_ways_is_not_judged() {
    let mut part = block();
    part.extend(down(inward(grid(&[], 10.0, 10.0), &[10.0]), -25.0));
    let (world, mut h) = job(part);
    h.execute(&world, CreateOperation::new(&world, "V", VBIT, whole(), carve(true, false)).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "V").expect("it carves"));
}
