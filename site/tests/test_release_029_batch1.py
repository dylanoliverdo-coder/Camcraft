"""Provenance: merged CamCraft PRs listed in #4861, guide batch 1."""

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


class Release029Batch1(unittest.TestCase):
    def facts(self, text, *facts):
        for fact in facts:
            with self.subTest(fact=fact):
                self.assertIn(fact, text)

    def test_3982_mikron_linuxcnc_file_states_its_limits(self):
        text = section("check-and-post/machines.md", "LinuxCNC 3-axis")
        self.facts(text, "**Mikron WF3 DCM (LinuxCNC)**",
                   "`mikron-wf3-dcm-linuxcnc.mch`", "\u00b1500 mm", "\u00b1350 mm",
                   "2100 mm/min", "3000 rpm", "M8", "manual",
                   "no rigid tapping", "floating holder", "no safe retract")

    def test_4009_dovetail_corner_radius_is_read(self):
        text = section("set-up/tools.md", "Create and edit a tool")
        self.facts(text, "T-slot, keyseat and dovetail cutters",
                   "Slot Undercut", "**Flank angle**", "**Corner radius**",
                   "tip corner", "sharp corner", "gouge checks",
                   "stock simulation")
        # The lollipop head is a ball, so its flute length is not the head
        # height (#5153 review of PR 5130, crates/tools/src/undercut.rs).
        self.facts(text, "**Lollipop cutter**", "where the neck leaves the ball",
                   "one diameter above the tip", "about 9.583 mm",
                   "a flute length of 10 mm is refused")

    def test_4066_inherited_deficits_are_acknowledged(self):
        text = section("set-up/setups.md", "Raw stock only")
        self.facts(text,
                   "The source model is raw stock only (not judged as the part)",
                   "judges it again", "incoming heights", "gouge",
                   "acknowledge the inherited deficits", "worst depth",
                   "new or deeper deficit", "`set_raw_stock_only`",
                   "`report_inherited_deficits`", "session",
                   "opening the project clears it", "touch probes",
                   "cannot carry its stock across setups")
        # The note has a narrow scope (PR 5130 review,
        # crates/app/src/stock_sim.rs and stock_sim_incoming.rs).
        self.facts(text, "one upright setup on the column stock engine",
                   "spans more than one setup", "undercut cutter",
                   "the program has a torch", "a touch probe runs in another setup",
                   "the full gouge check stays in force")
        # A wire is refused by the wire laws in every case, and only a
        # probe-only or torch program is judged on its setups
        # (crates/app/src/stock_sim_wire.rs:31, stock_sim_carry.rs:339-356).
        self.facts(text, "A wire program never reads the note",
                   "refuses a wire cut in every case", "names the wire laws",
                   "touch probes or torches alone cuts nothing",
                   "refuses it by name when the walk cannot carry")


if __name__ == "__main__":
    unittest.main()
