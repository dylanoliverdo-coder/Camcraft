"""Provenance: merged CamCraft PRs #3857, #3887 and #3905 listed in #3909, guide batch 6."""

from pathlib import Path
import re
import unittest


GUIDE = Path(__file__).resolve().parents[1] / "content" / "guide"


def section(page, heading):
    text = (GUIDE / page).read_text(encoding="utf-8")
    marker = f"## {heading}\n"
    assert marker in text, f"Missing guide section: {heading}"
    body = text.split(marker, 1)[1].split("\n## ", 1)[0]
    return re.sub(r"\s+", " ", body)


class Release027Batch6(unittest.TestCase):
    def facts(self, text, *facts):
        for fact in facts:
            with self.subTest(fact=fact):
                self.assertIn(fact, text)

    def test_3857_pocket3d_pass_restart_enters_by_entry_or_ramp(self):
        text = section("operations/operations-3d.md", "3D Pocket")
        self.facts(
            text,
            "pass restarts inside a level",
            "full tool disc",
            "arcs do not prove",
            "**Entry**",
            "cut plane above",
            "ramp along the pass",
            "entry: a pass start inside the level has no room for the entry - ramp along the pass instead",
            "entry: a pass start inside the level has no room for the entry or a ramp - plunged there",
            "crossing an earlier move",
        )

    def test_3887_cli_ui_busy_window_exits_4_without_running(self):
        text = section("automate/cli.md", "Control a running window")
        self.facts(
            text,
            "one client at a time",
            "5 seconds",
            "is busy with another call (nothing ran)",
            "exit 4",
            "an unsaved document",
            "stale",
            "exit 3",
            "restarting",
        )
        codes = section("automate/cli.md", "Exit codes")
        self.facts(codes, "| 3 |", "| 4 |", "--ui")

    def test_3905_pocket3d_non_centre_cutting_restart_uses_cleared_core(self):
        text = section("operations/operations-3d.md", "3D Pocket")
        self.facts(
            text,
            "**Centre cutting (may plunge into solid)**",
            "quarter of the tool diameter",
            "entry refused: the tool is not centre-cutting - a pass start inside the level, and no helix or ramp fits onto Z <z>",
            "cleared core",
            "does not refuse the operation",
            "entry: a pass start inside the level has no room for a helix or ramp - the tool is not centre-cutting, plunged over its cleared core",
        )


if __name__ == "__main__":
    unittest.main()
