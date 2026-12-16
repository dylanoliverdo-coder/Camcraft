## #6543 - MCP door for indexable mills and a lead angle at creation

**What was decided**

1. Add the MCP tool `create_indexable_mill` (body, insert, optional seats, optional `lead_angle_deg`). It calls `CreateIndexableMill::new_with_lead`, so the dialog and MCP share one command and one set of refusals.
2. A lead angle is a parameter of the command, not a new body per angle. A given angle replaces `KAPR` on a copy of the body row in the document (id suffix `-k<deg>`, name says the lead). The library body is not changed.
3. A lead angle is refused by name when it is not finite, not over 0 and at most 90, when the insert is round (it has no lead angle), or when the lead angle plus the insert's cutting corner is 180 degrees or more. In plan view the lead angle, the cutting corner and the end edge angle add up to 180, and the end edge needs an angle over 0 to clear the work, so exactly 180 is refused. The cutting corner is the shape's stated corner angle (`corner_deg`: S 90, A 85, C 80, D 55, W 80, H 120, O 135), not the obtuse corner of a rhombus or a parallelogram. The rule is `check_lead_angle` in `milling_cutter_lead.rs`. It runs at command creation, for each effective seat insert, only when an angle is given.
4. First slice of #6543 is items 1 and 2. Item 3 (ready-made mills) is already met by the four starter families of #6120 (45-degree face mill, 90-degree shoulder mill, high-feed mill, round-insert mill). Nothing is added for it.

**Why**

- The tool's cutting envelope (diameter, flutes, lead angle) comes from `derive` of the stored row, so the stored angle and the envelope cannot differ. The pin `a_lead_angle_is_stored_and_the_envelope_is_the_cutter_the_row_derives` checks it.
- The check does not run when no angle is given, so saved jobs and the starter bodies derive as before.

**What was considered and dropped**

- A new body per lead angle in the starter catalog: it would list many near-equal bodies.
- Putting the corner rule in `derive`: it would refuse saved jobs that were valid before.
- A data file for ready-made mills: the starter families already are the data.

**Cost to change later**

- Low. The rule is one function. A catalog of angle sets per insert can replace it.

**Notes**

- A square insert (S, 90) at a 90 degree lead is refused (90 + 90 = 180). The body's own angle, with no angle given, is not checked.
- The existing nose radius law of `derive` still refuses angles near 90 but not at 90 (for example APMT at 85.5, by name). That law is not changed here.
