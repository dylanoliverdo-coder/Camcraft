## #9445 - A second block has the size of the block that stands, not of the stock that a later setup in the same hold declares

**Decided:** One walk (`rest/behind_clip.rs`, `BehindClip`) goes back from the setup of the operation through each step into an own stock in the same hold, and lists each block there that has another size than the stock that the setup reads. Its two uses:

- **"One block" needs the word of each of them.** Two blocks beside each other are one block apart. That is true for the block that stands, and not for a stock that is only declared larger. So a copy is on the first block only where its shift is shorter than the own stock and than each block in the list.
- **The block at another place is the one where the stock starts**, with its own top, beside the declared one. A narrower or a lower stock in the later setup takes nothing away there. A place counts only where its shift is as long as that block: a copy that a narrow stock puts beside itself is still on the one block that stands.

The places of the other folders, the plan of each copy, the law of the cutter at each copy and the law of the shank and the holder all ask this one walk.

- A model that is all inside the block is a stock of another size too. At the first place the clip leaves the model (#8911), but nothing clips the block at another place. So the walk asks if the two blocks are the same, and not what a clip leaves.
- A block counts only where the program ahead runs in its setup or in one before it. This is the rule of #9164: a program that starts in Setup3 starts on the stock of Setup3.
- The blocks go into the stamp only where a place can have a block of its own by them. With all copies on the first block, no operation becomes Stale. Without a stock of another size in the same hold, nothing changes.

**Why:** the Prime Directive. A stock in Setup3 that is 1 mm wider than the block hid the second block, and a stock that is 10 mm lower hid its top. A drill went at rapid into it, and the program posted with no finding.

**Considered and dropped:**

- To refuse a stock of another size in the same hold. A lower stock after a facing setup is a usual and correct job.
- To read the larger block at the first place too. What the setups before the clip cut there is not in this reading, so correct jobs would be held. The check of #9175 reads that place from the program simulation.
- To take the cuts of the setups before the clip away from the second block. The laws at a copy count only the cuts of the own setup today, also with a stock of the same size. It would end findings, so it needs its own proof.
- To make `first_part_only` in `rest/copies.rs` smaller in the same way. With the declared size it gives less credit for a cut of an earlier setup, which is the safe side.

**Limits:**

- **A correct job can be held.** Setup1 faces both blocks down, Setup3 declares the lower stock, and a hop in Setup3 is between the new top and the old one. The second block reads as uncut, so the hop is held by name. The way out is a retract over the uncut block, or "What the setup before leaves" as the stock of Setup3.
- A user who puts a larger block in Setup3 in the same hold gets a hold for a low rapid beside it. The program simulation also says that this is the same block. The way out is a different hold.
- A model as the own stock has a mesh allowance at a copy, as before (0.005 mm for a box mesh). A drill whose feed starts exactly on the top of the second block is then held. From 0.2 mm over it, it posts.
- A round bar or a model behind the clip proves no shift in the plan of a copy, so each copy has its own block there.
- The plan of a copy still reads the declared size of the stock at its own place, as at the first place. Of the feeds, only one straight down with a tool that does not cut at its centre is read in such a block (#9347); the others are #3013 and #9342.
- Operations of a document with such a folder and such a stock become Stale one time.

**Cost to change later:** one file for the walk, and its call in each reader. No stored field and no file format changes.
