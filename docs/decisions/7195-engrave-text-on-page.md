## #7195 - type the text on the Engrave operation page

**Decided:** the Engrave page's Source list ends with **New text…**. It
opens the Stock page's text form (the same fields, the same Pick on
stock) under the Source row. **Engrave this text** runs the existing
`InsertText` and `EditOperationLinks` as one undo step: the text becomes a
normal stock profile and the operation's Source. With a typed text as the
Source, **Update text** is one undo step too: `MoveSketch` when only the
place changed, else `DeleteEntity` and `InsertText` under the same name.
The text stays a shared stock profile: it is listed under Stock →
Profiles, another operation can use it, an update changes it for each
operation that uses it, and deleting the operation keeps it. Stock →
Profiles → Add text… stays. No data-model change, no new app command;
the MCP tool `insert_text` and the script verb `cam.insertText` do not
change. The form knows the values of a text made in this session (by the
strokes it gave); after a project is opened again, New text… makes a new
profile.

**Why:** the issue leaves open whether the text belongs to its operation.
The shared profile is the smaller path and can be reversed: it uses only
commands that exist, so the saved project, generation, verify and post do
not change, and the posted program is byte-identical to a text made on the
Stock page with the same values (pinned by
`text_from_the_engrave_page_posts_the_same_program_as_from_the_stock_page`).
The issue names it as the maintainer's other option.

**Dropped (open for the maintainer):** a text profile owned by its
operation: deleted with it, hidden from the other operations' Source
lists, and with its string, height and spacing saved, so the page can
edit it after a reopen. That needs a data-model change (an owner and the
text options on the profile, or on the operation, in the project file), a
delete that takes the profile with the operation, and a matching option on
the MCP and script paths. Also dropped: one new command that replaces a
text profile's strokes in place; the existing `DeleteEntity` and
`InsertText` in one undo group do the same with no new command.

**Cost to change later:** small. The page and its four tests stay; an
owned profile adds the owner record and the delete rule behind the same
buttons. The session memory of the typed values goes when the values are
saved with the profile.
