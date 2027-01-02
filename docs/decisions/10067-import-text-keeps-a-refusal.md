## #10067 - The progress text of an import keeps a refusal

**Decided.** The elapsed text ("importing bracket… 2s") is written only while
the status still has the line that the import wrote last. The serial of the
status tells it, so no texts are compared. A queued import that starts by
itself writes no line over a refusal.

- When another line replaced the text, it does not come back for that import.
  The progress row shows the file and the seconds.
- The end of an import still writes its line ("imported", "import refused")
  over what stands there: it is a new event.
- An import that the user starts writes its line at once, as before.

**Why.** The text was written at each poll after 1 second. A refusal that only
the status tells was gone before the user could read it.

**Considered and dropped.** No elapsed text in the status at all: a larger
change than the fault needs.

**Cost to change later.** Small: `state_import_run.rs` in `ui`.
