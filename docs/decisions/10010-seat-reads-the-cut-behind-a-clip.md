## #10010 - A fit reads the cuts that stand behind an own stock in the same hold

**Decided**

- Setup2 can have its own stock in the same hold as Setup1, with nobody who picked it. It does not move the
  part, so a cut of Setup1 is in the part that Setup3 takes over. The fit of a vise and the seat check read
  that cut now. Before, they read the uncut block of Setup2, and the vise stood too low by what Setup1 took
  off.
- The way back to the first cut is the way of the simulation: `stock_sim::route` gives the setups, and
  `stock_sim::carry::entry` says how the stock enters each one. There is one function for it
  (`held_stock_begins`), and the walk of the simulation makes the body.
- An own stock that somebody picked stays a whole block, also when its setup is empty (#9854). The walk starts
  on that block, also when its first cut is in a later setup. A picked setup on another machine than the next
  cut is passed over: its part is in the vise of that machine.
- No cut goes with the part to another machine (#404): an own stock starts there, where that setup cuts and no
  setup before it cut on that machine. Back on a machine that cut before, the stock is not known: the same part
  can still be in the vise. The simulation refuses the whole program there, and the fit is refused for the same reason. The
  own stock of that setup, picked, ends it.
- Where the machine of the vise cut nothing before, and nobody picked a block there, the own block of the setup that the
  carry starts in lies there, with a cut in that setup or without. That is the answer of before.
- **No hold for steel in the stock ends, with one exception (the next point).** The gate of the taken-over stock asks the rest chain first, and its
  hold stands. Where the chain is clear, the body of the simulation is asked too, each time. A body that cannot be
  read holds the post by name. The check of the uncut block stays for each
  fixture that no fit seats.
- **Steel that a fit seats** (a vise, a plate, a block, parallels, a jaw with a nest, a chuck) stands at the real
  stock, and that can be inside the uncut block. Its hold there ends only where the body of the simulation was read
  and is clear of it, by the judge of the gate. The kind of the steel is not enough.
- **A picked block is the word of the user, for the gate too.** Another part lies there, so a fixture is judged by the
  body from that block on. The simulation steps over an empty picked setup, or keeps the metal beside it, and can call
  the same fixture "in the stock". In 2,611 random jobs with picks and two machines there are 10 such posts. The
  fixture is 0.04 to 5.8 mm clear of the picked block in each of them, and `main` posts all 10.
- **An operation with no path yet** in the setup of the vise, or in a later one, is no reason for that hold: the seat
  check sizes the grid by the tools alone. While a cut before the vise has no path, the seat is not known. The note
  says so, alone, and no program is written until that path is there. The post reads the paths, as before.
  The same is said where that cut is before a picked block. A hold never goes without the note.
- **Another machine** asks the seat check again. The word of the user for a fixture that he looked at ends where the
  simulation does not bring the stock to that machine. The number that a project keeps for it did not change.
- **A picked own stock with no cut, and an empty setup with another block after it:** the fit, the seat check and the
  gate walk from the picked block. Before, they read the last empty block.
- The fit and the seat check read a clip on the grid of the simulation, which the smallest cutter of the program
  sizes, the pilot of a counterbore too. Behind a clip that size is in the number that a project keeps for the word of
  the user. A stock with no clip before it keeps its numbers.
- One function says which stock the simulation does not clip to: one from a model, and one that stands turned off the
  axes. The simulation and the kept number ask the same one.
- A way that the simulation refuses leaves the stock unknown, and the post is held by name, also where a lower block
  after it would hide that.
- A right vise can be held by the chain, where Setup2 cuts or states another block. The line names the way
  out: let Setup2 take what Setup1 leaves behind, and set its stock to the one of Setup1 where it is larger.
- A new hole pattern, a stock corner and the floor of a V-Carve read the same body. What is saved does not move.
- A saved vise at the old height does not move. The seat check holds the post, says the distance, and "Seat
  on the stock" sets it right in one undo step.

- A setup that takes the part over on another machine and cuts nothing is no stop (#9181). The way asks the
  simulation, so it passes the same setups. A suppressed cut with a path on record stops the stock there.

**Why**

A cut 1 mm into the jaws posted without a word. The simulation had the right body all the time, so the
reader was wrong and not the model of the stock.

**Considered and dropped**

- Two short answers of the gate, by boxes: the body of the simulation was not asked where the block of the chain held
  the first block, or where a fixture stood more than a twentieth of the block away. Both let a post go. The gate holds
  steel one cell away from a body with no exact record, a tilt reads the body again outside its block, and a box does
  not say what the simulation refuses. A list of what makes a short answer right is a second copy of the rules of the
  gate, so there is none.
- The time for that, 20 setups with 5 cuts each where every other setup takes the stock over: the check takes 13 s and
  took 0.3 s, and the whole report of the post takes 107 s and 95 s on `main`. One run each, on shared hosts. Only the
  post, its preview and `verify` ask it. One walk for all setups can take it away; that is a change of its own.
- The seat check reads the same cuts while the user works. After an edit it takes 2.3 s for 10 setups of that kind, and
  0.8 s on `main`, which reads the short way that this decision ends. A chain with no own stock between takes 5 s on both.
- To hold a fixture where the rest chain has no body (a block that stands turned by 30 degrees, with no clip). `main`
  posts that too. The way out in the line did not work there, so it is a change of its own.
  Two of these random jobs post where the reference says "in it" or has no body, and both posts are right: the strap is
  3.247 mm and 0.082 mm clear of the true block. The simulation has a box round the one and refuses the other.

- To let the real body end a hold of the chain or of the uncut block. A strap in the air of a cut is held
  without need then. But each of these readers also holds steel that the other one misses, so the proof is a
  change of its own.
- A change of the rest chain, so that it goes through the clip. Each path and each stamp of such a job
  changes then, and the chain is on the safe side for a path: it reads more material, never less.
- To step over an unedited copy in `setup_stock::carried_origin_stock` only. A block that was set by hand, a
  probe or a cut in Setup2 gives the same fault, and the picked stock of #9854 would lose its own block.

**The six jobs of the review**

`behind_clip_near.rs` has them with the numbers of the review. It did not give two things, and they are our choice: the
last operation is a hole that starts over all the metal, and the model of the stock is taken out of the document after
the stock is made from it. A model that is still there is judged as a part, and another check holds that job.

**Cost to change later**

Small: the way is in one function with three stops. A new kind of setup change needs its line there.
