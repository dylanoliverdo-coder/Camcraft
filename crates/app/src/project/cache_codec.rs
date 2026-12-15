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

/// Decompression cap for a single `cache_gz` payload (64 MiB) to guard against
/// corrupt or crafted gzip bombs.
const MAX_DECOMPRESSED_BYTES: usize = 64 * 1024 * 1024;

/// Compress large `OperationDto::cache` payloads in `file` into `cache_gz`.
pub(super) fn compress_file(file: &mut super::ProjectFile) -> Result<(), ProjectError> {
    for dto in &mut file.entities {
        if let Some(op) = dto.operation.as_mut()
            && let Some(cache) = op.cache.take()
        {
            let (inline, gz) = encode_cache(cache)?;
            op.cache = inline;
            op.cache_gz = gz;
        }
    }
    Ok(())
}

/// Encode `dto` inline when small, or gzipped base64 in `cache_gz` when large.
pub(super) fn encode_cache(dto: PathDto) -> Result<(Option<PathDto>, Option<String>), ProjectError> {
    if dto.moves.len() <= COMPRESS_THRESHOLD_MOVES {
        return Ok((Some(dto), None));
    }
    let raw = serde_json::to_vec(&dto).map_err(|e| corrupt(e.to_string()))?;
    let mut enc = GzEncoder::new(Vec::new(), Compression::default());
    enc.write_all(&raw).map_err(|e| corrupt(e.to_string()))?;
    let gz = enc.finish().map_err(|e| corrupt(e.to_string()))?;
    Ok((None, Some(encode_b64(&gz))))
}

/// Decode either `op.cache` or `op.cache_gz`. Refuses if both are set or corrupt.
pub(super) fn decode_cache(op: &OperationDto, name: &str) -> Result<Option<PathDto>, ProjectError> {
    match (&op.cache, &op.cache_gz) {
        (Some(_), Some(_)) => Err(corrupt(format!("'{name}' has both cache and cache_gz"))),
        (Some(c), None) => Ok(Some(c.clone())),
        (None, Some(b64)) => {
            let gz = decode_b64(b64).map_err(|e| corrupt(format!("'{name}' bad cache_gz base64: {e}")))?;
            let mut dec = GzDecoder::new(&gz[..]);
            let mut raw = Vec::new();
            dec.by_ref()
                .take((MAX_DECOMPRESSED_BYTES + 1) as u64)
                .read_to_end(&mut raw)
                .map_err(|e| corrupt(format!("'{name}' bad cache_gz gzip: {e}")))?;
            if raw.len() > MAX_DECOMPRESSED_BYTES {
                return Err(corrupt(format!("'{name}' cache_gz exceeds decompressed size limit")));
            }
            let dto: PathDto = serde_json::from_slice(&raw)
                .map_err(|e| corrupt(format!("'{name}' bad cache_gz json: {e}")))?;
            Ok(Some(dto))
        }
        (None, None) => Ok(None),
    }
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
