//! #10010: no cut that the simulation counts comes before the picked block. Setup1 is empty, or it has a probe, a Face
//! that is off, or a Face that cuts at the other copies of its folder only. Setup2 has its own stock picked, 40 deep
//! and empty, Setup3 is empty too, and Setup4 takes the part over with steel beside those 40 mm.
//!
//! The program starts on the whole block of Setup3 then: `held_stock_begins::from` looks for a pick only behind a cut
//! that counts, so there is no start at the picked block. The steel stands in the metal, and each job is held.
//! `main` and the build before the clip was read say the same.
//! Provenance: our own fixtures.

use super::steel::{Job, answer, block_at, boxed, chain, face_in, slab, takes, turned};
use super::*;
use camcraft_app::accessory::jaw::JawSpec;
use camcraft_app::accessory::nest::{Nest, NestShape};
use camcraft_app::commands::{CreatePatternFolder, SetPatternInstanceEnabled};
use camcraft_app::schema::{PatternKind, PatternOrder};

const FIRST: [&str; 4] = ["empty", "probe", "off", "beside"];
const THIRD: [&str; 3] = ["copy", "equal", "higher"];
const STEEL: [&str; 4] = ["vise", "block", "parallels", "nest"];

fn job(first: &str, third: &str, steel: &str) -> Job {
    let mut j = chain(4, slab([30.0, 18.0], 0.0, 24.0), RAW);
    turned(&mut j, "Setup4");
    match first {
        "probe" => {
            let tool = catalog().into_iter().find(|(n, _)| *n == "PRB-0400").map(|(_, t)| t).expect("tool");
            j.1.execute(&j.0, AddTool::new(&j.0, "PRB-0400", tool).expect("tool"));
            activate(&j.0, &mut j.1, "Setup1");
            let mut p = KindInfo::ALL.iter().position(|k| k.label == "Probe").map(seed_params).expect("a probe kind");
            let OpParams::Probe { target, clearance_z, .. } = &mut p else { panic!("a probe") };
            (*target, *clearance_z) = ([0.0, 0.0, 29.0], Height::fixed(60.0));
            j.1.execute(&j.0, CreateOperation::new(&j.0, "Probe", "PRB-0400", SrcRef::Stock, p).expect("a probe"));
        }
        "off" | "beside" => face_in(&mut j, "Setup1", "Top", 27.0),
        _ => {}
    }
    if first == "off" {
        j.1.execute(&j.0, EditOperationParams::with_suppressed(&j.0, "Top", true).expect("off"));
    }
    if first == "beside" {
        let row = PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 2, spacing: 200.0 };
        let folder = CreatePatternFolder::new(&j.0, &row, PatternOrder::ByTool, &["Top".to_owned()]).expect("a folder");
        let key = folder.name().to_owned();
        j.1.execute(&j.0, folder);
        j.1.execute(&j.0, SetPatternInstanceEnabled::new(&j.0, &key, 1, false).expect("copy 1"));
    }
    block_at(&mut j, "Setup2", boxed(64.0, 40.0, 29.0), 0.0);
    assert!(pick(&j.0, &mut j.1, "Setup2", StockSource::Own));
    match third {
        "equal" => block_at(&mut j, "Setup3", RAW, 0.0),
        "higher" => block_at(&mut j, "Setup3", boxed(64.0, 53.72, 35.0), 0.0),
        _ => {}
    }
    takes(&mut j, "Setup4");
    let put = |h: &mut History, a: &Accessory, to: Location| h.execute(&j.0, InsertAccessory::new(&j.0, a, Some("Setup4"), AccessoryPlacement::At(to)).expect("steel"));
    match steel {
        "vise" => {
            let cmd = InsertVise::new(&j.0, &low_vise(12.0).with_opening(40.0), Some("Setup4"), VisePlacement::At(at(0.0, 20.0, -5.0))).expect("a vise");
            j.1.execute(&j.0, cmd);
        }
        "block" => put(&mut j.1, &Accessory::Block { length: 20.0, width: 10.0, height: 8.0 }, at(0.0, 25.5, 2.0)),
        "parallels" => put(&mut j.1, &Accessory::Parallels { height: 8.0, thickness: 5.0, length: 60.0, spacing: 41.0 }, at(0.0, 0.0, 2.0)),
        _ => {
            let bore = Nest { shape: NestShape::Circle { diameter: 4.0, centre: [0.0, 14.0] }, depth: 2.0, clearance: 0.0 };
            let nest = Accessory::SoftJaw { width: 60.0, height: 20.0, thickness: 20.0, spec: JawSpec { nest: Some(bore), ..JawSpec::default() } };
            put(&mut j.1, &nest, at(0.0, 21.0, -5.0));
        }
    }
    super::steel::reviewed(&j.0, &mut j.1);
    activate(&j.0, &mut j.1, "Setup4");
    op(&j.0, &mut j.1, "Last", part(), contour(24.0, 10.0));
    again(&j.0, &mut j.1);
    j
}

#[test]
fn steel_beside_a_picked_block_with_no_cut_before_it() {
    for first in FIRST {
        for third in THIRD {
            for steel in STEEL {
                let (world, _h) = job(first, third, steel);
                let job = format!("{first} {third} {steel}");
                let body = setup_stock::incoming(&world, "Setup4").expect("a body");
                let low = if third == "higher" { -11.0 } else { -5.0 };
                assert!(near(body.max[1], 26.86) && near(body.min[1], -26.86) && near(body.min[2], low) && near(body.max[2], 24.0), "{job}: {:?} {:?}", body.min, body.max);
                // The rest chain reads the stock too where the block of Setup3 is higher, or Setup1 has a cut.
                let seat = if steel == "vise" { "off the stock" } else { "in the uncut stock" };
                let expect = if third == "higher" || first == "beside" { format!("in the carried stock, {seat}") } else { seat.to_owned() };
                assert_eq!(answer(&world), expect, "{job}");
                let held = seat_check::findings(&world).iter().filter(|f| f.setup == "Setup4" && f.level == Level::Hold).count();
                assert_eq!(held, 1, "{job}");
                assert!(posting::post_setup_unwritten(&world).is_err(), "{job}");
            }
        }
    }
}
