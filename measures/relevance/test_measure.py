"""Tests of the measuring script. Standard library only:
    python3 -m unittest measures/relevance/test_measure.py
"""
import contextlib
import io
import pathlib
import sys
import unittest

# Run from anywhere: the script is no package, it sits beside this file.
sys.path.insert(0, str(pathlib.Path(__file__).parent))
import measure  # noqa: E402

QUESTION = {
    "id": "sp-04", "kind": "close", "question": "what is amber",
    "expected": ["amber melts at low heat"],
    "pages": [{"url": "https://example.invalid/amber", "page_sha256": "old"}],
}


def hit(rank, text, url="https://example.invalid/amber", sha="new"):
    return {"rank": rank, "text": text, "url": url, "page_sha256": sha}


HITS = [hit(1, "Amber"), hit(2, "Watch Amber"), hit(3, "It is said that amber melts at low heat.")]


class JudgedByHash(unittest.TestCase):
    def test_a_page_read_again_with_other_bytes_is_stale(self):
        result = measure.judge(QUESTION, HITS)
        self.assertEqual((result["stale"], result["gone"]), (True, False))

    def test_the_same_bytes_are_not(self):
        hits = [hit(h["rank"], h["text"], sha="old") for h in HITS]
        self.assertEqual(measure.judge(QUESTION, hits)["stale"], False)


class JudgedByQuotation(unittest.TestCase):
    def test_a_quotation_still_in_the_store_is_judged_whatever_the_bytes(self):
        result = measure.judge(QUESTION, HITS, present=True)
        self.assertEqual((result["stale"], result["gone"]), (False, False))
        self.assertEqual((result["passage_rank"], result["page_rank"]), (3, 1))

    def test_a_quotation_gone_from_the_store_sets_the_question_aside(self):
        hits = HITS[:2]
        result = measure.judge(QUESTION, hits, present=False)
        self.assertEqual((result["stale"], result["gone"], result["passage_rank"]), (False, True, None))

    def test_a_question_set_aside_is_neither_counted_nor_called_a_miss(self):
        kept = measure.judge(QUESTION, HITS, present=True)
        gone = measure.judge({**QUESTION, "id": "sp-05"}, HITS[:2], present=False)
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            measure.table([kept, gone])
            measure.misses([kept, gone])
        printed = out.getvalue()
        self.assertIn("sp   close  1", printed)
        self.assertIn("gone  sp-05", printed)
        self.assertNotIn("miss  sp-05", printed)

    def test_presence_is_the_quotation_inside_a_hit_of_the_quotation_itself(self):
        asked = []

        def find(question, match):
            asked.append((question, match))
            return [hit(1, "It is said that amber melts at low heat."), hit(2, "amber melts")]

        self.assertTrue(measure.present(QUESTION, find))
        self.assertEqual(asked, [("amber melts at low heat", "all")])
        self.assertFalse(measure.present(QUESTION, lambda question, match: [hit(1, "amber melts")]))


if __name__ == "__main__":
    unittest.main()
