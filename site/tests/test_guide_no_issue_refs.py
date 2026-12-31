"""Provenance: the user guide names no issue or pull request numbers (#5656).

A reader at the machine does not need the tracker number behind a behaviour,
and a closed issue reads as an open problem. The developer pages may keep them.
"""

from pathlib import Path
import re
import unittest

GUIDE = Path(__file__).resolve().parents[1] / "content" / "guide"

# (page relative to the guide, reference text, reason it stays).
# These are the `#<digits>` and issue references that main's guide already has
# and this change did not touch: G-code macro variables, a face number, and two
# older issue references. Add an entry only for text that is not an issue
# reference or that names an open issue the reader must act on.
ALLOWED = [
    ("check-and-post/machines.md", "#3408", "main's text links the open collision-check issue"),
    ("check-and-post/machines.md", "issues/3408", "main's text links the open collision-check issue"),
    ("check-and-post/machines.md", "issue #3408", "main's text links the open collision-check issue"),
    ("check-and-post/posting.md", "#5063", "G-code macro variables, not issues"),
    ("check-and-post/posting.md", "#5061", "G-code macro variables, not issues"),
    ("check-and-post/posting.md", "#100", "G-code macro variables, not issues"),
    ("check-and-post/posting.md", "#190", "G-code macro variables, not issues"),
    ("check-and-post/posting.md", "#999", "G-code macro variables, not issues"),
    ("check-and-post/posting.md", "#3026", "G-code macro variables, not issues"),
    ("operations/operations-probing.md", "#190", "G-code macro variables, not issues"),
    ("operations/operations-probing.md", "#191", "G-code macro variables, not issues"),
    ("operations/operations-probing.md", "#192", "G-code macro variables, not issues"),
    ("operations/operations-probing.md", "#193", "G-code macro variables, not issues"),
    ("operations/operations-turning.md", "#2580", "main's text cites its research issue"),
    ("reference/troubleshooting.md", "#53", "face number, not an issue"),
]

PATTERNS = [
    # "#796" in prose, a link label or inline code. A heading anchor such as
    # "#3d-pocket" has a letter after the digits and does not match; a hex
    # colour in an attribute ("#000", "=\"#000\"") has a quote or colon before.
    re.compile(r"(?<![\w&:=/.-])(?<!=\")(?<!=')#\d+\b"),
    re.compile(r"\bissues?/\d+", re.I),
    re.compile(r"\bpull/\d+", re.I),
    re.compile(r"\bissues? #?\d+", re.I),
    re.compile(r"\b(?:PRs?|pull requests?) #?\d+", re.I),
]


def references(text):
    """Yield (line number, matched text) outside fenced code blocks."""
    fenced = False
    for number, line in enumerate(text.splitlines(), 1):
        if line.lstrip().startswith("```"):
            fenced = not fenced
            continue
        if fenced:
            continue
        for pattern in PATTERNS:
            for found in pattern.finditer(line):
                yield number, found.group(0)


class GuideIssueReferences(unittest.TestCase):
    def test_pattern_self_check(self):
        for text in ["(#796)", "[#796](x)", "`#1902`", "issue 796", "Issue #5",
                     "github.com/N/C/issues/796", "pull request #981",
                     'said "#796"', "'#796'", "PR 12", "(#1914, #1915)"]:
            with self.subTest(text=text):
                self.assertTrue(list(references(text)))
        for text in ["[3D Pocket](x.md#3d-pocket)", "(#2d-chamfer)",
                     'style="color:#000"', "color:#000", "```\n#5221 (see #796)\n```"]:
            with self.subTest(text=text):
                self.assertFalse(list(references(text)))

    def test_scan_has_no_rust_twin_binary(self):
        twin = Path(__file__).resolve().parents[2] / "crates" / "app" / "tests" / "guide_no_issue_refs.rs"
        self.assertFalse(twin.exists(), "the guide scan lives in site/tests only")

    def test_guide_has_no_issue_references(self):
        allowed = {(page, ref) for page, ref, _ in ALLOWED}
        for _, _, reason in ALLOWED:
            self.assertTrue(reason.strip(), "an allowed reference needs a reason")
        used = set()
        found = []
        for path in sorted(GUIDE.rglob("*.md")):
            page = path.relative_to(GUIDE).as_posix()
            for number, text in references(path.read_text(encoding="utf-8")):
                if (page, text) in allowed:
                    used.add((page, text))
                else:
                    found.append(f"{page}:{number}: {text}")
        self.assertEqual(found, [], "issue references in the user guide")
        self.assertEqual(allowed - used, set(), "unused ALLOWED entry")


if __name__ == "__main__":
    unittest.main()
