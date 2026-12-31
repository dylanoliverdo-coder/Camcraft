//! #10010: random chains of two to five setups, and a vise or other steel in the last one. The oracle is the
//! metal: the body that the simulation of the whole program brings in (`stock_sim::incoming_body`), and the
//! drawn height of the jaws over the vise floor. No number comes from `held_stock`, from the fit or from the
//! check, and no rule of theirs is here.
//!
//! One difference is intended (#9854). A picked own stock is another part, and the simulation steps over an empty
//! one or keeps the metal beside it. A job is in that class when the steel is right for the picked block and for
//! nothing else: the block is measured in a second document that starts there ([`Metal::of_the_pick`]). Each other
//! job that posts against the metal is a fault, picked or not.
//!
//! A refused fit is a job too, with its reason. Where the simulation has the metal, of the whole job or of the setups
//! on the machine of the vise alone where the program does not come back to it, the reason is one of [`NO_FIT`]. The line of each job is compared with the one of
//! the build before the change.
//! Provenance: our own tests.

use super::*;
use camcraft_app::geometry::Aabb;
use std::collections::BTreeMap;

#[path = "behind_clip_jobs.rs"]
mod jobs;
use jobs::{Dice, Does, HIGH, LAST, Link, Made, Metal, job, link, on_the_machine_of_the_last};

const JAW: f64 = 6.0;

/// Why a fit can be refused on a metal that is known.
const NO_FIT: [&str; 3] = [
    "its side faces are read to",
    "does not lie flat",
    // The setup before is on another machine, so nothing can be taken over.
    "into setup 'Last': the setups are on different machines",
];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    /// The vise is fitted after all cuts.
    After,
    /// It is fitted, and then the first face goes 1 mm deeper.
    Before,
    /// It is fitted under the uncut block, as the program did, and saved.
    Old,
    /// An imported strap at any height, in the metal or not.
    Strap,
    /// The same place, a plain soft jaw.
    SoftJaw,
    /// The same place, a block: a fit seats those.
    Seated,
    /// A vise that stands at the uncut block by hand, up to 3.72 mm tighter than the first block.
    Tight,
}

/// By the metal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Is {
    Right,
    Wrong,
    /// It is nearer to a face than the face is known, on a grid with no exact record.
    Near,
    /// The simulation refuses the program, or the fit is refused.
    NoBody,
}

struct Said {
    line: String,
    kind: String,
    is: Is,
    posts: bool,
    /// It posts, it is not right by the simulation, and it is right for the picked block.
    for_the_pick: bool,
}

/// `floor`: of the vise. `steel`: its box. `bottom`: the lowest cut beside the jaws.
fn compare(r: &Metal, floor: Option<f64>, steel: Option<([f64; 3], [f64; 3])>, bottom: f64) -> Option<(Is, String)> {
    if let Some(z) = floor {
        let low = r.z()?.0;
        let is = if bottom < low + JAW - 0.01 || (z - low).abs() > r.known_to() { Is::Wrong } else { Is::Right };
        return Some((is, format!("the vise is {:.3} mm off", (z - low).abs())));
    }
    let (low, high) = steel?;
    let deep = r.depth(low, high);
    let grown = |by: f64| r.depth([low[0] - by, low[1] - by, low[2] - by], [high[0] + by, high[1] + by, high[2] + by]);
    let is = if deep > r.known_to() { Is::Wrong } else if r.known_to() > 0.01 && grown(r.known_to()) > 0.0 { Is::Near } else { Is::Right };
    Some((is, format!("{deep:.3} mm deep in the metal")))
}

fn vise(m: &mut Made) -> Result<f64, String> {
    let cmd = InsertVise::new(&m.w, &low_vise(JAW), Some(LAST), VisePlacement::FitStockTurned(0.0)).map_err(|e| e.to_string())?;
    let z = cmd.location().pos.z;
    m.h.execute(&m.w, cmd);
    Ok(z)
}

