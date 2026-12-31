## #3557 - The quick gate of a PR runs the relevant tests, and the wide plan runs before each merge

**What was decided:** the plan of a PR does not run a wide match. It prints the group as "left to the train and to main", with the count, the reason and the names. `gate quick --wide` runs the plan with these groups before each merge to `main`: one time for each train, and one time for each PR that merges outside a train, on its final head. The rule is in `xtask/src/quick_wide.rs`.

**Why:** the maintainer's order on #3557 (2026-12-28). 17 changed lines in `crates/cl/src/cl/frame.rs` gave a plan of 1001 steps, about 2 hours, and the post-merge run does the batch tier again on `main`.

**This changes the answer of #8915.** That decision ran each suite of `camcraft-app` and the UI lib tests on each PR that changes the commands or the post gate. Now the PR runs the app lib tests, and the wide plan runs the rest.

**Choices inside that:**
- A changed file below `src/` of `geometry` or `cl` selects by Gate map. A file there that no Gate map names, and a crate root, keep the batch plan, also with `--wide`: without it, they had no suite at all (review 6531676811). Each other file of these two crates (`tests/` and `Cargo.toml` too) keeps the batch plan, and so do the `Cargo.toml` and `Cargo.lock` at the root, `.cargo/` and the toolchain file. The `Cargo.toml` of a different crate selected each suite of that crate before, and it still does.
- The limit is 40 suites for a match by module name alone. A match by submodule has no limit, also when it selects more.
- A changed data file below `crates/<crate>/tests/` selected each suite of the crate. The order does not name this rule. The suites that name the folder of the file run on the PR, and the other suites are a wide group when the crate has more than 40. Without this, two of the four cases of the issue do not get shorter: #2515 kept 796 steps and #3472 kept 723. A file that no suite names still runs each suite, and so does Rust code (`.rs`), also in a fixture folder.
- A `SLOW_BINARIES` suite in a group that the PR leaves runs on the PR, because the post-merge run does not have it.
- `--wide` for a source file of `geometry` or `cl` uses the Gate maps without the limit, not the batch plan, when a Gate map names the file.
- The order names the wide run for a train, and for a `P1` or safety-floor PR that merges alone. The coordinator extended it to each PR outside a train. Without that, a wide fault of an ordinary PR shows only on `main`.
- When the PR plan leaves nothing, the quick gate record of that exact head is the record of the wide run, because the two plans are the same.
- A listed example suite that does not exist gets a `NO SUITE` line.

**Considered and dropped:**
- A larger limit for some crates. It hides the cause, a Gate map that names only a module.
- A coverage map for each test (#3415 to #3420). It is the later step, and the order does not wait for it.

**Cost to change later:** `LIMIT` in `quick_wide.rs`, or one call of `leave`.
