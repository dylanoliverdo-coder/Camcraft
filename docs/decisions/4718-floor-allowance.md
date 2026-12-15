## #4718 - Separate floor stock for 2D milling

Add signed floor stock to 2D Pocket, 2D Contour and Face. Add it to the
resolved bottom or cut height before the existing level, region and
safety checks. Keep the nominal height in the operation and setup sheet.
The setup sheet names the floor stock separately. The radial allowance
keeps its existing meaning.

A nonzero Face allowance requires Top Z. The authored top gives create,
edit and generation the same limit for the last cut. An inferred material
top can depend on earlier setups and would make that limit uncertain.
A single-plane Face with zero allowance keeps its previous behavior.
Existing files with a Face missing its required top open for repair.
Regeneration and posting refuse that Face until the operator sets Top Z
or clears the allowance.

Projects and cut recipes with no saved allowance load with zero floor
stock. A nonzero allowance requires project version 98 or cut recipe
library version 2. An older CamCraft refuses the whole recipe library
while any recipe has nonzero floor stock. A library with only zero
allowances uses version 1.

The stock Pocket preview keeps the legacy outline at zero. With a
nonzero allowance, the cut depth determines which islands appear.
The outline stays on the same preview plane.

Changing the stored bottom would lose the authored height reference.
Shifting the generated path alone would leave earlier checks at the
wrong depth. Keeping the default at zero preserves existing paths and
stamps. A future change to this rule would need to review the protected
floor checks and the path stamps again.

### Native missing-file fixture

The Windows check found the same model-link test failure on the base.
Build its missing-file path from native components, rather than one
slash-containing suffix. Keep the absolute-path assertion and all
slash-separated relative-path assertions unchanged. This corrects the
fixture spelling without changing model-link behavior.
