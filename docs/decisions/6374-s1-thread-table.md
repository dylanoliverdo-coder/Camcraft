## #6374 S1 - thread tables and the one tap-drill rule

**What was decided.** `crates/tools/src/thread_table.rs` (with `thread_table_un.rs` and `thread_table_fit.rs`) holds the ISO 261 metric sizes, the full UNC and UNF table with the class 2B minor limits and the inch tap drills, `minor_band`, the callout `label`, `tap_drill` and `fit`. `td1_6h` moved here from `tap_pair.rs` with its four tests; `tap_pair.rs` only imports it. No caller changes behaviour.

1. **One tap-drill rule** (the feature owner's Q3): the table value when the size is a metric or inch row, else D - P rounded down to 0.05 mm and, when that is under D1, up to the next 0.05 mm. The drill must lie in the minor band (6H, or 2B for an inch row) or the thread is refused. A pitch under 0.2 mm or over 6.0 mm is refused by name.
2. **UNC and UNF are recognised in full** (Q4), with inch tap drills, inch labels ("1/4-20 UNC", "No.10-32 UNF", " LH") and the 2B band.
3. **A name needs one row.** The pitch, the major and the minor must all agree with exactly one row. Two agreeing rows (M5x0.8 and No.10-32 UNF on a short fit) give `Ambiguous` and no name.
4. **No unit anywhere.** `fit` and `tap_drill` take millimetres only. A test runs each measurement as a millimetre model and as an inch model.

**Sources.** ISO 68-1, 261, 724, 965-1, 2306 and ASME B1.1 (class 2B internal thread minor diameter limits, as the standard prints them), and the number, letter and fraction drills of general machinist handbooks. No vendor table is copied.

**Rows left out, and one change.**
- No.5-44 UNF, No.12-28 UNF and 1-12 UNF are not rows: the 2B table that was read gave no limits for them. They are not recognised, so they read as "no standard" (never a wrong name). They can be added with their limits.
- 9/16-18 UNF: the handbook drill 33/64 (0.5156 in) is 0.0006 in above the printed 2B maximum (0.515 in). 5/8-18 UNF: 37/64 (0.5781 in) is 0.0001 in above 0.578 in. A tap drill must lie inside the band, so these two rows name a metric drill inside it: 13.0 mm and 14.5 mm. A test pins both.
- Metric rows: the ISO 261 coarse series from M1 to M48 and the common fine pitches; the drill is the ISO 2306 value (D - P to 0.05 mm; M3 to M12 equal the seven catalog drills).

**Dropped.** A rule of D - P alone (it gives 6.75 for M8x1.25, the standard says 6.8). A tie-break for ambiguous rows (it would name a thread that the measurement does not decide). Reading display units into the match.

**Cost to change.** Adding or fixing a row is one line in a table and its pin. Changing a window is one named constant in `thread_table_fit.rs`.

### Inch rows and their sources

Each row: ASME B1.1 class 2B minor diameter limits (inch), as printed in the standard's internal-thread table; the drill from the handbook drill series (see the changes above).

| Row | Major (in) | TPI | 2B minor min (in) | 2B minor max (in) | Tap drill |
|---|---|---|---|---|---|
| No.0-80 UNF | 0.06 | 80 | 0.0465 | 0.0514 | 3/64 |
| No.1-64 UNC | 0.073 | 64 | 0.0561 | 0.0623 | No.53 |
| No.1-72 UNF | 0.073 | 72 | 0.058 | 0.0635 | No.53 |
| No.2-56 UNC | 0.086 | 56 | 0.0667 | 0.0737 | No.50 |
| No.2-64 UNF | 0.086 | 64 | 0.0691 | 0.0752 | No.50 |
| No.3-48 UNC | 0.099 | 48 | 0.0764 | 0.0845 | No.47 |
| No.3-56 UNF | 0.099 | 56 | 0.0797 | 0.0865 | No.45 |
| No.4-40 UNC | 0.112 | 40 | 0.0849 | 0.0939 | No.43 |
| No.4-48 UNF | 0.112 | 48 | 0.0894 | 0.0968 | No.42 |
| No.5-40 UNC | 0.125 | 40 | 0.0979 | 0.1062 | No.38 |
| No.6-32 UNC | 0.138 | 32 | 0.104 | 0.114 | No.36 |
| No.6-40 UNF | 0.138 | 40 | 0.111 | 0.119 | No.33 |
| No.8-32 UNC | 0.164 | 32 | 0.13 | 0.139 | No.29 |
| No.8-36 UNF | 0.164 | 36 | 0.134 | 0.142 | No.29 |
| No.10-24 UNC | 0.19 | 24 | 0.145 | 0.156 | No.25 |
| No.10-32 UNF | 0.19 | 32 | 0.156 | 0.164 | No.21 |
| No.12-24 UNC | 0.216 | 24 | 0.171 | 0.181 | No.16 |
| 1/4-20 UNC | 0.25 | 20 | 0.196 | 0.207 | No.7 |
| 1/4-28 UNF | 0.25 | 28 | 0.211 | 0.22 | No.3 |
| 5/16-18 UNC | 0.3125 | 18 | 0.252 | 0.265 | F |
| 5/16-24 UNF | 0.3125 | 24 | 0.267 | 0.277 | I |
| 3/8-16 UNC | 0.375 | 16 | 0.307 | 0.321 | 5/16 |
| 3/8-24 UNF | 0.375 | 24 | 0.33 | 0.34 | Q |
| 7/16-14 UNC | 0.4375 | 14 | 0.36 | 0.376 | U |
| 7/16-20 UNF | 0.4375 | 20 | 0.383 | 0.395 | 25/64 |
| 1/2-13 UNC | 0.5 | 13 | 0.417 | 0.434 | 27/64 |
| 1/2-20 UNF | 0.5 | 20 | 0.446 | 0.457 | 29/64 |
| 9/16-12 UNC | 0.5625 | 12 | 0.472 | 0.49 | 31/64 |
| 9/16-18 UNF | 0.5625 | 18 | 0.502 | 0.515 | 13.0 mm |
| 5/8-11 UNC | 0.625 | 11 | 0.527 | 0.546 | 17/32 |
| 5/8-18 UNF | 0.625 | 18 | 0.565 | 0.578 | 14.5 mm |
| 3/4-10 UNC | 0.75 | 10 | 0.642 | 0.663 | 21/32 |
| 3/4-16 UNF | 0.75 | 16 | 0.682 | 0.696 | 11/16 |
| 7/8-9 UNC | 0.875 | 9 | 0.755 | 0.778 | 49/64 |
| 7/8-14 UNF | 0.875 | 14 | 0.798 | 0.814 | 13/16 |
| 1-8 UNC | 1.0 | 8 | 0.865 | 0.89 | 7/8 |
| 1 1/8-7 UNC | 1.125 | 7 | 0.97 | 0.998 | 63/64 |
| 1 1/8-12 UNF | 1.125 | 12 | 1.035 | 1.053 | 1 3/64 |
| 1 1/4-7 UNC | 1.25 | 7 | 1.095 | 1.123 | 1 7/64 |
| 1 1/4-12 UNF | 1.25 | 12 | 1.16 | 1.178 | 1 11/64 |
| 1 3/8-6 UNC | 1.375 | 6 | 1.195 | 1.225 | 1 7/32 |
| 1 3/8-12 UNF | 1.375 | 12 | 1.285 | 1.303 | 1 19/64 |
| 1 1/2-6 UNC | 1.5 | 6 | 1.32 | 1.35 | 1 11/32 |
| 1 1/2-12 UNF | 1.5 | 12 | 1.41 | 1.428 | 1 27/64 |
