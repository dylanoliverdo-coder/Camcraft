## #7054 - Post names the option conflicts before the long checks

**Decided.** Setups that disagree on a program-wide post option, Between
setups included, are now refused before the post builds a stream,
simulates the stock or runs the engine
(`setup_post_options::program_problems`, the clause that the verification
report already holds). The check runs at the start of `post_mounts`, after
the one-file-per-operation refusal, and in the one-file gate
(`posting_preview::gate`), after the one-mount check. The late clause stays
in place.

**Why.** The issue measured about 25 s of blocked UI before this refusal.
The check reads only the setups' options, so the user has to fix them in
any case. The Prime Directive says to validate early.

**What changes for the user.** Each program that is refused now was refused
before, with the same words for the conflict. The message now names only
the conflict. Before, a different first refusal (a stale operation, for
example) could come first, or other verification findings could be in the
same list. The user sees those on the next post, after the options agree.
The document preview (`post_preview::preview`, through `program_context`)
does not change its form: the gate returned `Err("post blocked - ...")` for
this conflict before, and it still does.

**Dropped.**

- An early check of a setup change that the script cannot stop for (no
  `afterModes`). A first version of this PR had it. Each dialect refuses a
  setup change in its own words (Klartext names its split option, #7060),
  and a generic early text would give the wrong advice there. The engine
  keeps that refusal.
- Running the post checks on the background generate worker, with progress
  and cancel (part 2 of the issue). The worker takes a staged world
  snapshot for generation only, and the post reads the live world in many
  places. It also needs the lines that #7031 (gen worker) and #7037 (Post
  dialog state) change now. It stays open on #7054.

**Cost to change.** Small: one function and one call in
`crates/app/src/posting_preview.rs`, one call in `posting_mounts.rs`.
