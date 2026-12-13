# Prepared plate trial

`plan-plate` reads a JSON array from stdin and prints a JSON plan or a question per line. This is an offline experiment with a fixed drawing schedule and a supplied tool bench. No shop program, answer key, machining order, feature labels from an answer key or model inference enters this command.

Inputs are bottom-centred, axis-aligned plates in mm on prepared stock of the model's bounding size. Record stock [length,width,height], metal, box [min xyz, max xyz], analytic axial faces and cones, drawing and general tolerance text, CamCraft census (plan_hole_floors), pockets (detect_pockets), closed chains (list_features for conical mouths), tool records and controls. The lab I/O harness and example records accompany the evaluation. Each cylinder carries centre, radius, low/high Z, angular span in radians and XY limits. A cone carries centre, low/high Z, wide diameter and included angle in degrees.

The centre table locates groups relative to C and B. Resolve each tag once against the B-rep using half a display unit. Check actual diameter against its limits separately. A rounded inch value with a unilateral fit can therefore stop even when rounding explains the mismatch. Require an explicit thread class and pilot, use the native thread recipe and verify the generated paths. A question without an operation list stops the plate. A missing cone leaves an explicit question and no cone operation.

Start on the drawing top with the top features accessible. Both setups require the fitted standard vise and parallels. Flip about part X, changing work offset and carrying the stock. The outline is divided between the two holds with overlap. Re-detect pockets in the live setup and require one matching boundary and floor. A smaller sharp 90 degree cone can follow a pilot edge within its active band. An 82 degree flank needs its own tool.

This scope excludes arbitrary PDF layout, tilted geometry, posts and machine release. Template feeds, tools and clamping still require shop validation. Neither stock cells nor helix paths establish pitch diameter, thread fit, flank quality, wear or spring. Gauge the first one.
