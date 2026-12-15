## #5107 - the sheet lead plan on the waterjet and laser profiles (part 2)

**Decided (writer agent, outside contributor):** the waterjet profile,
and the laser profile that rides its generator (#4081), read the sheet
lead plan of #4586 (`motion::sheet::lead_plan::LeadPlan`) by the rules
the plasma profile already reads it. `WaterjetParams` and `LaserParams`
gain `leads: LeadPlan`; its door (`LeadPlan::door`, with the kerf radius
as the shortest lead under G41/G42) runs in the generator's door and at
the command door. The planner reads the manual order through
`sheet::order::resolve`, the overrides through `LeadPlan::check` and
`LeadPlan::of`, the corner start through `sheet::start::corner_seats`
and the edge start through `sheet::start::edge_seat` / `edge_lead`. The
app keeps the plan on the waterjet and laser ops, on the same six
project-file keys as the plasma profile (`lead_in_style`,
`lead_out_style`, `corner_start`, `edge_start`, `contour_leads`,
`cut_sequence`), each absent when off, through the plasma DTO types
(`plasma_leads_dto::LeadKeys` now converts for all three). The property
page rows are part 3.

The rules, one by one:

1. **`LeadShape` and the plan.** The operation's old word `lead`
   (`arc` / `straight`) stays and keeps its file key. `Straight` lays an
   *arc* style of the plan - the operation's or an override's - as the
   perpendicular line (`LeadStyle::straightened`, the G41/G42 entry
   rule's own mapping). Every other style of the plan (perpendicular,
   tangent, angled) stands under either word: an explicit plan style
   wins. With the default plan (both styles `Arc`) this is exactly the
   earlier cut: `Arc` gives the arc lead, `Straight` the perpendicular
   line. Under G41/G42 every style is straightened, as for the torch.
2. **Tabs.** A tabbed contour takes the plasma rule
   (`LeadStyle::beside_tab`, moved from `plasma::tabbed` into the shared
   `sheet::lead` so both cuts read one rule): a style that leans to the
   gap (the arc, the tangent, an angle under 90 degrees) is laid square
   to the cut; an angle of 90 degrees or more leans away from the gap
   and stands. The earlier jet rule ("every stretch is led straight") is
   the special case of the default plan, so a tabbed cut of each
   earlier file is unchanged, its notes too. A leaning style that is
   turned square, and a corner start (not used beside a tab), are said
   in a note. Under an edge start each stretch is led in from off the
   plate on its own, or refused by name, as for the torch. The bridge
   law reaches past the longest lead laid (an override, or an edge
   start's straight lead), as for the torch.
3. **Edge start.** The waterjet and laser entry points gain
   `waterjet_profile_on_plate` / `laser_profile_on_plate`; the app hands
   them the setup's stock outline as the plate, as it does for the torch
   (read only when the edge start is on). Refused by name: no stock
   outline ("an edge start needs the outline of the plate"), a hole ("an
   edge start cannot reach it from the plate edge without a cut through
   the part"), a contour with no clear straight path from the plate
   edge, a tabbed stretch with none, and an open run that does not
   start off the plate (`sheet::start::open_edge_door`, moved out of
   `plasma::emit` with its words). The waterjet / laser path has no CL
   record of the edge start (the torch's `PlasmaCut.edge_start`), so the
   posts still write their pierce dwell (the waterjet post also its valve
   lag and abrasive start) at each start, off the plate. The notes say
   "no pierce on the plate" and add one head line that says the post
   still dwells there.
4. **The tight-hole rule stays.** A hole whose leads find no room, even
   shortened, at its automatic start is still pierced at its centre (the
   jet's own rule, where the torch has its small-hole rule). A corner
   start that finds no corner with room falls back to the automatic
   start, with a note, and so to that rule; a law of the finish (the
   overcut, the corner loops) found at a corner is refused, never
   stepped round. The tight hole's lead-out is the contour's own length.
5. **Refused by name**, in the waterjet's or the laser's voice: an angle
   outside (0, 180); a lead override with no contour number, a second
   override of one contour, a negative override length, and under
   G41/G42 an override shorter than the kerf radius (at the command door
   against the op's kerf or the mounted nozzle's / head's diameter); an
   override that names no contour of the cut or names an open run; a
   cut sequence that names a contour two times, leaves one out, names
   one the cut does not have, cuts a ring before a contour inside it, or
   that the sheet order law refuses; each edge-start case of item 3.

**Why:** the issue asks for the plan on these two profiles with the
plasma profile's file keys; the plasma rules are already reviewed
(#4586), so copying them gives one behaviour across the sheet cuts. An
old file must cut as before, so the old word is read as a mapping onto
the plan rather than replaced. The tab rule of the torch is stricter
only where the plan asks for more than the jet did; the bridge law stays
the final judge either way.

**Pinned:** `waterjet::lead_plan_tests` (motion), with
`the_default_plan_cuts_each_earlier_file_byte_for_byte`: sixteen cuts
over each earlier option (both lead words, G41/G42, manual and automatic
tabs, the tight hole, the finish, open runs, reversed with chords, no
silhouette, a shortened lead, zero leads, the laser voice),
fingerprinted on the code before this change (FNV-1a over the whole
`Debug` of the result, notes included) and compared byte for byte. No
golden or catalog file changed. App: `mcp_waterjet::lead_plan` and
`machine::laser_lead_plan`.

**Considered and dropped:** retiring `lead` in favour of the plan's
styles (breaks every earlier file's key, or needs a migration that
writes new keys on save); `#[serde(flatten)]` of one shared plan DTO
(hides the keys from the `list_operation_types` trace, which names no
keys of a flattened struct); refusing the edge start on the jet (the
app has the stock outline at hand, as for the torch).

**Cost to change later:** local to `motion::waterjet::{seat, plan,
emit}` and the two DTOs. A different `Straight` mapping changes only
cuts that set both `lead: straight` and a plan style.
