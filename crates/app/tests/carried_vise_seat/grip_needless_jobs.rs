//! Many jobs by chance for the small grip (#9489): usual ones, hard ones and real small grips.
//! The seed of each set is fixed, so the jobs are the same on each machine.
//! Provenance: our own fixtures; what is right comes from the numbers of each job.

use super::*;

/// An arc of `n` facets round `mid` with the radius `r`, from `from` to `to` degrees.
fn arc(mid: (f64, f64), r: f64, n: u32, from: f64, to: f64) -> Vec<(f64, f64)> {
    (0..=n).map(|k| (from + (to - from) * f64::from(k) / f64::from(n)).to_radians().sin_cos()).map(|(s, c)| (mid.0 + r * c, mid.1 + r * s)).collect()
}

/// `leg`, whose front is at Y 0, at the front jaw, a wide bar at the other jaw, and a web of 0.9 mm.
fn legged(leg: &Mesh, deep: f64) -> Mesh {
    let p = Point3::new;
    let mut all = turned(leg, 0.0, -26.86).facets.to_vec();
    all.extend(cube(p(-0.45, -26.86 + 0.5 * deep, 0.0), p(0.45, 21.0, TALL)).facets.iter().copied());
    all.extend(cube(p(-25.0, 20.0, 0.0), p(25.0, 26.86, TALL)).facets.iter().copied());
    Mesh::from_facets(all)
}

/// The limits that the decision file names, in numbers: needless words on a block on a rounded
/// corner and on a bar on a sharp edge, and legs with a rounded corner that have no word.
#[test]
#[ignore = "heavy lane:1,300 jobs at the named limits"]
fn named_limits() {
    let mut d = Dice(88);
    let (mut corners, mut edges, mut lost) = (0, [0; 2], [0; 2]);
    for _ in 0..500 {
        let (w, h, r, n, deg) = (d.mm(12.0, 60.0), d.mm(10.0, 50.0), d.mm(1.0, 4.9), d.of(&[3, 4, 5, 6, 8, 12]), d.mm(10.0, 80.0));
        let (x, y) = (0.5 * w - r, 0.5 * h - r);
        let all: Vec<_> = [(x, y, 0.0), (-x, y, 90.0), (-x, -y, 180.0), (x, -y, 270.0)].iter().flat_map(|&(x, y, a)| arc((x, y), r, n, a, a + 90.0)).collect();
        let Some(world) = in_a_vise(&turned(&of_outline(&all, 0.0), deg, 0.0), None) else { continue };
        let said = small(&world);
        if !said.is_empty() {
            corners += 1;
            println!("LIMIT corner {w:.2} x {h:.2} r {r:.2} of {n} at {deg:.1}: {said:?}");
        }
    }
    for k in 0..200 {
        // The edge at the front jaw, and the side opposite to it at the other one.
        let (edge, tall) = (if k % 2 == 0 { d.mm(30.0, 74.0) } else { d.mm(76.0, 120.0) }, d.mm(10.0, 30.0));
        let half = tall * (0.5 * edge).to_radians().tan();
        let Some(world) = in_a_vise(&of_outline(&[(0.0, 0.0), (half, tall), (-half, tall)], 0.6 * tall), None) else { continue };
        edges[k % 2] += usize::from(!small(&world).is_empty());
    }
    for k in 0..600 {
        // A flat that goes round to each side of the leg, or into a large arc at one side.
        let (flat, one) = (d.mm(0.1, 0.95), k % 2 == 1);
        let r = if one { d.mm(3.0, 20.0) } else { d.mm(0.3, 2.0) };
        let half = 0.5 * flat;
        let mut all = arc((half, r), r, 24, 270.0, if one { 300.0 } else { 359.0 });
        let (x1, y1) = all[all.len() - 1];
        if one {
            all.extend([(x1, y1 + 4.0), (-half, y1 + 4.0), (-half, 0.0)]);
        } else {
            all.extend([(x1, y1 + 4.0), (-x1, y1 + 4.0)]);
            all.extend(arc((-half, r), r, 24, 181.0, 270.0));
        }
        let Some(world) = in_a_vise(&legged(&of_outline(&all, 0.5 * y1 + 1.0), y1 + 4.0), None) else { continue };
        let all = seat_check::findings(&world);
        lost[k % 2] += usize::from(all.is_empty());
        assert!(all.iter().all(|f| f.level == Level::Unchecked), "{k}: the leg is judged: {all:?}");
        if k < 24 {
            println!("LIMIT leg, flat {flat:.3} r {r:.2}, one side {one}: {:?}", all.iter().map(|f| f.what.clone()).collect::<Vec<_>>());
        }
    }
    println!("LIMITS words: rounded corners {corners} of 500, edges under 75 degrees {} of 100, over 75 {} of 100; silent legs: {} of 300 rounded, {} of 300 with a large arc", edges[0], edges[1], lost[0], lost[1]);
    assert_eq!(edges[1], 0, "an edge of over 75 degrees");
}

