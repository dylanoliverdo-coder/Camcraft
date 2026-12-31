//! #8281: which source files write what an anchored origin depends on. The
//! commands that change the stock a setup reads, or the block itself, each ask
//! `WcsFollow` where the origins go; a writer that is not on these lists has
//! not been looked at.
//! Provenance: our own tests over our own source tree.
//!
//! Gate map (#8281): covers app::commands (the writers of `SetupDef` and
//! `StockDef`), app::commands::turn_places, app::my_tools.

use std::path::{Path, PathBuf};

use camcraft_app::commands::{Command, CreateSetup, History, ImportModel, MoveFixture, SetStock, SetWcsOrigin, TagFixture};
use camcraft_app::geometry::{IDENTITY_Q, Point3, cube};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::{model, setup, wcs_stock_anchor};

fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).expect("a source folder").flatten() {
        let p = e.path();
        if p.is_dir() { files(&p, out) } else if p.extension().is_some_and(|x| x == "rs") { out.push(p) }
    }
}

/// (`crate/path`, the text without its test module) of each source file.
fn sources() -> Vec<(String, String)> {
    let crates = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut out = Vec::new();
    for krate in ["app", "ui"] {
        let root = crates.join(krate).join("src");
        let mut all = Vec::new();
        files(&root, &mut all);
        for p in all {
            let name = format!("{krate}/{}", p.strip_prefix(&root).expect("under src").display().to_string().replace('\\', "/"));
            if !name.contains("test") {
                let text = std::fs::read_to_string(&p).expect("a source file");
                out.push((name, text.split("#[cfg(test)]\nmod tests {").next().unwrap_or_default().to_owned()));
            }
        }
    }
    out.sort();
    out
}

/// The writers of the four `SetupDef` fields that the choice of the stock is
/// read from. A new one must ask `WcsFollow` where the origins go (or show
/// that it changes no stock, as the setup order does), then join this list.
#[test]
fn the_writers_of_the_stock_choice_are_known() {
    let mut found = Vec::new();
    for (name, text) in sources() {
        for field in ["part_alignment", "relative_to", "stock_source", "order"] {
            // Many things have an order: that one is read on a setup only.
            let writes = if field == "order" { "def.order = ".to_owned() } else { format!(".{field} = ") };
            if text.contains(&writes) {
                found.push(format!("{name}: {field}"));
            }
        }
    }
    let known = [
        "app/commands/operation/setup_order.rs: order",
        "app/commands/setup_align.rs: part_alignment",
        "app/commands/setup_relative.rs: relative_to",
        "app/commands/setup_stock.rs: stock_source",
    ];
    assert_eq!(found, known);
}

/// The writers of a stock's shape. Each holds a `WcsFollow`, or writes a stock
/// that no origin is anchored on yet (a new setup, a file), or puts back what
/// a delete took (its undo brings the origin and the anchor back too).
#[test]
fn the_writers_of_a_stock_are_known() {
    let found: Vec<_> = sources().into_iter().filter(|(_, t)| t.contains("set(StockDef")).map(|(n, _)| n).collect();
    let known = [
        "app/commands/delete_entity.rs",
        "app/commands/move_model.rs",
        "app/commands/set_stock.rs",
        "app/commands/setup.rs",
        "app/commands/setup_align.rs",
        "app/project/stock_apply.rs",
    ];
    assert_eq!(found, known);
}

/// Two writers that came with `main` 78503845ff. `turn_places` writes the
/// operations and the pattern folders of a move or a turn, whose command asks
/// where the origins go, and (`BodyMoves`) the pose of a body with the fixture
/// tag, which moves no stock (the next test). `my_tools` writes the user's tool file and reads it in
/// an empty world. Neither writes a setup, a stock or a work zero.
#[test]
fn turn_places_and_my_tools_write_no_stock() {
    let mut seen = 0;
    for (name, text) in sources() {
        if !name.starts_with("app/commands/turn_places") && name != "app/my_tools.rs" {
            continue;
        }
        seen += 1;
        for write in ["SetupDef", "set(StockDef", "set_facets(", "set_transform(", "set(Location", "WcsStockAnchor", "SetStock::", "SetWcsOrigin::"] {
            let fixtures = usize::from(name.ends_with("turn_places/body_moves.rs") && write == "set_transform(");
            assert_eq!(text.matches(write).count(), fixtures, "{name}: {write}");
        }
    }
    assert!(seen >= 9, "the files are where they were: {seen}");
}

/// The body that a stock was made from gets the fixture tag and moves
/// (`turn_places::BodyMoves`): the stock stays, so its origin stays too.
#[test]
fn a_moved_body_with_the_fixture_tag_moves_no_origin() {
    let (w, mut h) = (camcraft_app::world::new_world(), History::default());
    h.execute(&w, ImportModel::from_mesh("jaw", cube(Point3::ZERO, Point3::new(60.0, 40.0, 20.0))));
    h.execute(&w, CreateSetup::new(&w, Some("A"), None).expect("A"));
    h.execute(&w, SetStock::new(&w, StockShape::FromModel { source: "jaw".into() }, Location::default()).expect("stock"));
    h.execute(&w, SetWcsOrigin::on_stock_point(&w, Some("A"), [0, 0, 2], IDENTITY_Q).expect("corner"));
    h.execute(&w, TagFixture::new(&w, "jaw", None).expect("tag"));
    let read = || {
        let at = model::transform_of(&w, &setup::wcs_entity(&w, Some("A")).expect("WCS")).expect("placed").pos;
        let b = model::stock_world_aabb_for(&w, Some("A")).expect("a stock");
        ([at.x, at.y, at.z], [b.min.x, b.min.y, b.max.z])
    };
    let before = read();
    assert_eq!(before, ([0.0, 0.0, 20.0], [0.0, 0.0, 20.0]));
    let to = Location { pos: Point3::new(35.0, 0.0, 5.0), ..Location::default() };
    let command = MoveFixture::new(&w, "jaw", to).expect("move the jaw");
    command.apply(&w);
    assert_eq!(model::transform_of(&w, &model::find_by_name(&w, "jaw").expect("jaw")).expect("placed").pos.x, 35.0);
    assert_eq!(read(), before);
    assert!(wcs_stock_anchor::of_setup(&w, Some("A")).is_some());
}
