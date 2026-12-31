//! The jobs of #9854 as data: a setup in the same hold that nobody gave a stock source.
//! Provenance: our own tests.

use camcraft_app::tools::WorkMaterial;

use super::doc::*;

/// Brass on Setup1 and a Face; Setup2 is a copy of it with a deeper Face, and nobody picks a
/// source. Then steel is picked on the stock of Setup1.
pub fn copy_in_the_same_hold() -> Doc {
    let mut d = Doc::blocks(&[BRASS]);
    d.face_to(1, Some(19.0));
    d.setup(Some(1));
    d.face_to(2, Some(18.0));
    d.material(1, STEEL);
    d
}

/// Two blocks in the same hold, steel and brass, set by hand. Nobody picks a source.
pub fn second_block(dz: f64, x: f64) -> Doc {
    let mut d = Doc::blocks(&[STEEL]);
    d.setup(None);
    d.block_at(2, dz, x);
    d.material(2, BRASS);
    d.face_to(1, Some(19.0));
    d.face_to(2, Some(dz - 2.0));
    d
}

/// Setup3 is a copy of Setup2, which takes over what Setup1 leaves behind. Then brass is
/// picked in Setup3.
pub fn copy_of_the_second() -> Doc {
    let mut d = Doc::blocks(&[STEEL]);
    d.face_to(1, Some(19.0));
    d.setup(Some(1));
    d.takes(2);
    d.face_to(2, Some(18.0));
    d.setup(Some(2));
    d.face_to(3, Some(17.0));
    d.material(3, BRASS);
    d
}

/// Three blocks of three metals in the same hold. Nobody picks a source.
pub fn three_metals() -> Doc {
    let mut d = Doc::blocks(&[STEEL, BRASS, Some(WorkMaterial::Copper)]);
    (1..=3).for_each(|i| d.face(i));
    d
}

/// Each job with its name, as it is, from its file, and with an own stock for each setup.
pub fn add(job: &mut impl FnMut(&str, Doc)) {
    for (name, make) in [
        ("a copy in the same hold", copy_in_the_same_hold as fn() -> Doc),
        ("an equal second block by hand", || second_block(20.0, 0.0)),
        ("a higher second block", || second_block(30.0, 0.0)),
        ("a second block beside the first one", || second_block(20.0, 100.0)),
        ("Setup3 is a copy of Setup2", copy_of_the_second),
        ("three metals in one hold", three_metals),
    ] {
        job(name, make());
        job(&format!("{name}, saved and opened"), Doc::open(&make().text()));
        let mut d = make();
        d.own(2);
        d.own(3);
        job(&format!("{name}, each its own stock"), d);
    }
    let mut d = copy_in_the_same_hold();
    d.material(2, STEEL);
    job("a copy in the same hold, the same material", d);
    let mut d = copy_in_the_same_hold();
    d.material(2, None);
    job("a copy in the same hold, its material is gone", d);
}