/// A sum that repeats: the jobs of a seed are the same on each machine.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % n
    }

    fn mm(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * self.roll(100_001) as f64 / 100_000.0
    }

    fn of<T: Copy>(&mut self, all: &[T]) -> T {
        all[self.roll(all.len() as u64) as usize]
    }
}

/// Usual sizes of bar stock, mm and inch.
const BARS: [f64; 22] =
    [3.0, 4.0, 5.0, 6.0, 8.0, 10.0, 12.0, 16.0, 20.0, 25.0, 30.0, 40.0, 50.0, 60.0, 6.35, 9.525, 12.7, 15.875, 19.05, 25.4, 38.1, 50.8];

/// One usual job: its kind, its numbers, and the world; `None`: refused. By hand, each stock has
/// over 1.0 mm of itself at each jaw or on the top, or touches there in a line: no word is right.
fn usual(d: &mut Dice) -> (&'static str, String, Option<World>) {
    let cut = (d.roll(2) == 0).then(|| d.of(&[3.0, 4.0, 6.0, 8.0, 10.0, 12.0, 16.0]));
    let size = d.of(&BARS);
    match d.roll(8) {
        0 | 1 => {
            let (w, h) = (d.mm(12.0, 70.0), d.mm(8.0, 50.0));
            let deg = if d.roll(2) == 0 { 0.0 } else { d.mm(1.0, 89.0) };
            let kind = match (deg == 0.0, cut.is_some()) {
                (true, _) => "vise, block",
                (_, false) => "vise, own block on its corners",
                _ => "vise, cut block on its corners",
            };
            (kind, format!("{w:.3} x {h:.3} at {deg:.3}, cutter {cut:?}"), in_a_vise(&on_corners(w, h, deg), cut))
        }
        2 | 3 => {
            let n = d.of(&[24, 32, 36, 48, 60, 64, 72, 90, 120, 180, 360]);
            let turn = d.mm(0.0, 1.0);
            let kind = if cut.is_some() { "vise, cut round" } else { "vise, own round" };
            (kind, format!("{size} of {n} turned {turn:.3}, cutter {cut:?}"), in_a_vise(&polar_prism(&round_ring(size, n, turn), 0.0, TALL), cut))
        }
        roll => {
            let mut j = own(false);
            let plate = roll < 6;
            let half = if plate { 152.4 } else { d.of(&[10.0, 20.0, 25.0, 40.0]) };
            // Where the stock begins: at least 2 mm of it is over the top.
            let long = d.mm(15.0, 200.0);
            let x0 = d.mm((-half - long + 2.0).max(-half - 0.5 * long), half - 2.0);
            let (what, lies) = match d.roll(4) {
                0 => {
                    let (w, h) = (d.mm(8.0, 60.0), d.mm(6.0, 40.0));
                    let p = Point3::new;
                    mesh_from(&mut j, "billet", cube(p(x0, -0.5 * w, 0.0), p(x0 + long, 0.5 * w, h)));
                    (format!("block {w:.3} x {h:.3}"), false)
                }
                1 | 2 => {
                    lay_bar(&mut j, size, x0, long);
                    (format!("bar {size}"), true)
                }
                _ => {
                    let (n, turn) = (d.of(&[24, 36, 48, 64, 90, 180]), d.mm(0.0, 1.0));
                    lay_model(&mut j, &round_ring(size, n, turn), x0, long, 0.0);
                    (format!("model {size} of {n} turned {turn:.3}"), true)
                }
            };
            if plate { on_a_plate(&mut j) } else { on_a_block(&mut j, 2.0 * half) }
            let kind = match (plate, lies) {
                (true, true) => "plate, lying bar",
                (true, false) => "plate, block",
                (false, true) => "block, lying bar",
                (false, false) => "block, block",
            };
            (kind, format!("{what}, {long:.3} long from X {x0:.3}, top of {}", 2.0 * half), Some(j.0))
        }
    }
}

