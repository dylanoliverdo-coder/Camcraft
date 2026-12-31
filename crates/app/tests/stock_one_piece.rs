//! #9632: one piece of metal has one material. The post is held where a setup cuts what an earlier
//! setup leaves behind and the two state different materials, also where nobody picked a source and the
//! hold is the same (#9854). Each other program is the one of
//! `main`, byte for byte: no command and no number changes.
//!
//! Gate map: covers app::stock_one_piece, app::commands
//! (piece_material, SetStockMaterial::of), app::posting (the gate kind
//! one_piece_two_materials, the warning one_piece_no_material).
//! Provenance: our own tests.

#[path = "stock_one_piece/random.rs"]
mod random;
#[path = "stock_one_piece/answers.rs"]
mod answers;
#[path = "stock_one_piece/held.rs"]
mod held;
#[path = "stock_one_piece/doors.rs"]
mod doors;
#[path = "stock_one_piece/cuts.rs"]
mod cuts;
#[path = "stock_one_piece/doc.rs"]
mod doc;
#[path = "stock_one_piece/jobs.rs"]
mod jobs;
#[path = "stock_one_piece/oracle.rs"]
mod oracle;
#[path = "stock_one_piece/law.rs"]
mod law;
#[path = "stock_one_piece/metal.rs"]
mod metal;
#[path = "stock_one_piece/table.rs"]
mod table;
#[path = "stock_one_piece/same_hold.rs"]
mod same_hold;
#[path = "stock_one_piece/same_hold_jobs.rs"]
mod same_hold_jobs;
#[path = "stock_one_piece/other_blocks.rs"]
mod other_blocks;
#[path = "stock_one_piece/strap.rs"]
mod strap;
#[path = "stock_one_piece/probe.rs"]
mod probe;
#[path = "stock_one_piece/rest.rs"]
mod rest;
#[path = "stock_one_piece/chains.rs"]
mod chains;