/// The first face goes 1 mm deeper, and each path is made again.
fn deeper(m: &mut Made) -> Option<()> {
    let (i, was) = *m.cuts.first()?;
    let mut p = face(was - 1.0);
    if let OpParams::Face { clearance_z, .. } = &mut p {
        *clearance_z = Height::fixed(80.0);
    }
    m.h.execute(&m.w, EditOperationParams::new(&m.w, &format!("Op{}", i + 1), p).ok()?);
    for (o, _) in camcraft_app::setup::operation_order(&m.w) {
        if let Ok(g) = GenerateOperation::new(&m.w, &o) {
            m.h.execute(&m.w, g);
        }
    }
    Some(())
}

/// Does the program come back to the machine of the vise, where it cut before? Then the setups of that machine alone do
/// not say which part is in the vise: the one that it cut there, or the one that comes from the other machine.
fn comes_back(m: &Made, setups: usize) -> bool {
    let here = |i: usize| on_the_machine_of_the_last(m, i, setups);
    m.cuts.iter().any(|(i, _)| here(*i) && (*i..setups).any(|k| !here(k)))
}

/// One job: what the post says, and what the metal says. `None`: the job cannot be made, on each build.
fn ask(seed: u64, odds: Option<[u64; 2]>) -> Option<Said> {
    let mut d = Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let n = 2 + usize::try_from(d.roll(4)).ok()?;
    let mut chain: Vec<Link> = (0..n).map(|i| link(&mut d, i == 0, odds)).collect();
    let last = chain.last_mut()?;
    let turned = !d.one_in(4);
    *last = Link { does: Does::Nothing, picked: (!turned).then_some(false), turned, block: None, ..*last };
    let way = [Way::After, Way::After, Way::Before, Way::Old, Way::Strap, Way::SoftJaw, Way::Seated, Way::Tight][usize::try_from(d.roll(8)).ok()?];
    let into_jaws = d.one_in(2) && matches!(way, Way::After | Way::Before | Way::Old);
    let place = [f64::from(u32::try_from(d.roll(11)).ok()?), f64::from(u32::try_from(d.roll(23)).ok()?)];
    // A strap over this box, and it is tagged before the first cut.
    let box_of = |raw: Option<Aabb>| {
        let (x, z) = (24.5 + place[0], raw.map_or(0.0, |r| r.min.z) - 1.3 + place[1] * 1.5);
        ([x, -5.0, z], [x + 30.0, 5.0, z + 0.6])
    };
    let mut strapped = None;
    let mut m = job(&chain, |m| {
        if way == Way::Strap {
            let (low, high) = box_of(setup_stock::carried_origin_stock(&m.w, Some(LAST)).map(|o| o.1));
            m.h.execute(&m.w, ImportModel::from_mesh("strap", cube(Point3::new(low[0], low[1], low[2]), Point3::new(high[0], high[1], high[2]))));
            m.h.execute(&m.w, TagFixture::new(&m.w, "strap", Some(LAST)).ok()?);
            strapped = Some((low, high));
        }
        Some(())
    })?;
    activate(&m.w, &mut m.h, LAST);
    let raw = setup_stock::carried_origin_stock(&m.w, Some(LAST)).map(|o| o.1);
    let kinds: Vec<String> = chain.iter().map(Link::kind).collect();
    let said = |is: Is, posts: bool, for_the_pick: bool, what: String, why: String| {
        let kind = format!("{way:?}{}", if into_jaws { " into the jaws" } else { "" });
        let why: String = why.chars().take(260).collect::<String>().replace('\n', " ");
        let what = if for_the_pick { format!("{what}, right for the picked block") } else { what };
        Some(Said { line: format!("JOB {seed} | {kind} | {} | {is:?} | posts {posts} | {what} | {why}", kinds.join(" > ")), kind, is, posts, for_the_pick })
    };
    // The steel: the Z of the vise, or the box of the strap.
    let mut floor = None;
    let mut steel = None;
    let mut bottom = f64::INFINITY;
    let mut fit = String::new();
    if way == Way::Tight {
        let (open, z) = ([53.72, 53.0, 50.0][usize::try_from(place[0] as u64 % 3).ok()?], raw?.min.z);
        let cmd = InsertVise::new(&m.w, &low_vise(JAW).with_opening(open), Some(LAST), VisePlacement::At(at(0.0, open * 0.5, z))).ok()?;
        m.h.execute(&m.w, cmd);
        // One jaw: the other one is the same, mirrored.
        steel = Some(([-20.0, open * 0.5, z], [20.0, open * 0.5 + 8.0, z + JAW]));
    } else if way == Way::Strap {
        steel = strapped;
    } else if matches!(way, Way::SoftJaw | Way::Seated) {
        let (low, high) = box_of(raw);
        // A block stands round its middle, and a soft jaw behind its face.
        let (a, y) = if way == Way::SoftJaw {
            (Accessory::SoftJaw { width: 30.0, height: 0.6, thickness: 10.0, spec: Default::default() }, -5.0)
        } else {
            (Accessory::Block { length: 30.0, width: 10.0, height: 0.6 }, 0.0)
        };
        m.h.execute(&m.w, InsertAccessory::new(&m.w, &a, Some(LAST), AccessoryPlacement::At(at(low[0] + 15.0, y, low[2]))).ok()?);
        steel = Some((low, high));
    } else {
        match vise(&mut m) {
            Ok(z) => floor = Some(z),
            Err(why) => {
                let metal = if Metal::of(&m).is_some() { ", the metal is known" } else if !comes_back(&m, n) && Metal::on_its_machine(&m, n).is_some() { ", the metal is known on its machine alone" } else { "" };
                return said(Is::NoBody, false, false, format!("the fit is refused{metal}"), why);
            }
        }
        let e = fixture::tagged(&m.w, Some(LAST)).first()?.1;
        // All digits: a job that was right keeps them.
        fit = format!(", fit {:?} {:?}", floor, fixture::def_of(&m.w, &e).and_then(|d| d.vise).map(|v| v.opening));
        if way == Way::Before {
            deeper(&mut m)?;
        }
        if way == Way::Old {
            let low = raw?.min.z;
            let name = fixture::tagged(&m.w, Some(LAST)).first()?.0.clone();
            let was = pose(&m.w, &name);
            m.h.execute(&m.w, MoveFixture::new(&m.w, &name, at(was.x, was.y, low)).ok()?);
            floor = Some(low);
        }
    }
    // The cut of the last setup: an outline to 1 mm over the real jaws or 1 mm into them; a hole beside a strap.
    let made = if steel.is_some() {
        let high = raw.map_or(29.0, |r| r.max.z);
        let hole = super::steel::hole(2.0, -20.0, (high, (HIGH + 0.5).max(high - 10.0)));
        CreateOperation::new(&m.w, "Cut", "DR-0400", SrcRef::Stock, hole)
    } else {
        let low = Metal::of(&m).and_then(|r| r.z()).map_or(floor.unwrap_or(0.0), |z| z.0);
        bottom = low + JAW + if into_jaws { -1.0 } else { 1.0 };
        let mut p = contour(HIGH, bottom);
        if let OpParams::Contour { clearance_z, retract_z, .. } = &mut p {
            (*clearance_z, *retract_z) = (Height::fixed(80.0), Height::fixed(70.0));
        }
        CreateOperation::new(&m.w, "Cut", TOOL, part(), p)
    };
    m.h.execute(&m.w, made.ok()?);
    let path = GenerateOperation::new(&m.w, "Cut").map(|g| m.h.execute(&m.w, g)).err().map(|e| e.to_string());
    super::steel::reviewed(&m.w, &mut m.h);
    // One file for each machine.
    let dir = tempfile::tempdir().ok()?;
    let post = posting::post_mounts(&m.w, &dir.path().join("a.nc")).err();
    // The metal of the program as it is posted.
    let (is, what) = match Metal::of(&m) {
        Some(r) => compare(&r, floor, steel, bottom)?,
        // The setups on the machine of the vise can have a body. That is no proof where the program comes back to it.
        None => match Metal::on_its_machine(&m, n).and_then(|r| compare(&r, floor, steel, bottom)) {
            Some((is, what)) if !comes_back(&m, n) => (is, format!("{what}, on its machine alone")),
            Some((is, _)) => (Is::NoBody, format!("no body, on its machine alone {is:?}")),
            None => (Is::NoBody, "no body".into()),
        },
    };
    let picked = chain.iter().rposition(|l| l.picked == Some(true)).filter(|_| post.is_none() && matches!(is, Is::Wrong | Is::NoBody));
    let for_the_pick = picked.and_then(|p| Metal::of_the_pick(&m, p, n)).and_then(|r| compare(&r, floor, steel, bottom)).is_some_and(|c| c.0 == Is::Right);
    said(is, post.is_none(), for_the_pick, what + &fit, path.or(post).unwrap_or_default())
}

