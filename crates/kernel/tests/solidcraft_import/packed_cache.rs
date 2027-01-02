//! Cache format 12 (#10228): original box saved by SolidCraft 0.78.0.
//! Provenance: our own 10 x 8 x 6 mm box, made with `solidcraft-cli run`.

use camcraft_kernel::solidcraft::MAX_PART_BYTES;
use serde_json::json;

use super::{import, refused};
use crate::sc_util::{Parts, entries};

const BOX: &[u8] = include_bytes!("../../../../testdata/models/solidcraft_cache12_box.sc");

#[test]
fn cache_12_box_imports_with_its_geometry_and_face_names() {
    let imported = import(BOX).expect("the SolidCraft 0.78.0 box must import");
    assert_eq!(imported.app, "0.78.0");
    assert_eq!(imported.solid.name, "Body1");
    assert_eq!(imported.units, "mm");
    let measure = &imported.solid.measure;
    for (axis, size) in [10.0, 8.0, 6.0].into_iter().enumerate() {
        assert!(measure.min[axis].abs() < 1e-6, "min {:?}", measure.min);
        assert!(
            (measure.max[axis] - size).abs() < 1e-6,
            "max {:?}",
            measure.max
        );
    }
    assert!(
        (measure.volume - 480.0).abs() < 1e-6,
        "volume {}",
        measure.volume
    );
    assert_eq!(imported.solid.record.faces.len(), 6);
    assert!(imported.names_note.is_none(), "{:?}", imported.names_note);
    let names = imported.names.expect("native face names");
    assert_eq!(
        names.iter().map(|n| n.name.as_str()).collect::<Vec<_>>(),
        ["F1:+z", "F1:+y", "F1:-x", "F1:-y", "F1:+x", "F1:-z"]
    );
}

#[test]
fn cache_12_refuses_bad_digests_sizes_and_slices() {
    let fixture = Parts {
        entries: entries(BOX),
    };
    let mut changed = fixture.clone();
    let mut payload = changed.get("cache/bodies.bin");
    payload[0] ^= 1;
    changed.set("cache/bodies.bin", payload);
    refused("packed payload digest", &changed.build(), "payload digest");

    for (value, message) in [
        (json!(null), "invalid or missing unpacked byte count"),
        (json!(MAX_PART_BYTES + 1), "unpacked bodies exceed"),
        (json!(1), "packed repeat"),
        (json!(13_967), "do not match the unpacked byte count"),
    ] {
        let mut changed = fixture.clone();
        changed.manifest(|m| m["unpacked"] = value);
        refused("unpacked byte count", &changed.build(), message);
    }

    for (slice, message) in [
        (json!([0, 13_966, 0]), "slice is not two counts"),
        (json!([1, 13_966]), "overlap or leave gaps"),
        (json!([0, 13_967]), "a slice runs past"),
        (json!([0, 13_965]), "trailing data"),
    ] {
        let mut changed = fixture.clone();
        changed.manifest(|m| m["slices"][0] = slice);
        refused("unpacked slice", &changed.build(), message);
    }

    let mut changed = fixture.clone();
    changed.set("cache/bodies.bin", u64::MAX.to_le_bytes().to_vec());
    changed.rekey();
    refused(
        "repeat table length",
        &changed.build(),
        "packed repeat table runs past",
    );

    let mut changed = fixture;
    changed.manifest(|m| m["format"] = json!("solidcraft-model-cache/13"));
    refused(
        "inclined Rib or Web cache",
        &changed.build(),
        "not one this reader knows",
    );
}
