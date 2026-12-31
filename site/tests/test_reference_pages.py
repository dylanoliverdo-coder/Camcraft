# The reference pages against the tree (#5664). Provenance: our own checks of our own pages.
import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
PAGES = ROOT / "site/content/guide/reference"


def page(name):
    return " ".join((PAGES / name).read_text(encoding="utf-8").split())


class ReferencePages(unittest.TestCase):
    def test_units_page_names_each_millimetre_only_post(self):
        labels = {
            "agie-native": "Agie Wire EDM", "carvera": "Carvera", "heidenhain": "Heidenhain",
            "heidenhain-klartext": "Heidenhain Klartext", "richauto": "RichAuto",
            "sinumerik-810m": "Siemens 810M", "sodick-ln2w": "Sodick LN2W",
        }
        only = sorted(
            path.stem for path in (ROOT / "assets/posts").glob("*.cps")
            if re.search(r'^programUnits = "mm";', path.read_text(encoding="utf-8"), re.M)
        )
        self.assertEqual(sorted(labels), only)
        units = page("units-and-coordinates.md")
        for label in labels.values():
            with self.subTest(post=label):
                self.assertIn(label, units)
        self.assertIn("it is the document's unit", units)

    def test_post_reference_states_the_work_offset_bound(self):
        source = (ROOT / "crates/post/src/post/work_offset.rs").read_text(encoding="utf-8")
        bound = re.search(r"pub const MAX_BOUND: u32 = (\d+);", source).group(1)
        self.assertIn(f"from 1 to {bound}", page("post-processors.md"))

    def test_post_reference_has_one_row_for_each_manifest_word(self):
        rows = re.findall(r"^\| `(\w+)` \|", (PAGES / "post-processors.md").read_text(encoding="utf-8"), re.M)
        self.assertEqual(1, rows.count("manualToolChange"))
        self.assertEqual(1, rows.count("failOnWarning"))

    def test_glossary_warns_about_the_unchecked_collet(self):
        self.assertIn("are not checked for collisions yet", page("glossary.md"))

    def test_refusals_quote_no_removed_message(self):
        self.assertNotIn("tessellation stopped", page("refusals.md"))
        self.assertNotIn("profile stitched from", page("refusals.md"))

    def test_windows_page_names_the_log_file(self):
        windows = page("windows-troubleshooting.md")
        self.assertIn("%APPDATA%\\camcraft\\camcraft.log", windows)
        self.assertNotIn("does not yet save", windows)


if __name__ == "__main__":
    unittest.main()