fn usual_jobs(seed: u64, count: usize) {
    let mut d = Dice(seed);
    let mut kinds = std::collections::BTreeMap::<&str, [usize; 3]>::new();
    for k in 0..count {
        let (kind, numbers, world) = usual(&mut d);
        let at = kinds.entry(kind).or_default();
        at[0] += 1;
        let Some(world) = world else {
            at[1] += 1;
            continue;
        };
        let said = small(&world);
        if !said.is_empty() {
            at[2] += 1;
            println!("WRONG {seed}/{k} {kind}: {numbers}: {said:?}");
        }
    }
    for (kind, [all, refused, wrong]) in &kinds {
        println!("KIND {seed} | {kind} | {all} | {refused} | {wrong}");
    }
    let wrong: usize = kinds.values().map(|k| k[2]).sum();
    assert_eq!(wrong, 0, "needless words in {count} usual jobs");
}

/// The three classes alone, at the sizes that the usual jobs seldom have.
fn hard(d: &mut Dice) -> (&'static str, String, Option<World>) {
    let facets = [12, 13, 16, 20, 24, 36, 48, 64, 90, 180, 360];
    match d.roll(4) {
        0 => {
            let (w, h, deg, cutter) = (d.mm(14.0, 50.0), d.mm(10.0, 36.0), d.mm(15.0, 75.0), d.of(&[1.0, 2.0, 3.0, 4.0, 6.0, 10.0, 16.0]));
            ("1A", format!("{w:.3} x {h:.3} at {deg:.3}, cutter {cutter}"), in_a_vise(&on_corners(w, h, deg), Some(cutter)))
        }
        1 => {
            let (size, n, turn) = (d.mm(2.0, 4.0), d.of(&facets), d.of(&[0.0, 0.5, 0.48, 0.52, 0.2]));
            let cut = (d.roll(2) == 0).then(|| d.of(&[3.0, 6.0, 10.0, 16.0]));
            ("1C vise", format!("{size:.3} of {n} turned {turn}, cutter {cut:?}"), in_a_vise(&polar_prism(&round_ring(size, n, turn), 0.0, TALL), cut))
        }
        roll => {
            let (size, n, turn, up) = (d.mm(3.0, 60.0), d.of(&facets), d.mm(0.0, 1.0), d.mm(0.0, 0.0195));
            let (long, half) = (d.mm(3.0, 40.0), if roll == 2 { 152.4 } else { 20.0 });
            let x0 = d.mm(-half - long + 1.1, half - 1.1);
            let mut j = own(false);
            lay_model(&mut j, &round_ring(size, n, turn), x0, long, up);
            if roll == 2 { on_a_plate(&mut j) } else { on_a_block(&mut j, 40.0) }
            ("1B and 1C, lying", format!("{size:.3} of {n} turned {turn:.3}, {up:.4} over it, {long:.3} long from X {x0:.3}, top of {}", 2.0 * half), Some(j.0))
        }
    }
}

