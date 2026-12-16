## #7085 - A project file that saves also opens: one size rule for a cache, with a ceiling

**What was decided.** Save and open use one rule for the JSON of one
operation cache (`cache_codec::LIMITS`). A `cache_gz` payload of G
compressed bytes opens if its JSON is at most 64 MiB, or at most 64 times
G and at most 1 GiB. Save writes a cache inline in `cache` when its gzip
stream would pass the 64-times cap (a very regular path), and save
refuses, by name, a cache whose JSON is more than 1 GiB. Thus every file
that save writes is a file that `open` reads.

**Why.** The old rule was a fixed 64 MiB cap on open (the #5902 review:
a small crafted or corrupt file must not expand without bound). Save did
not know about the cap. A long 3D Finish at a fine tolerance has a cache
JSON above 64 MiB (on a self-made test bar, 644 606 moves and 71.1 MiB).
Save wrote it, and `open` refused the file as malformed.

- The floor (64 MiB) keeps every file that opened before this change
  openable.
- The cap (64 times G) separates real paths from bombs. A toolpath's JSON
  compresses about 5 to 15 times (measured: 12.2 times for the 3D Finish
  above, 5.7 times for the wavy test path). A gzip bomb expands by
  hundreds of times (the existing bomb pin: 220 times; one repeated byte
  at the best level: about 1000 times).
- The ceiling (1 GiB) bounds one cache in absolute terms. Without it, a
  crafted 133 MB file opened with a 6.5 GB peak under the 64-times rule
  alone. With the ceiling it is refused at a 1.4 GB peak. 1 GiB is about
  9.3 million moves of the 3D Finish above (116 bytes each). That path of 644 606 moves took 27
  minutes and more than 48 GB of memory to generate, so a sensible path
  stays far below the ceiling.

Memory on open, said plainly: one cache is now at most 1 GiB of JSON (plus
its parsed path). The 64 MiB floor applies to each cache, so a small file
with many floor-size caches can still make `open` hold much more than its
own size (8 caches: a 2.8 MB file, about 1.2 GB). That is the same on
`main` before this change.

**Considered and dropped.**
- A larger fixed cap: a bigger part crosses it again.
- The 64-times cap without a ceiling: a large crafted file can ask for
  many gigabytes in one cache.
- A budget for all caches of one file: it needs a state passed through
  `validate.rs` and `apply.rs`, which are at or past the 400-line limit.
- Refuse bytes after the gzip member, so that G is the true compressed
  size: it does not change the bound, and the ceiling covers the case.
- Streaming the gzip stream into the JSON parser: it saves one buffer,
  but it does not bound the parsed path.

**Cost.**
- An inline cache is pretty-printed into the project file. A very regular
  path above 64 MiB (1 000 000 moves back and forth along one line) now
  saves as a large file (293 MB) that opens, where before it saved
  small and did not open. Real paths stay in `cache_gz`.
- A cache above 1 GiB of JSON cannot be saved. The user gets the reason
  and can split the operation or use a larger tolerance or stepover.
- Older builds: a `cache_gz` cache above 64 MiB that this build writes is
  refused by v0.31.0 with the same message as before. An inline cache
  opens in every build.
- The rule is three constants in `LIMITS`.
