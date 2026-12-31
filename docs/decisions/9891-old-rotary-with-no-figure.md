## #9891 - An old job with no stated pivot stays refused: the test changes, not the law

**What was decided.** A job saved before #804 has a rotary that does not state
what it turns. When its setup states no rotary pivot, a tilted 3+2 operation is
refused by name (#9833). The test of #9837 expected that job to post, as it did
before #9833. The test now expects the refusal and no file. The program on the
line comes from the stated figure `[0, 0, 0]`, and a figure along the line
gives the same program.

The two tests of `index_swing_offset_line` (#3127) have a stated pivot or offset
off the WCS origin. That job was refused by one line, and #9833 adds a second
line with the same words. Each test now counts the line of the index swing
alone, and still expects exactly one. The test with a zero pivot still expects
neither line.

**Why.** #9833 and #9837 merged one after the other, and each was green without
the other. #9833 refuses this job on purpose: the machine table stands still,
and nothing says about which line the part turns. To accept the job again would
loosen that check. The user has a way on: load the machine again, and state the
pivot.

**Considered and dropped.** A revert of #9833 or of #9837: each one closes a
`P1` with a wrong program, and the two laws agree in each other case of the
test.

**Cost to change later.** None: two test files.
