## #10228 - Read packed bodies in SolidCraft cache format 12

CamCraft decodes format 12 inside its existing SolidCraft cache reader. It
checks the stored payload digest and caps the unpacked size at the existing
256 MiB body limit. The decoded bytes pass through the same slice, B-rep and
face-name checks that protect native import and linked updates.

The release fixture is an original 10 × 8 × 6 mm box made with
`solidcraft-cli 0.78.0`. The second save changes its length to 11 mm on the
same timeline feature. The new cache holds the same native B-rep record type
as format 10, so the fix adds the body stream decoder at the container
boundary. Sending the design through STEP would lose the native file link.

Formats 8 and 10 keep their existing body storage. Format 13 includes an
inclined Rib or Web capability and remains outside this change. Supporting
it later requires a separate compatibility check against a released fixture.
