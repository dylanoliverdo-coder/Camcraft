"""Provenance: merged CamCraft PRs listed in #3909, guide batch 7."""

from pathlib import Path
import re
import unittest


GUIDE = Path(__file__).resolve().parents[1] / "content" / "guide"


def section(page, heading):
    text = (GUIDE / page).read_text()
    marker = f"## {heading}\n"
    assert marker in text, f"Missing guide section: {heading}"
    body = text.split(marker, 1)[1].split("\n## ", 1)[0]
    return re.sub(r"\s+", " ", body)


class Release027Batch7(unittest.TestCase):
    def facts(self, text, *facts):
        for fact in facts:
            with self.subTest(fact=fact):
                self.assertIn(fact, text)

    def test_3837_ring_links_lift_to_clearance_plane_and_name_plane(self):
        offset = section("operations/operations-2d.md", "2D Offset")
        pocket = section("operations/operations-2d.md", "2D Pocket")
        self.facts(
            offset,
            "**Lead in / Lead out > Linking > Between passes**",
            "**Retract plane** or **Keep down**",
            "the tool lifted to the clearance height",
            "the tool lifted to the retract plane",
            "Zigzag rows",
            "keep their earlier links",
        )
        self.facts(
            pocket,
            "**Lead in / Lead out > Linking > Between passes**",
            "**Clearance plane**",
            "**Retract plane** or **Keep down**",
            "Zigzag rows",
            "earlier links",
        )

    def test_3855_offset_reads_curved_wall_as_one_wall_near_stock_edge(self):
        offset = section("operations/operations-2d.md", "2D Offset")
        self.facts(
            offset,
            "stock edge sits near a curved part wall",
            "reads the part wall as one wall",
            "10 um boundary tolerance",
            "splitting off tiny wall stretches",
            "lifting across the part",
            "plunging into material there",
        )

    def test_3858_offset_pass_start_switches_default_helix_to_arc(self):
        offset = section("operations/operations-2d.md", "2D Offset")
        self.facts(
            offset,
            "**Automatic switch to Arc on 2D Offset:**",
            "default **Helix**",
            "**Apply** or **Generate**",
            "one Undo step restores both **Auto** and **Helix**",
            "MCP `add_operation` and `edit_operation`",
            '`"entry"` is omitted',
            "cut recipe",
            "switch back to **Auto**",
        )

    def test_3860_mcp_headless_generate_runs_on_worker_and_honours_cancel(self):
        mcp = section("automate/mcp.md", "What an agent can do")
        self.facts(
            mcp,
            "### Background generation and cancellation",
            "background worker thread",
            "`get_job`",
            "`save_project`",
            "out of request order",
            "generate: another generate is running",
            "open_project: refused while generate runs",
            "discarded: the operation changed while it generated",
            "`notifications/cancelled`",
            '"requestId"',
            "no response is sent",
            "cooperatively",
        )

    def test_3862_pocket_warns_and_slot_refuses_on_narrow_tool_fit(self):
        pocket = section("operations/operations-2d.md", "2D Pocket")
        slot = section("operations/operations-2d.md", "Slot")
        mcp = section("automate/mcp.md", "Refusals")
        refusals = section("reference/refusals.md", "Geometry and generation")
        self.facts(
            pocket,
            "**Edit-time tool fit warning:**",
            "**Geometry** tab",
            "`warning`",
            "`add_operation`, `edit_operation`, `set_tool` and `set_operation_area`",
            "has no position inside the pocket",
            "Generate will refuse it as narrower than the tool",
            "tilted 3+2 frame",
        )
        self.facts(
            slot,
            "**Edit-time width and allowance check:**",
            "**Slot width**, **Stock to leave** or **Floor radius**",
            "width - 2 * stock_to_leave",
            "choose a tool of <room> or less",
            "no tool fits - make the stock to leave smaller",
            "older operations stay editable",
        )
        self.facts(
            mcp,
            'top-level `warning` field',
            "**2D Pocket**",
            "`add_operation`, `edit_operation`, `set_tool` and `set_operation_area`",
            "**Slot**",
            "width - 2 * stock_to_leave",
        )
        self.facts(
            refusals,
            "and the slot is <w> wide",
            "choose a tool of <room> or less",
            "no tool fits - make the stock to leave smaller",
        )

    def test_3872_offset_keeps_selected_entry_and_warns_recommending_arc(self):
        offset = section("operations/operations-2d.md", "2D Offset")
        pocket = section("operations/operations-2d.md", "2D Pocket")
        self.facts(
            offset,
            "**Explicit Helix, Ramp or Plunge entry:**",
            "automatic dead-end ramp",
            "directly below **Type** on the **Lead in / Lead out** page",
            "`entry_not_recommended`",
            "entry is used as selected, but Arc is recommended",
            "never plunges into the material",
            "post is not held",
        )
        self.facts(
            pocket,
            "`entry_not_recommended`",
            "recommending **Arc**",
        )

    def test_3875_face_do_not_touch_refuses_when_lower_levels_blocked(self):
        face = section("operations/operations-2d.md", "Face")
        refusals = section("reference/refusals.md", "Geometry and generation")
        self.facts(
            face,
            "cannot face down to Cut Z <floor> clear of protected 'Do not touch'",
            "lower facing level(s) have no safe room, so the face would stop at Z <reached>",
            "set Cut Z to <reached>, use a smaller clearance, or remove the item",
            "cannot face clear of protected 'Do not touch'",
        )
        self.facts(
            refusals,
            "cannot face down to Cut Z <z> clear of protected 'Do not touch'",
            "lower facing level(s) have no safe room, so the face would stop at Z <reached>",
        )

    def test_3890_contour_control_or_wear_comp_refuses_ramp_and_helix(self):
        contour = section("operations/operations-2d.md", "2D Contour")
        refusals = section("reference/refusals.md", "Geometry and generation")
        self.facts(
            contour,
            "**In control (G41/G42)** or **Wear (G41/G42)**",
            "**Accuracy and output > Cutter compensation > Compensation**",
            "**Entry > Type**",
            "**Linking > Level to level**",
            "compensation does not ride a",
            "before G41/G42 engages",
            "**Plunge** or **Arc**",
            "**In computer**",
        )
        self.facts(
            refusals,
            "compensation does not ride a",
            "before G41/G42 engages",
            "**In control (G41/G42)** or **Wear (G41/G42)**",
            "**In computer**",
        )


if __name__ == "__main__":
    unittest.main()