#[test]
#[ignore = "heavy lane:1,000 hard jobs"]
fn hard_jobs() {
    let mut d = Dice(55);
    let mut kinds = std::collections::BTreeMap::<&str, [usize; 3]>::new();
    for k in 0..1000 {
        let (kind, numbers, world) = hard(&mut d);
        let at = kinds.entry(kind).or_default();
        at[0] += 1;
        let Some(world) = world else {
            at[1] += 1;
            continue;
        };
        let said = small(&world);
        if !said.is_empty() {
            at[2] += 1;
            println!("WRONG hard/{k} {kind}: {numbers}: {said:?}");
        }
    }
    for (kind, [all, refused, wrong]) in &kinds {
        println!("KIND hard | {kind} | {all} | {refused} | {wrong}");
    }
    assert_eq!(kinds.values().map(|k| k[2]).sum::<usize>(), 0, "needless words");
}

/// Real small grips: each has one word with its own length, the numbers of the job.
#[test]
#[ignore = "heavy lane:1,000 small grips"]
fn small_grips_keep_their_word() {
    let p = Point3::new;
    let (mut d, mut wrong, mut refused) = (Dice(66), 0, 0);
    for k in 0..1000 {
        let (wide, x) = (d.mm(0.3, 0.97), d.mm(-20.0, 20.0));
        let (numbers, world) = if d.roll(2) == 0 {
            // A leg at one jaw, with a wide body close behind it or none. 3 mm: a cell of 0.1875.
            let cut = (d.roll(2) == 0).then_some(3.0);
            let back = d.of(&[0.05, 0.3, 2.0, 40.0]);
            let mut all = cube(p(-25.0, 20.0, 0.0), p(25.0, 26.86, TALL)).facets.to_vec();
            all.extend(cube(p(x, -26.86, 0.0), p(x + wide, 21.0, TALL)).facets.iter().copied());
            if back < 40.0 {
                all.extend(cube(p(-24.0, -26.86 + back, 0.0), p(24.0, 21.0, TALL)).facets.iter().copied());
            }
            let mesh = turned(&Mesh::from_facets(all), if d.roll(2) == 0 { 0.0 } else { 180.0 }, 0.0);
            (format!("leg {wide:.3} at {x:.3}, body {back} behind, cutter {cut:?}"), in_a_vise(&mesh, cut))
        } else {
            // A rib under a wide body, on the plate or on a block; `over`: its end on the top.
            let (long, high) = (d.mm(1.5, 30.0), d.of(&[0.06, 0.3, 3.0]));
            let plate = d.roll(2) == 0;
            let mut j = own(false);
            let x = if plate { x * 7.0 } else { 0.4 * x };
            let rib = if d.roll(2) == 0 { (p(x, -0.5 * long, 0.0), p(x + wide, 0.5 * long, high + 1.0)) } else { (p(x, 0.0, 0.0), p(x + long, wide, high + 1.0)) };
            let all = [rib, (p(x - 9.0, -12.0, high), p(x + 31.0, 12.0, high + 6.0))].iter().flat_map(|(a, b)| cube(*a, *b).facets.to_vec()).collect::<Vec<_>>();
            mesh_from(&mut j, "billet", Mesh::from_facets(all));
            if plate { on_a_plate(&mut j) } else { on_a_block(&mut j, 40.0) }
            (format!("rib {wide:.3} x {long:.3} at {x:.3}, body {high} over, plate {plate}"), Some(j.0))
        };
        let Some(world) = world else {
            refused += 1;
            continue;
        };
        let said = small(&world);
        let length = |w: &String| w.split("only ").nth(1).and_then(|w| w.split(' ').next()).and_then(|n| n.parse::<f64>().ok());
        if said.len() != 1 || length(&said[0]).is_none_or(|n| (n - wide).abs() > 0.0021) {
            wrong += 1;
            println!("LOST {k}: {numbers}: {said:?} of {:?}", seat_check::findings(&world).iter().map(|f| f.what.clone()).collect::<Vec<_>>());
        }
    }
    println!("SMALL 1000 jobs, {refused} refused, {wrong} wrong");
    assert_eq!(wrong, 0);
}

