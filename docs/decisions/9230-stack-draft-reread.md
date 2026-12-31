## #9230 - an unedited stack draft is read again when the stored stack changes

**What was decided.** `follow_document` reads the stack draft again when the
stored stack changes and the draft still equals the old one. A draft with an
edit is kept or reported as before.

**Why.** The draft was read again only while the stack group drew. With the
Holder section folded it stayed old, and the next change reported a loss of an
edit that nobody made.

**Dropped.** Reading the draft in the draw path while the section is folded:
a second place to follow the document. Dropping old drafts when a tool is
opened: outside the steps of the issue (see the PR's "Not exercised").

**Cost to change later.** One branch in `state_tool_drafts.rs`.
