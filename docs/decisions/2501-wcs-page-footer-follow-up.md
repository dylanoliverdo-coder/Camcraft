## #2501 - WCS page footer follow-up of #1209: Set origin only while pending, plain words, a footer that wraps, the origin words' frame, pages.rs split

**What was decided.** Six review findings of #1209, one at a time:

1. **Set origin is enabled only while an edit is pending** (`wcs_footer::footer`,
   `ui.add_enabled(pending(state), ..)`). A click with nothing pending queued a
   `SetWcs` that changed nothing and left an empty undo step. Known limit, not
   changed here: **Level** on a WCS that is already level still queues a
   `SetWcs` that changes nothing. Level, the anchor buttons and the quarter
   turns are explicit buttons that write the drafts and apply them at once
   (`wcs_page.rs`, the `apply_wcs_drafts` callers). No field applies on Enter.
2. **Plain words instead of "(X0 Y0 Z0)"**. The WCS page reads
   "G54 origin: top of stock, front-left corner - the program's zero point", and the
   setup sheet's line reads "origin: ... - the program's zero point". `RECOMMENDED.md`
   keeps the old text in #870's entry. That entry is history, and issue branches
   never edit that file.
3. **The footer row wraps at the pane's visible edge**. With an edit pending,
   the flag ran past the right edge in a Properties card 200 points wide. The
   engine's minimum card width is 160 points (`workspace::engine::MIN_WIDTH`).
   The flag's galley reached x 1282 in a pane that ends at 1264. I tried card
   widths of 300, 250, 220, 200, 180 and 160 points. The flag was cut at
   200 and below and fitted at 220 and above. I also tried window widths of
   400-1280 points at the default card width: the flag was cut only in the
   400-point window. Swapping `ui.horizontal` for `ui.horizontal_wrapped` did
   not fix it. The page body is laid out wider than the card (276 points in a
   200-point card) and the card clips it, so the footer's `ui` was 276 points
   wide. The row is now laid out in a child that is as wide as the room up to
   the clip rect's right edge. The flag is an `extend` label, so it moves to
   the next row whole and is never split.
4. **Setup sheet origin distances stay in mm (closed, no change)**. The sheet
   is mm by its own law: every float goes through `setup_sheet::mm`, and the
   sheet has about 57 such calls (stock, offsets, heights, tools). If only the
   origin line were in the document's unit, one sheet would mix inch and mm.
   Each number on the line says "mm". Putting the whole sheet in the
   document's unit is a separate change (a follow-up of #902).
5. **The origin words stay in the table frame (closed, no code change)**. The
   words read the origin's position only. The frame of that position is the
   table frame for every setup that the post accepts:
   - `setup_align.rs` (module laws "Two frames, kept apart" and "Only parts
     move"): the setup frame is where the part sits on the table. The stock,
     the work offsets and the fixtures are furniture placed in that frame. Only
     a part reads `alignment * Location`. `model::stock_world_aabb_for` reads
     the stock through its own Location. The fallback
     `setup_align::solid_aabb_in` returns the parts aligned into the setup frame.
   - `setup_relative.rs` ("On the part, never the work offset"): a re-clamp is
     stored as the part's alignment, so it is the aligned case.
   - `wcs_page::turn_wcs` and Level and Bottom rotate the work offset only.
     `posting_wcs_rotation.rs` refuses an X or Y tilt by name ("align WCS Z to
     machine +Z"). A Z yaw posts on table axes (`schema::WcsRotationOutput`):
     Bake writes table XY and enters no rotation on the control; Control
     writes G68 / ROT and keeps the table axes. A Z yaw of the offset does not
     move the origin's position, so the corner named stays true for Bake and
     for Control.
   The user guide (`docs/user-guide/work-origin.md`) says this.
6. **`pages.rs` split at the 400-line law** (727 to 311 lines). The post
   section went to `pages_post.rs`, the Setups page and the sheet export row
   to `pages_setups.rs`, and the Model page with its draft apply and quarter
   turn to `pages_model.rs`. These are child modules (`#[path]`, as
   `tap_hand_tests` already was), because `egui_app/mod.rs` is over the limit
   and must not grow. The moved text is unchanged except for its paths:
   `super::` became `super::super::`. The names that other modules read through
   `pages` (`post_section`, `sheet_footer`, the test-only `REFRESH_POSTS`) are
   re-exported. `setups_page` and `model_page` are called only by the
   dispatcher, so they are `pub(super)` in their child.

**Dropped.** For 5: words in the WCS frame. With a Bake yaw the program and
the operator both use the table's axes, so words in the turned frame would
name the wrong side. For 4: putting only the origin line in the document's
unit (it mixes units). For 6: siblings declared in `mod.rs`, which would grow
a file that is over the limit.

**Pins.** `wcs_footer` tests
`set_origin_is_enabled_only_while_an_edit_is_pending`,
`the_not_applied_flag_stays_inside_a_narrow_pane` and
`the_page_says_where_the_origin_is_in_words`, and `setup_wcs`
`the_setup_sheet_says_where_the_origin_is_in_words`. All four fail on an
assertion before the change.

**Cost to change later.** Small. The wording is one `format!` in each of
`wcs_footer.rs` and `setup_sheet/sections.rs`.