/// Legs with a bevel at each side, and thin round legs: how many have no word. At head
/// 2911440001 these were 52 and 0, and the repair of the needless words takes no word away.
#[test]
#[ignore = "heavy lane:800 bevelled and round legs"]
fn bevelled_and_round_legs() {
    let p = Point3::new;
    let mut d = Dice(77);
    let mut silent = [0; 2];
    for k in 0..800 {
        let round = k % 4 == 0;
        let (ring, body, from, numbers) = if round {
            let (size, n) = (d.mm(0.3, 0.95), d.of(&[12, 24, 64]));
            let turn = d.of(&[0.0, 0.5, 0.2]);
            (round_ring(size, n, turn), 0.9 * size, 0.6 * size, format!("round {size:.3} of {n} turned {turn}"))
        } else {
            let (flat, lean, go) = (d.mm(0.63, 0.93), d.mm(5.0, 80.0), d.mm(0.1, 0.8));
            let deep = go * lean.to_radians().tan();
            let (half, mid) = (0.5 * flat + go, deep + 0.3);
            let corners = [(0.5 * flat, 0.0), (half, deep), (half, deep + 0.6), (-half, deep + 0.6), (-half, deep), (-0.5 * flat, 0.0)];
            let mut ring: Vec<(f64, f64)> = corners.iter().map(|&(x, y): &(f64, f64)| ((y - mid).atan2(x).to_degrees().rem_euclid(360.0), x.hypot(y - mid))).collect();
            ring.sort_by(|a, b| a.0.total_cmp(&b.0));
            (ring, 2.0 * half - 0.02, deep + 0.3, format!("flat {flat:.3} bevels {lean:.1} over {go:.3}"))
        };
        // Its lowest point is at the front jaw.
        let leg = polar_prism(&ring, 0.0, TALL);
        let low = leg.facets.iter().flat_map(|t| [t.a, t.b, t.c]).map(|q| q.y).fold(f64::INFINITY, f64::min);
        let mut all = turned(&leg, 0.0, -26.86 - low).facets.to_vec();
        all.extend(cube(p(-0.5 * body, -26.86 + from, 0.0), p(0.5 * body, 21.0, TALL)).facets.iter().copied());
        all.extend(cube(p(-25.0, 20.0, 0.0), p(25.0, 26.86, TALL)).facets.iter().copied());
        let Some(world) = in_a_vise(&Mesh::from_facets(all), None) else { continue };
        if seat_check::findings(&world).is_empty() {
            silent[usize::from(round)] += 1;
            println!("SILENT {k}: {numbers}");
        }
    }
    println!("LEGS silent: {} of 600 bevelled, {} of 200 round", silent[0], silent[1]);
    assert!(silent[0] <= 52 && silent[1] == 0, "{silent:?}");
}

#[test]
#[ignore = "heavy lane:500 of the 2,000 usual jobs"]
fn usual_jobs_1() {
    usual_jobs(11, 500);
}

#[test]
#[ignore = "heavy lane:500 of the 2,000 usual jobs"]
fn usual_jobs_2() {
    usual_jobs(22, 500);
}

#[test]
#[ignore = "heavy lane:500 of the 2,000 usual jobs"]
fn usual_jobs_3() {
    usual_jobs(33, 500);
}

#[test]
#[ignore = "heavy lane:500 of the 2,000 usual jobs"]
fn usual_jobs_4() {
    usual_jobs(44, 500);
}
