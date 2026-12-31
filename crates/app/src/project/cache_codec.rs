//! Gzip + base64 encoding for large `OperationDto::cache` payloads (#5574).
//! Small caches stay inline as `cache` JSON; larger caches encode into
//! `cache_gz` while `open` accepts both formats seamlessly.
//! Provenance: gzip per RFC 1952 (via flate2), base64 per RFC 4648.

use std::io::{Read, Write};

use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;

use super::{corrupt, OperationDto, PathDto, ProjectError};

/// Above this move count, `cache` is gzip-compressed into `cache_gz`.
pub const COMPRESS_THRESHOLD_MOVES: usize = 5_000;

/// The size limits of one cache's JSON, in bytes (#7085). `open` reads a
/// `cache_gz` payload of `gz` compressed bytes only if its JSON is at most
/// `floor`, or at most `expansion` times `gz` and at most `ceiling`. The
/// limits guard against a crafted or corrupt gzip stream that expands
/// without bound. Save uses the same limits, so every file that saves opens.
#[derive(Clone, Copy, Debug)]
struct Limits {
    floor: usize,
    expansion: usize,
    ceiling: usize,
}

/// The limits that save and open use.
/// - `floor`, 64 MiB: every payload up to it opens, as before #7085.
/// - `expansion`, 64: a toolpath's JSON compresses about 5 to 15 times; a
///   gzip bomb expands by hundreds of times.
/// - `ceiling`, 1 GiB: about 9 million moves of a 3D Finish (about 116
///   bytes each). One measured 3D Finish of 645 000 moves took 27 minutes
///   and more than 48 GB of memory to generate, so a sensible path stays
///   far below it. Save refuses a larger cache by name.
const LIMITS: Limits = Limits { floor: 64 << 20, expansion: 64, ceiling: 1 << 30 };

impl Limits {
    /// The largest JSON that `open` reads from `gz_len` compressed bytes.
    fn open_limit(self, gz_len: usize) -> usize {
        self.floor.max(gz_len.saturating_mul(self.expansion).min(self.ceiling))
    }
}

/// Compress large `OperationDto::cache` payloads in `file` into `cache_gz`.
pub(super) fn compress_file(file: &mut super::ProjectFile) -> Result<(), ProjectError> {
    for dto in &mut file.entities {
        if let Some(op) = dto.operation.as_mut()
            && let Some(cache) = op.cache.take()
        {
            let (inline, gz) = encode_cache(cache, &dto.name, LIMITS)?;
            op.cache = inline;
            op.cache_gz = gz;
        }
    }
    Ok(())
}

/// Encode `dto` inline when small, or gzipped base64 in `cache_gz` when large.
/// A cache that `open` would refuse from `cache_gz` (it expands past the
/// expansion cap) stays inline. A cache past the ceiling is refused.
fn encode_cache(dto: PathDto, name: &str, limits: Limits) -> Result<(Option<PathDto>, Option<String>), ProjectError> {
    if dto.moves.len() <= COMPRESS_THRESHOLD_MOVES {
        return Ok((Some(dto), None));
    }
    let raw = serde_json::to_vec(&dto).map_err(|e| corrupt(e.to_string()))?;
    if raw.len() > limits.ceiling {
        return Err(corrupt(format!(
            "'{name}': the project is not saved. Its toolpath is {} MiB of path data, more than \
             the {} MiB that a project file holds for one operation. Split the operation, or \
             use a larger tolerance or stepover",
            raw.len() >> 20,
            limits.ceiling >> 20
        )));
    }
    let mut enc = GzEncoder::new(Vec::new(), Compression::default());
    enc.write_all(&raw).map_err(|e| corrupt(e.to_string()))?;
    let gz = enc.finish().map_err(|e| corrupt(e.to_string()))?;
    if raw.len() > limits.open_limit(gz.len()) {
        return Ok((Some(dto), None));
    }
    Ok((None, Some(encode_b64(&gz))))
}

/// Decode either `op.cache` or `op.cache_gz`. Refuses if both are set or corrupt.
pub(super) fn decode_cache(op: &OperationDto, name: &str) -> Result<Option<PathDto>, ProjectError> {
    match (&op.cache, &op.cache_gz) {
        (Some(_), Some(_)) => Err(corrupt(format!("'{name}' has both cache and cache_gz"))),
        (Some(c), None) => Ok(Some(c.clone())),
        (None, Some(b64)) => decode_gz(b64, name, LIMITS).map(Some),
        (None, None) => Ok(None),
    }
}

/// Decode one `cache_gz` payload, refused past `limits` (#7085).
fn decode_gz(b64: &str, name: &str, limits: Limits) -> Result<PathDto, ProjectError> {
    let gz = decode_b64(b64).map_err(|e| corrupt(format!("'{name}' bad cache_gz base64: {e}")))?;
    let limit = limits.open_limit(gz.len());
    let mut dec = GzDecoder::new(&gz[..]);
    let mut raw = Vec::new();
    dec.by_ref()
        .take((limit as u64).saturating_add(1))
        .read_to_end(&mut raw)
        .map_err(|e| corrupt(format!("'{name}' bad cache_gz gzip: {e}")))?;
    if raw.len() > limit {
        return Err(corrupt(format!(
            "'{name}' cache_gz exceeds decompressed size limit ({limit} bytes for {} compressed \
             bytes)",
            gz.len()
        )));
    }
    serde_json::from_slice(&raw).map_err(|e| corrupt(format!("'{name}' bad cache_gz json: {e}")))
}

fn encode_b64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as usize;
        let b1 = chunk.get(1).copied().unwrap_or(0) as usize;
        let b2 = chunk.get(2).copied().unwrap_or(0) as usize;
        out.push(TABLE[b0 >> 2] as char);
        out.push(TABLE[((b0 & 0x03) << 4) | (b1 >> 4)] as char);
        out.push(if chunk.len() > 1 { TABLE[((b1 & 0x0f) << 2) | (b2 >> 6)] as char } else { '=' });
        out.push(if chunk.len() > 2 { TABLE[b2 & 0x3f] as char } else { '=' });
    }
    out
}

fn decode_b64(s: &str) -> Result<Vec<u8>, &'static str> {
    let clean: Vec<u8> = s.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if !clean.len().is_multiple_of(4) {
        return Err("invalid base64 length");
    }
    let val = |b: u8| -> Option<u8> {
        match b {
            b'A'..=b'Z' => Some(b - b'A'),
            b'a'..=b'z' => Some(b - b'a' + 26),
            b'0'..=b'9' => Some(b - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    };
    let mut out = Vec::with_capacity(clean.len() * 3 / 4);
    let (chunks, _) = clean.as_chunks::<4>();
    for (idx, chunk) in chunks.iter().enumerate() {
        let is_last = idx + 1 == chunks.len();
        let a = val(chunk[0]).ok_or("invalid base64 byte")?;
        let b = val(chunk[1]).ok_or("invalid base64 byte")?;
        out.push((a << 2) | (b >> 4));
        if chunk[2] == b'=' {
            if !is_last || chunk[3] != b'=' {
                return Err("non-canonical base64 padding");
            }
        } else {
            let c = val(chunk[2]).ok_or("invalid base64 byte")?;
            out.push((b << 4) | (c >> 2));
            if chunk[3] == b'=' {
                if !is_last {
                    return Err("non-canonical base64 padding");
                }
            } else {
                let d = val(chunk[3]).ok_or("invalid base64 byte")?;
                out.push((c << 6) | d);
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
#[path = "cache_codec_tests.rs"]
mod tests;
