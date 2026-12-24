#!/usr/bin/env python3
"""Asks `sourcier find` each question and says where the expected passage comes.

Standard library only. Usage:
    measure.py QUESTIONS.jsonl --bin SOURCIER --store PREFIX=DIR [--store ...]
A question's id starts with the prefix of its store ("uk-01" reads PREFIX "uk").
"""
import argparse
import json
import statistics
import subprocess
import sys

DEPTH = 100  # how far a miss is followed


def ask(binary, store, question, same):
    """The hits for one question; any word of it may match."""
    run = subprocess.run(
        [binary, "find", question, "--store", store, "--match", "any", "--hits", str(DEPTH), *same],
        capture_output=True, encoding="utf-8", check=False,  # find writes UTF-8 whatever the locale
    )
    if run.returncode != 0:
        raise SystemExit(f"find failed ({run.returncode}) on {question!r}: {run.stderr.strip()}")
    # Lines end at "\n" only: a text may hold other line separators as they are.
    return [json.loads(line) for line in run.stdout.split("\n")[1:] if line]


def first(hits, wanted):
    """Rank of the first hit that satisfies `wanted`, or None."""
    return next((hit["rank"] for hit in hits if wanted(hit)), None)


def repeated(hits):
    """How many of the hits carry a text an earlier hit already carried."""
    return len(hits) - len({hit["text"] for hit in hits})


def judge(question, hits):
    """One result line: ranks of the passage and of its page, repeats, staleness."""
    pages = {page["url"]: page["page_sha256"] for page in question["pages"]}
    holds = lambda hit: any(quote in hit["text"] for quote in question["expected"])
    stale = any(hit["url"] in pages and hit["page_sha256"] != pages[hit["url"]] for hit in hits)
    return {
        "id": question["id"], "kind": question["kind"], "question": question["question"],
        "passage_rank": first(hits, holds),
        "page_rank": first(hits, lambda hit: hit["url"] in pages),
        "repeated_in_ten": repeated(hits[:10]), "stale": stale,
    }


def within(results, key, limit):
    return sum(1 for r in results if r[key] is not None and r[key] <= limit)


def table(results):
    """Counts per site and kind; stale questions are set apart, not counted as misses."""
    groups = {}
    for r in results:
        if not r["stale"]:
            groups.setdefault((r["id"].split("-")[0], r["kind"]), []).append(r)
    print("site kind   n  passage@3 passage@10  page@3 page@10  repeats(median of ten)")
    for (site, kind), rs in sorted(groups.items()):
        print(f"{site:4} {kind:5} {len(rs):2}  {within(rs, 'passage_rank', 3):9} "
              f"{within(rs, 'passage_rank', 10):10} {within(rs, 'page_rank', 3):7} "
              f"{within(rs, 'page_rank', 10):7}  {statistics.median(r['repeated_in_ten'] for r in rs)}")


def misses(results):
    for r in results:
        if r["stale"]:
            print(f"stale {r['id']}: a page changed since the questions were written")
        elif r["passage_rank"] is None or r["passage_rank"] > 3:
            print(f"miss  {r['id']} {r['kind']:5} passage at {r['passage_rank']}, "
                  f"page at {r['page_rank']}: {r['question']}")


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("questions")
    parser.add_argument("--bin", required=True)
    parser.add_argument("--store", action="append", required=True, metavar="PREFIX=DIR")
    parser.add_argument("--out", help="write one JSON line per question here")
    parser.add_argument("--same-text", choices=["one", "all"], help="passed to find (since #64)")
    args = parser.parse_args()
    stores = dict(pair.split("=", 1) for pair in args.store)
    questions = [json.loads(line) for line in open(args.questions, encoding="utf-8")]
    same = ["--same-text", args.same_text] if args.same_text else []
    results = [judge(q, ask(args.bin, stores[q["id"].split("-")[0]], q["question"], same)) for q in questions]
    if args.out:
        with open(args.out, "w", encoding="utf-8") as out:
            out.writelines(json.dumps(r, ensure_ascii=False) + "\n" for r in results)
    table(results)
    misses(results)


if __name__ == "__main__":
    sys.exit(main())
