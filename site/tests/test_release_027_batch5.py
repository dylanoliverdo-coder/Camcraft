"""Provenance: merged CamCraft PRs listed in #3909, guide batch 5."""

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


class Release027Batch5(unittest.TestCase):
    def facts(self, text, *facts):
        for fact in facts:
            with self.subTest(fact=fact):
                self.assertIn(fact, text)

    def test_3797_machines_window_assigns_the_active_setup_on_button_and_double_click(self):
        text = section("set-up/setups.md", "Machines")
        self.facts(
            text,
            "stays visible while you scroll",
            "**Use for <setup>**",
            "**Library**",
            "is not the active setup",
            "`Cannot assign - fails validation`",
            "Cannot assign:",
            "double-click",
            "one undo step",
        )

    def test_3798_ai_chat_key_setup_readiness_and_help(self):
        ai = section("automate/ai.md", "Set up the in-app panel")
        self.facts(
            ai,
            "**Set API key...**",
            "**Save key**",
            "**Cancel key entry**",
            "**Ready (key from keychain)**",
            "**Ready (key from environment; overrides the keychain)**",
            "**No key - Set API key...**",
            "Model changed. Click Test to test this model.",
            "**API key help**",
            "**Ollama setup**",
        )
        mcp = section("automate/mcp.md", "The AI Chat panel")
        self.assertNotIn("no key entry form", mcp)
        self.assertIn("**Set API key...**", mcp)

        trouble = section("reference/troubleshooting.md", "AI Chat connection settings")
        self.assertNotIn("no key-entry control in this panel yet", trouble)
        self.assertIn("**Set API key...**", trouble)

    def test_3799_ai_chat_ollama_tool_selection_and_cloud_defaults(self):
        ai = section("automate/ai.md", "Set up the in-app panel")
        self.facts(
            ai,
            "`claude-sonnet-5-5`",
            "`gpt-6.2-sol`",
            "`gemini-4-hydrogen`",
            "Automatic: installed tool-capable model",
            "`GET /api/tags`",
            "`POST /api/show`",
            "5 s",
            "20 s",
            "**Get Ollama models**",
            "`ollama pull ornith-1.5:35b`",
            "automatic model",
            "checks all installed models",
            "total budget expires",
            "enter a model name in **Model**",
            "model list request fails",
        )

    def test_3801_fanuc_and_doosan_return_rotaries_to_zero_at_program_end(self):
        text = section("check-and-post/posting.md", "Post processors")
        self.facts(
            text,
            "held off zero",
            "G49",
            "G91 G28 Z0",
            "G00 A0.",
            "G91 G28 X0 Y0",
            "G53",
            "M11",
            "M10",
            "Go home",
            "`rotaryUnclamp`",
            "`rotaryClamp`",
            "`rotaryBrake` enabled and no custom codes",
            "already unclamped axis",
        )

    def test_3805_narrow_stock_band_refusal_states_dimensions_and_advice(self):
        refusals = section("reference/refusals.md", "Geometry and generation")
        self.facts(
            refusals,
            "the stock band around the part",
            "minimum side width",
            "stock to leave per wall",
            "document units",
            "wider stock margin",
            "2D Contour",
        )
        trouble = section("reference/troubleshooting.md", "Stock, setups and fixtures")
        self.facts(
            trouble,
            "### `the stock band around the part ... is narrower than the tool (<d> diameter, <leave> stock to leave per wall): no cutter position fits.`",
            "minimum side width",
            "2D Pocket, 2D Adaptive or 2D Offset",
            "document units",
            "2D Contour",
        )

    def test_3808_envelope_verifier_checks_upright_bullnose_and_marks_rest_unmeasured(self):
        proving = section("fundamentals/proving-out.md", "What CamCraft does")
        self.facts(
            proving,
            "straight, upright flat end mill or bull-nose",
            "upright geometry check completes",
            "without this rest warning",
            "arc or tilted",
            "bull-nose rest unmeasured from move",
            "`rest_unjudged`",
            "holds the post",
        )
        trouble = section("reference/troubleshooting.md", "Verify warnings (collisions)")
        self.facts(
            trouble,
            "### `flat or bull-nose rest unmeasured from move <n>`",
            "straight, upright",
            "`rest_unjudged`",
            "holds the post",
        )

    def test_3818_offset_rings_stay_at_depth_and_name_each_lift(self):
        text = section("operations/operations-2d.md", "2D Offset")
        self.facts(
            text,
            "stay at depth",
            "cut plane",
            "along the edge of the area",
            "**Max stay-down distance**",
            "full tool width",
            "**Clearance plane**",
            "retract plane",
            "names the plane",
            "grouped by reason and plane",
            "Each group adds one note",
        )

    def test_3823_offset_arc_entry_plunges_in_air_outside_stock(self):
        text = section("operations/operations-2d.md", "2D Offset")
        self.facts(
            text,
            "**Arc** entry",
            "tool radius plus **Approach distance**",
            "**Arc radius**",
            "**Arc sweep**",
            "90",
            "four successive halvings",
            "at most five trials",
            "entry refused: no air room for an Outside entry",
            "floor already cut",
            "`entry_stand_in`",
        )


if __name__ == "__main__":
    unittest.main()
