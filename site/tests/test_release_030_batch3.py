"""Provenance: merged CamCraft PRs listed in #5703, guide batch C (tools and library), D (MCP, AI, CLI and simulation checks), E (turning) and G (multi-axis)."""

from pathlib import Path
import re
import unittest


GUIDE = Path(__file__).resolve().parents[1] / "content" / "guide"


def page(rel):
    return re.sub(r"\s+", " ", (GUIDE / rel).read_text())


class Release030BatchCDEG(unittest.TestCase):
    def check(self, rel, facts):
        text = page(rel)
        for fact in facts:
            with self.subTest(page=rel, fact=fact):
                self.assertIn(fact, text)

    def test_tool_library(self):
        self.check("set-up/tools.md", (
            "**Duplicate** is disabled while the editor holds a draft",
            "TN-1600-0R8", "2500 rpm",
            "HSK-A100, HSK-A80, HSK-A125", "HSK-A100 Shrink", "HSK-A63 Hydraulic",
            "**Edit outline…**", "**Import model (STEP)…**",
            "A boring bar in a VDI sleeve",
            "My library is empty", "**Change location…**", "**Default location**",
            "**Body from file…**", "mesh body not set:",
            "milling cutter facts", "running data of an insert",
        ))
        self.check("check-and-post/order-of-operations.md", ("A shank or holder that stands in air",))

    def test_automation_and_checks(self):
        self.check("automate/mcp.md", (
            "`source`, the `path` and the `sha256`", "`turn_part`", "`by: true`", "`part_centre`",
            "`rest.source`", "`entered_tool`", "`list_tips` returns the Help tips", "`preset` for a soft jaw",
            "the Morph loft at its next level", "Pencil and Corner passes",
        ))
        self.check("automate/ai.md", (
            "What a Native chat turn sends", "4,000 characters",
            "`externalMcpServers`", "`<id>__<tool>`", "the mode of a turn follows the model",
            "a cleared environment", "`passEnv` holds variable names only",
            "The file keeps the entry's text, unchanged",
            "while the preset does not pin a mode",
        ))
        self.assertNotIn("is not written back when the preferences are saved", page("automate/ai.md"))
        self.assertNotIn("no environment variable whose name contains", page("automate/ai.md"))
        self.check("automate/cli.md", (
            "refuses a symbolic link", "camcraft-sim check", "`P` on `G84`", "`G97`", "`G92.1`",
            "`--indexed-a +X`", "part frame, A90", "`kinematics.default.urdf`", "mechanical limit",
        ))
        self.check("set-up/setups.md", ("**Save As** into another folder keeps each relative link",))
        self.check("set-up/workholding.md", ("nine stock presets", "`aluminum` or `steel`"))

    def test_turning(self):
        self.check("operations/operations-turning.md", (
            "**Start and exit points.**", "Groove Rough and Groove Finish: the blade law",
            "Part keeps the kerf centre", "cone and square shoulders",
            "not finite and positive",
        ))
        self.check("operations/operations-2d.md", ("Drilling refuses a non-finite hop height",))
        self.check("multi-axis/checks.md", ("traced stock", "## Playback on a tilt-head machine"))

    def test_multi_axis(self):
        self.check("multi-axis/operations-multiaxis.md", (
            "**Resolved rotation axis.**", "**Fitted from model**", "miter-cut cylinder",
            "The tilt cap, the lead and the lag are each limited to 0 to 85 degrees, and 0 is allowed.",
            "`list_operation_types` states the range",
        ))
        self.check("multi-axis/indexed.md", ("## A DXF in a 3+2 setup", "`import_dxf`"))


if __name__ == "__main__":
    unittest.main()
