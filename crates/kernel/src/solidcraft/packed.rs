//! The format-12 model cache body stream (#10228).
//! Provenance: SolidCraft v0.78.0 `docs/design-container.md`, "Model cache".

use super::{MAX_PART_BYTES, refused};
use crate::KernelError;

fn read_count(bytes: &mut &[u8]) -> Result<usize, KernelError> {
    let invalid = || refused("model cache: invalid packed repeat count");
    let mut value = 0u64;
    for shift in (0..64).step_by(7) {
        let (&byte, rest) = bytes.split_first().ok_or_else(invalid)?;
        *bytes = rest;
        let bits = u64::from(byte & 0x7f);
        if shift == 63 && bits > 1 {
            return Err(invalid());
        }
        value |= bits << shift;
        if byte & 0x80 == 0 {
            return usize::try_from(value).map_err(|_| invalid());
        }
    }
    Err(invalid())
}

pub(super) fn unpack(payload: &[u8], unpacked_len: u64) -> Result<Vec<u8>, KernelError> {
    let size = usize::try_from(unpacked_len)
        .ok()
        .filter(|&n| n <= MAX_PART_BYTES)
        .ok_or_else(|| {
            refused(format!(
                "model cache: unpacked bodies exceed the {MAX_PART_BYTES}-byte limit"
            ))
        })?;
    let (header, raw) = payload
        .split_first_chunk::<8>()
        .ok_or_else(|| refused("model cache: truncated packed repeat table header"))?;
    let (mut repeats, mut literals) = usize::try_from(u64::from_le_bytes(*header))
        .ok()
        .and_then(|len| raw.split_at_checked(len))
        .ok_or_else(|| refused("model cache: packed repeat table runs past cache/bodies.bin"))?;

    let mut output = Vec::new();
    output.try_reserve_exact(size).map_err(|err| {
        refused(format!(
            "model cache: cannot reserve {size} unpacked bytes ({err})"
        ))
    })?;
    while !repeats.is_empty() {
        let before = read_count(&mut repeats)?;
        let mut count = read_count(&mut repeats)?;
        let back = read_count(&mut repeats)?;

        let (prefix, rest) = literals
            .split_at_checked(before)
            .filter(|_| before <= size - output.len())
            .ok_or_else(|| refused("model cache: packed repeat has an invalid literal length"))?;
        output.extend_from_slice(prefix);
        literals = rest;
        if count == 0 || count > size - output.len() {
            return Err(refused(
                "model cache: packed repeat has an invalid copy length",
            ));
        }
        let start = output
            .len()
            .checked_sub(back)
            .filter(|_| back != 0)
            .ok_or_else(|| {
                refused("model cache: packed repeat points outside the decoded bytes")
            })?;
        // An overlapping copy can read bytes it just wrote. Copy the
        // available prefix each time so a long repeat grows in chunks.
        while count > 0 {
            let take = count.min(output.len() - start);
            output.extend_from_within(start..start + take);
            count -= take;
        }
    }
    if literals.len() != size - output.len() {
        return Err(refused(
            "model cache: packed bodies do not match the unpacked byte count",
        ));
    }
    output.extend_from_slice(literals);
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::unpack;

    fn packed(repeats: &[u8], literals: &[u8]) -> Vec<u8> {
        let mut payload = (repeats.len() as u64).to_le_bytes().to_vec();
        payload.extend_from_slice(repeats);
        payload.extend_from_slice(literals);
        payload
    }

    #[test]
    fn unpack_preserves_literals_and_overlapping_copies() {
        let data = packed(&[2, 0x80, 1, 2, 1, 2, 3], b"ab!.");
        let expected = [b"ab".repeat(65), b"!ab.".to_vec()].concat();
        assert_eq!(unpack(&data, 134).expect("packed repeats"), expected);
        assert_eq!(
            unpack(&packed(&[], b"abc"), 3).expect("literal stream"),
            b"abc"
        );
    }

    #[test]
    fn unpack_refuses_malformed_repeat_table_entries() {
        let overflowing = [0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 2];
        for (repeat, message) in [
            (&[0, 0x80][..], "invalid packed repeat count"),
            (&overflowing[..], "invalid packed repeat count"),
            (&[2, 1, 1], "invalid literal length"),
            (&[1, 0, 1], "invalid copy length"),
            (&[1, 3, 1], "invalid copy length"),
            (&[1, 1, 0], "outside the decoded bytes"),
            (&[1, 1, 2], "outside the decoded bytes"),
        ] {
            let error = unpack(&packed(repeat, b"x"), 3).expect_err("malformed repeat");
            assert!(error.to_string().contains(message), "{repeat:?}: {error}");
        }
    }
}
