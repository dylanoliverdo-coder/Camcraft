//! #7085: save and open use one size rule for a cache: the floor, the
//! expansion cap, the ceiling, and the exact boundary of each.
//! Provenance: our own pins over our own codec.

use super::*;

/// A cache JSON of `n` moves: one step that repeats, or a new point each time.
fn path(n: usize, varied: bool) -> PathDto {
    let moves: Vec<String> = (0..n)
        .map(|i| {
            let x = if varied { (i as f64 * 0.37).sin() * 50.0 } else { (i % 2) as f64 };
            format!(r#"{{"kind":"feed","from":[0.0,0.0,-1.0],"to":[{x},0.0,-1.0],"feed":600.0}}"#)
        })
        .collect();
    serde_json::from_str(&format!(r#"{{"moves":[{}],"warnings":[]}}"#, moves.join(","))).expect("path json")
}

/// A `cache_gz` payload whose JSON is `len` bytes: a small path, padded
/// with spaces.
fn payload(len: usize) -> String {
    let mut raw = serde_json::to_vec(&path(2, false)).expect("json");
    assert!(raw.len() <= len);
    raw.resize(len, b' ');
    let mut enc = GzEncoder::new(Vec::new(), Compression::default());
    enc.write_all(&raw).expect("gzip");
    encode_b64(&enc.finish().expect("gzip"))
}

fn refused(b64: &str, limits: Limits) -> bool {
    match decode_gz(b64, "Op", limits) {
        Ok(_) => false,
        Err(e) => {
            assert!(e.to_string().contains("decompressed size limit"), "{e}");
            true
        }
    }
}

#[test]
fn the_open_limit_is_the_floor_or_the_expansion_cap_under_the_ceiling() {
    assert_eq!(LIMITS.open_limit(0), 64 << 20);
    assert_eq!(LIMITS.open_limit(1 << 20), 64 << 20);
    assert_eq!(LIMITS.open_limit(10 << 20), 640 << 20);
    assert_eq!(LIMITS.open_limit(16 << 20), 1 << 30);
    assert_eq!(LIMITS.open_limit(32 << 20), 1 << 30, "the ceiling");
    assert_eq!(LIMITS.open_limit(usize::MAX), 1 << 30, "no overflow");
}

#[test]
fn open_reads_up_to_each_limit_and_not_one_byte_more() {
    // The ceiling binds: 1000 times any payload is far above 2000.
    let ceiling = Limits { floor: 100, expansion: 1000, ceiling: 2000 };
    assert!(!refused(&payload(2000), ceiling));
    assert!(refused(&payload(2001), ceiling));
    // The floor binds over a smaller cap and ceiling.
    let floor = Limits { floor: 2000, expansion: 1, ceiling: 1 };
    assert!(!refused(&payload(2000), floor));
    assert!(refused(&payload(2001), floor));
}

#[test]
fn save_refuses_a_cache_past_the_ceiling() {
    let dto = path(COMPRESS_THRESHOLD_MOVES + 1, true);
    let len = serde_json::to_vec(&dto).expect("json").len();
    let tight = Limits { floor: 0, expansion: 64, ceiling: len - 1 };
    let err = encode_cache(dto.clone(), "Op", tight).expect_err("past the ceiling");
    assert!(err.to_string().contains("'Op': the project is not saved"), "{err}");
    let fits = Limits { ceiling: len, ..tight };
    let (inline, gz) = encode_cache(dto.clone(), "Op", fits).expect("at the ceiling");
    assert!(inline.is_none());
    assert_eq!(decode_gz(&gz.expect("cache_gz"), "Op", fits).expect("opens"), dto);
}

#[test]
fn save_writes_inline_what_open_would_refuse_from_cache_gz() {
    let dto = path(COMPRESS_THRESHOLD_MOVES + 1, false);
    let strict = Limits { floor: 0, expansion: 2, ceiling: 1 << 30 };
    assert_eq!(encode_cache(dto.clone(), "Op", strict).expect("saves"), (Some(dto.clone()), None));
    let loose = Limits { expansion: 1000, ..strict };
    let (_, gz) = encode_cache(dto.clone(), "Op", loose).expect("saves");
    assert_eq!(decode_gz(&gz.expect("cache_gz"), "Op", loose).expect("opens"), dto);
}
