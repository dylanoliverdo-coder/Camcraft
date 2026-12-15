# 6300 slice D: reasons of the windows go to the Issues card

Issue: #6300 (UI audit #6292, group D).

## Chosen

- A failure in a window says a state word ("... - see Issues") in the window and on the status line. The reason is one row of the Issues card, by area: Fixture library, Post settings, Settings write, Guided setup, Guided tool, Tips, AI provider. The tool shape window shows the Tool refusal word; its row exists while that window is open.
- All new areas are window areas: a new or opened document keeps them. The same area working again removes the row.
- G-code viewer: the header says "WARNING - see Issues". The reason was already the row "Post warning".
- Post dialog footer: the word. The refusal reason stays in the Post refused row (existing).
- Preferences: the status line says the word. The #6303 row already holds the reason.
- AI key entry: the key-format refusal stays (one short typing-error line, allowed by #6176). A failed provider run is a word in the panel and in the key entry.

## Dropped

- Page help lines (start_exit_rows.rs, boundary.rs): they are group B (pages), not D.
- The Tool-scope refusal text on the status line (written by `refuse`): not a window of this group.
