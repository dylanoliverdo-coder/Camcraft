## #4661 - Mazak post: guards and limits (#4344, #4531)

Provenance: the MAZATROL MATRIX EIA/ISO programming manual for machining
centres, at the pages the audits of #4130 (#4344) and #4531 cite. Behaviour
only, per the Clean-Room Protocol; no vendor script text.

**Decided.**

- Probe alarms (#4344): `#3000` numbers 1-20 show a fixed control message,
  not ours. The three probe alarms are now 21 (out of tolerance), 22 (no
  contact) and 23 (hit on a protected move). Each kind keeps its own
  number, in the old order, offset by 20.
- Block numbers (#4344): the N word has five digits. The
  `sequenceNumberStart` option stops at 99999. A block number past
  N99999 is refused by name, once, and not written. It does not wrap.
  A probe alarm's label cannot be left out, so the labels of a probing
  move, a protected move or a probe result are taken before its first
  block. If one would be past N99999, that move or result is refused by
  name and none of its blocks is written: no G31 is posted without its
  check.
- Cycle signature (#4531 item 1): hole data is modal (pdf p201-p203,
  p217). The dwell and the F word as written are part of every cycle's
  signature, so a hole that changes either states its own words.
- G43 after G49 (#4531 item 2, pdf p127-p128, p307): a section with no
  TOOL record of its own writes `G43 H<the tool in the spindle>` after the
  preamble's G49. A program whose first section has no TOOL record at all
  is refused by name: there is no length offset to state.
- G00 before a cycle (#4531 item 3, pdf p204): the post tracks the group
  01 mode it wrote. When a cycle group opens after G01/G02/G03 (or before
  any motion word), the `G99` block states `G00 G99`.
- Q on G73/G83 (#4531 item 4, pdf p207, p215): Q is mandatory and Q0 is
  alarm 809. A peck cycle with no positive Q is refused by name.
- G31 with compensation (#4531 item 5, pdf p351): a probing or protected
  move while G41/G42 is engaged is refused by name; the G31 block is not
  written.
- Comment characters (#4531 item 6, pdf p23, p26-p27): the ISO tape code
  table has upper case letters only. All comment text (notes, the O-word
  comment, program notes, explanations) is written in upper case, and
  `! _ \ { } | ~` become spaces. The filter is applied where a block is
  joined, so no comment path misses it.

**Why.** Each item is a refusal by name or a fix, as #4531 asks. A refusal
is chosen where the post cannot know the right word (no tool, no Q, active
compensation, a number past N99999). A fix is chosen where the right word
is known (the alarm number, the tool in the spindle, G00, the case of a
letter).

**Dropped.**

- Wrapping N past 99999 back to a low number: it would repeat N numbers,
  and the probe labels must be unique jump targets (#4342).
- Removing lower case and the other characters from comments: upper case
  keeps the operator's text readable.
- A separate `G00` block before the cycle: one word on the `G99` block
  says the same thing in one block less.
- A G43 re-arm for the first section with no tool: no H number is known.
- Leaving out only the alarm whose label is past N99999 (the first
  version): the G31 before it was already written, so the probe moved
  with no no-contact or hit check (review of #6597).

**Output contracts.** The shipped goldens change: every Mazak comment is
upper case (`(OPERATION: PROBE1 - G54)`), and the probe alarm numbers move
from 1/2/3 to 21/22/23. A section with no TOOL record of its own now
writes `G43 H..`, and a cycle after a feed move writes `G00 G99`; no
shipped golden has these cases.

**Cost to change later.** Low. Each guard is a few lines of
`assets/posts/mazak.cps` with its own pinning test; the alarm numbers are
three named constants.
