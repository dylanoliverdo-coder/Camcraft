## #7048 - Klartext post: a setup change in one program is refused by name, with the split option

**Decided.** The Klartext post (`assets/posts/heidenhain-klartext.cps`)
reads the stream's `PARAM SetupChange` and refuses it in its own words:
`one program requires one setup, blank and preset; setup <next> follows, and
this program cannot hold its re-clamp stop - choose One file per setup under
Between setups, so that each setup posts as its own program`. Before, the
same job stopped with `unsupported parameter SetupChange (<next>)`, which
did not say why or what to change. The default between-setups pause and an
optional stop take this path. Run straight on reaches the setup check in
`writeSetup`, which now names the next setup and the same option when the
setup name changes. When the name stays and only the blank or the preset
changes, the text is as before, because one file per setup does not help
there. No file is written in each case. The tests in
`crates/post/tests/klartext/setup_change_tests.rs` and
`crates/app/tests/klartext_builtin/combined_setups.rs` pin the texts.

**Why.** One Klartext program holds one setup: one `BLK FORM` and one
preset through cycle 247 (#2227, kept by the #6544 decision). A job with a
flipped second setup and its own preset is therefore not one program for
this post. The issue accepts a visible refusal with the actual reason and
the working split option. One file per setup posts the job today (#6544
pins it), so the refusal names that option. The re-clamp stop is never
dropped, and the program never runs through the re-clamp.

**Dropped.**
- Posting the combined program with an `M0`, a setup comment and a second
  cycle 247 preset after the re-clamp: it removes the one-setup rule of the
  post (a second `BLK FORM`, a second operator check list and preset check,
  and `afterModes` for every operation's own stops). That is a feature of
  its own under the safety floor, not this bug fix.
- Leaving the engine's generic warning (no `afterModes`) as the message: it
  offers Run straight on, which this post also refuses.
- A refusal in the Rust setup check before the post runs: the post is the
  one place that knows its one-setup rule; the post runs before any file is
  written, so the user sees the refusal before export.

**Cost to change.** Low. Three lines of one post script (`ONE_SETUP` and
`SPLIT`, the `SetupChange` case, the `writeSetup` refusal) and their tests. A
later combined-program feature replaces the `SetupChange` refusal with a
handler and updates these pins.
