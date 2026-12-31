//! #8877: a setup that takes the block of the setup before it turns that block
//! with the part, and a fixture stands still. So the places of an operation on
//! the block cannot fit the two of them. Provenance: the pre-read of #9027 at
//! `df454571bf`, over the parent suite.
use super::turn_fixture_tag::{TURNS, ends, entity, notes, op_of, posts, slot_on_a_jaw};
use super::*;
use camcraft_app::commands::turn_places::{LOOSE, Places};
use camcraft_app::commands::{ActivateSetup, SetOperationSetup, SetSetupRelative, SetSetupStockSource};
use camcraft_app::schema::{Operation, OperationMeta};
use camcraft_app::setup_stock::{StockSource, uses_carried_stock};

/// Where Setup2 takes its block from.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Block {
    /// The block of Setup1, which the turn of a setup turns.
    Carried,
    /// Its own, which stands still with the jaw.
    Own,
    /// The block of Setup1, and Setup2 turns along with Setup1.
    Linked,
}

/// Each stock is made from the jaw, which has a tag. The Slot is on the stock.
/// It gets to a setup that holds the block differently by a paste, a change of
/// its setup, or a turn of its own setup or of the setup that has the block.
#[test]
fn an_operation_on_a_carried_block_asks_where_only_the_block_turns() {
    let mut bad = Vec::new();
    let mut rows = Vec::new();
    for block in [Block::Carried, Block::Own] {
        rows.extend(["move", "paste", "turn Setup2", "turn Setup1"].map(|way| (block, way)));
    }
    rows.push((Block::Linked, "turn Setup1"));
    for (block, way) in rows {
        let (world, mut h) = slot_on_a_jaw(true, [0.0; 3], 0.0);
        for setup in ["Setup1", "Setup2"] {
            h.execute(&world, ActivateSetup::new(&world, Some(setup)).expect("activate"));
            let shape = StockShape::FromModel { source: "jaw".into() };
            h.execute(&world, SetStock::new(&world, shape, Location::default()).expect("stock"));
        }
        let on_stock = Operation { src: SrcRef::Stock, ..op_of(&world, "Cut") };
        entity(&world, "Cut").entity_view(&world).set(on_stock.clone());
        entity(&world, "Cut").entity_view(&world).set(OperationMeta::default());
        if block == Block::Linked {
            h.execute(&world, SetSetupRelative::link(&world, "Setup2", "Setup1", [0.0; 3]).expect("link"));
        }
        // The Slot is in Setup2 before the turn, or it gets there after it.
        let first = way.starts_with("turn");
        if first {
            h.execute(&world, SetOperationSetup::new(&world, "Cut", Some("Setup2")).expect("Setup2"));
            assert!(notes(&world, "Cut").is_empty(), "{block:?} {way}: the two setups hold the jaw alike");
        }
        let turned = if way == "turn Setup1" { "Setup1" } else { "Setup2" };
        if block == Block::Own {
            // The own stock is a pick only after a turn: before it, it is the rule.
            h.execute(&world, AlignPartToSetup::angles(&world, "Setup2", TURNS[1]).expect("turn"));
            h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::Own).expect("own stock"));
            entity(&world, "Cut").entity_view(&world).set(OperationMeta::default());
        }
        let before = ends(&op_of(&world, "Cut"));
        h.execute(&world, AlignPartToSetup::angles(&world, turned, TURNS[0]).expect("turn"));
        assert_eq!(uses_carried_stock(&world, Some("Setup2")), block != Block::Own, "{block:?} {way}");
        let (got, said) = match way {
            "paste" => {
                let mut op = on_stock.clone();
                let copy = Places::copy(&world, &op);
                op.setup = Some("Setup2".into());
                let mut said = Vec::new();
                copy.place(&world, "Cut2", &mut op, &mut said).expect("place");
                (ends(&op), said)
            }
            _ => {
                if !first {
                    h.execute(&world, SetOperationSetup::new(&world, "Cut", Some("Setup2")).expect("Setup2"));
                }
                (ends(&op_of(&world, "Cut")), notes(&world, "Cut"))
            }
        };
        let want: &[&str] = if block == Block::Carried { &[LOOSE] } else { &[] };
        let back = way == "paste" || h.undo(&world) && notes(&world, "Cut").is_empty() && h.redo(&world) && notes(&world, "Cut") == said;
        let post = if way == "paste" { Err("not read".to_owned()) } else { posts(&world, &mut h) };
        if !(said == want && got == before && back && (want.is_empty() || post.is_err())) {
            bad.push(format!("{block:?} {way}: {before:?} to {got:?}, {said:?}, undo/redo={back}, post={:?}", post.map(|_| "posts")));
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}
