## #10179 - the spindle nose against the stock while the tool cuts

**What was decided**

- **A new live law**, `operation::nose_in_stock`, reads the spindle nose against the stock on
  each move of an upright operation, the rapids included. The nose is the one of #10026: a
  cylinder with the stated size of the spindle body, on the top of the assembly
  (`verify::way_out`). What it meets holds the post as `Warning::NoseInStock`.
- **The stock is the one that stands.** It is the stock after the cuts ahead in the program
  that posts (`rest::posted_plan`), with the stock of an earlier setup in the same hold
  (`rest::standing_stock`). The own cuts of the operation go out of it move by move
  (`verify::Nose::read`), because a path that clears a wide floor makes room for its nose.
- **Each move is read over its whole length.** On a run the nose is over a column before, with
  or after the cutter. A column counts as cut only where the cutter is over it no later than
  the nose is. So a rib ahead of a tool that is all flute is met, and no other law has to read it.
- **Three answers, and only two of them are sure.** A hit is sure: the centre of a column of the
  stock is under the nose. A clear read is sure too, and is a proof: the read is made again on a
  field that is nowhere lower than the stock (`Dexel::covering`), and from that field only the
  cells go that a cut covers whole (`simulate_sure`). Where neither is so, the cell is halved, up
  to three times or to 0.1 mm. What is still open is held as "too close" or named, never clear.
- **The text gives a length that is enough** for the stock that this read sees. The depth is the
  largest one on the path, rounded up. Next to a fin of 0.1 to 0.3 mm the first length is too
  short: 5.0 mm where 22 are needed. The tool that is 5 mm longer is then held again, with the
  rest of the length.
- **Pattern folders.** The operation is read at each place where the program cuts it, over the
  plate less all that the program cut before that place: the other copies of the folders ahead
  and its own copies before, in the order of the post ("by tool" or "by part")
  (`rest::CopiesAhead`). So a wall that copy 2 of an earlier cut took away holds nothing, and a
  copy that comes to a wall is held. Where copy 1 is off, no cut of the folder counts at that
  place (`rest::as_cut`). By part, a member after the operation has cut the copies before too.
  A hit is only named where one of these cuts cannot be read.
  A copy that is not proved to be on the first plate can be cleared or named, not held.
- **One read for each operation and edit.** `verify` asks two times for each operation, and the
  post and the Checks rows ask again. The answer is kept under a key of all that the read takes
  (`operation::nose_in_stock_memo`). An input with no signature is not kept.
- **What is not read is named** in `not_judged` and in the collision row of the Checks tab,
  by its reason and its operations: no stated nose, a stated nose with a wider head over it,
  a tool that leans or a part that turns, a mill-turn, a stock ahead that cannot be read, a
  copy of a pattern folder that is not read, a gap that the cells cannot prove. The line is there only when the top of the assembly goes under
  the top of the stock. It holds no post.
- **A leaning tool is named only.** Each move is read from its start to its end, with the
  axis as it changes on the way and arcs as chords: is the box round the nose in the box round
  the stock at any place of it (`verify::Nose::leans_into`)? Two ends past the block prove nothing.
- **A leaning tool with a body of no stated width** (no stated nose, or a wider head over a
  stated one) is named as long as some width can reach the stock: when a corner of the stock is
  past the plane of the face of that body (`verify::Nose::any_width_leans_into`). The middle of the face
  over the stock is no proof, because the low side of a leaning face is lower. For an upright
  tool this is the same rule as "the face goes under the top of the stock".
- **A stock from the setup before that cannot be read** is named here too. The carry law holds
  that post with its own text.
- **Live, not kept with the path.** A saved job is read when it is opened, and no stamp or
  program changes.

**Why.** A 70 mm tool in a channel 60 mm wide and 92 mm deep took a nose of 90 mm 22 mm into
the two walls, and the job posted with no finding.

**Second places.** A closed pocket and a drilled hole go through the same read and are held.
A 3+2 cut and a continuous 4 or 5 axis cut do not: the height field has one direction, and a
nose that leans in it needs the solid of the stock after the cuts. They are named, not read.

**Considered and dropped**

- To hold each job that cannot be read. It holds right jobs on each machine that states no
  spindle body.
- A usual nose size for a machine that states none. No law assumes one (#5775).
- The nose as one more part of the shank and holder laws. They run when the path is made and
  are kept with it, so a machine that is changed later would not be read. They also read the
  shank in the kerf of the tool, which is not the question for the nose.
- To read the copies of a pattern folder on the highest stock of all of them (`rest::credited`).
  That grid can clear a copy and cannot convict one, and a cut of a different folder counted
  at copy 1 only: the first form of this law held a right job so.
- To drop the kept answers on each command. The key has all that the read takes, and an edit of
  another setup's fixture does not change the answer.

**Limits**

- Stock and nose that are nearer to each other than the finest cell can tell are held as "too
  close", or named. The finest cell is 1/32 of the radius of the tool (0.16 mm for a tool of
  10 mm) and not under 1/1023 of the length of the stock. A right job with a smaller gap at the
  side of the nose can be held.
- The places of a folder are read one by one in the order of the program, until the work is 2
  million moves (for each place, the moves of the operation times its copies). The first place is
  always read, so a strike that each copy has is held on each plate. The places after that are
  cleared by the uncut block or named: a strike that only one of them has is not held there.
- The part is not read on its own. A part that stands out of its stock is not seen here.
- Above the stated body nothing is known, except where the machine says that it states the
  nose only.
- The first rapid of an operation is read at its end: where it comes from is not known.

**Cost to change later:** low. One module in `sim`, one in `app`, one kind of finding.
