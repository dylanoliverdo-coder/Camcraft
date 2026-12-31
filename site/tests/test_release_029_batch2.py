"""Provenance: merged CamCraft PRs listed in #4861, guide batch 2."""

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


class Release029Batch2(unittest.TestCase):
    def facts(self, text, *facts):
        for fact in facts:
            with self.subTest(fact=fact):
                self.assertIn(fact, text)

    def test_4435_makera_z1_pro_states_its_file(self):
        # assets/machines/makera-z1-pro.mch
        text = section("check-and-post/machines.md", "Mill")
        self.facts(text, "**Makera Z1 Pro**", "`makera-z1-pro.mch`",
                   "Makera Carvera post", "±200 mm", "±100 mm",
                   "13000 rpm", "2000 mm/min")

    def test_4443_fluidnc_3040_is_typical_values(self):
        # assets/machines/fluidnc-3040.mch declares kind "mill".
        text = section("check-and-post/machines.md", "Mill")
        self.facts(text, "**3040 router (FluidNC)**", "`fluidnc-3040.mch`",
                   "**FluidNC** post", "Grbl 1.1", "`M0`",
                   "not verified on a machine", "typical values",
                   "±300 mm", "±400 mm", "±70 mm",
                   "6000 to 24000 rpm", "no safe retract", "2500 mm/min")

    def test_4463_4469_holder_files_and_diameters(self):
        # crates/ui/src/egui_app/tool_library_dialog/holders.rs:56-61,
        # holder_form.rs:45-47 and 349-355.
        text = section("set-up/tools.md", "Holders and profiles")
        self.facts(text, "**Export…**", "**Import…**", "`.camcomponents`",
                   "one undo step", "`export_holders`", "`import_holders`",
                   "**Body diameter**", "**Largest diameter**",
                   "**Nose diameter**", "read-only", "`edit_user_holder`")

    def test_4466_flutes_are_display_only(self):
        # crates/ui/src/egui_app/tool_library_dialog/flutes.rs:1-12, 102-124.
        text = section("set-up/tools.md", "Create and edit a tool")
        self.facts(text, "helical flutes", "keyseat, T-slot, dovetail",
                   "thread mills", "plain revolved model", "picture only",
                   "`tool_model_holder`", "`tool_model_shank`",
                   "`tool_model_flute`")

    def test_4471_sim_check_options(self):
        # crates/simview/src/check/args.rs:8-38, crates/simview/src/lib.rs:17-34.
        text = section("automate/cli.md", "Check a posted program with camcraft-sim")
        self.facts(text, "`--wcs G54=x,y,z`", "`--fixture`", "`--cell <mm>`",
                   "`--passive-m 10,11`", "`camcraft-sim cl`",
                   "`shank=<diameter>x<length>`", "not judged")


if __name__ == "__main__":
    unittest.main()
