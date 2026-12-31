## #9661 - Feed per minute with a constant surface speed is refused on the Haas and Doosan lathe posts

**What was decided.** The Haas lathe post and the Doosan Puma lathe post
refuse a section that has a constant surface speed (G96) when the post option
"Feed mode" is G98 (feed per minute). The refusal says: "G96 constant surface
speed cannot be used with G98 feed per minute - use G99 feed per revolution".
The post writes no G96 for that section. The text of the option names the
limit.

**Why.** The stream states the feed in mm/min for the one speed of the tool.
With G96 the spindle turns at the speed for each diameter, thus the same F
gives a different feed for each turn. In the job of the issue it is 0.42 mm
where 0.15 mm is stated. The Sinumerik lathe post already refuses the same
pair (G96 with G94).

**Where the check is.** It is in the spindle start of each section, before the
check for a speed limit. Thus it covers each cut of the section: lines, arcs,
grooves and holes.

**Considered and dropped.**
- Write G99 in a section with G96 although the option says G98. The program
  is then correct, but it does not do what the option says, and the user gets
  no message.
- Write F again for each diameter. The feed for each turn is then only correct
  at the points where F is written.

**The other lathe posts.** Fanuc, Centroid and Tormach write each turning cut
in feed per revolution and have no such option. They do not have the fault.

**A second message on the Doosan post.** The spindle does not start in a
refused section, so that post also names each cut "with spindle stopped". The
refusal for a missing speed limit already does the same.

**Cost to change later.** One condition in each post, and the tests in
`crates/post/tests/script_dialects/lathe_css_feed_per_minute.rs`.