fn run(seeds: std::ops::Range<u64>, odds: Option<[u64; 2]>) -> Vec<Said> {
    let next = std::sync::atomic::AtomicU64::new(seeds.start);
    let part = || {
        let mut out = Vec::new();
        while let Some(i) = Some(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)).filter(|i| *i < seeds.end) {
            out.extend(ask(i, odds));
        }
        out
    };
    std::thread::scope(|s| {
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get().min(16));
        let all: Vec<_> = (0..threads).map(|_| s.spawn(part)).collect();
        all.into_iter().flat_map(|t| t.join().unwrap_or_else(|e| std::panic::resume_unwind(e))).collect()
    })
}

/// Held for a reason that has nothing to do with the stock: such a job says nothing here.
fn beside_the_point(line: &str) -> bool {
    let no_path = line.contains("could not generate the toolpath") && !line.contains("that stock cannot be carried");
    no_path || ["needs review before posting", "no toolpath yet", "inputs moved since generation"].iter().any(|why| line.contains(why))
}

fn judge(seeds: std::ops::Range<u64>, odds: Option<[u64; 2]>) -> usize {
    let all = run(seeds, odds);
    let mut count: BTreeMap<(bool, String, Is, bool), usize> = BTreeMap::new();
    for s in &all {
        println!("{}", s.line);
        *count.entry((s.for_the_pick, s.kind.clone(), s.is, s.posts)).or_default() += 1;
    }
    for ((pick, kind, is, posts), n) in &count {
        println!("COUNT {}{kind}: {is:?}, posts {posts}: {n}", if *pick { "right for the picked block, " } else { "" });
    }
    let wrong: Vec<&str> = all.iter().filter(|s| s.posts && matches!(s.is, Is::Wrong | Is::NoBody) && !s.for_the_pick).map(|s| s.line.as_str()).collect();
    assert!(wrong.is_empty(), "{} of {} post, and the metal says no:\n{}", wrong.len(), all.len(), wrong.iter().take(12).copied().collect::<Vec<_>>().join("\n"));
    let refused: Vec<&str> = all.iter().map(|s| s.line.as_str()).filter(|l| l.contains("the fit is refused, the metal is known") && !NO_FIT.iter().any(|why| l.contains(why))).collect();
    assert!(refused.is_empty(), "{} fits are refused, and the metal is known:\n{}", refused.len(), refused.iter().take(12).copied().collect::<Vec<_>>().join("\n"));
    let beside: Vec<&str> = all.iter().map(|s| s.line.as_str()).filter(|l| beside_the_point(l)).collect();
    println!("COUNT held for a review or for no path: {} of {}", beside.len(), all.len());
    assert!(beside.len() * 50 <= all.len(), "{} of {} jobs say nothing of the stock:\n{}", beside.len(), all.len(), beside.iter().take(12).copied().collect::<Vec<_>>().join("\n"));
    let posted = all.iter().filter(|s| s.posts).count();
    let held = all.iter().filter(|s| !s.posts && s.is == Is::Wrong).count();
    assert!(posted * 20 > all.len() && held * 10 > all.len(), "{posted} posted and {held} held of {}", all.len());
    all.len()
}

#[test]
fn a_chain_posts_only_where_the_metal_says_so() {
    assert!(judge(0..400, None) > 200);
}

#[test]
#[ignore = "minutes of processor time: run it by hand after a change of the walk"]
fn many_chains_post_only_where_the_metal_says_so() {
    assert!(judge(1_000..7_000, None) > 3_000);
}

/// A pick in one of three setups, and one of two on another machine.
#[test]
#[ignore = "minutes of processor time: run it by hand after a change of the walk"]
fn chains_with_more_picks_and_machines() {
    assert!(judge(20_000..21_000, Some([3, 2])) > 400);
}
