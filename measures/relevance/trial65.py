"""Compare the two frozen sets offline. Run from the repository root."""
import argparse
import datetime
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile

import measure

ROOT = Path(__file__).parent


def rows(path):
    return [json.loads(line) for line in path.read_text(encoding="utf-8").splitlines()]


def build(store, pages):
    data = "".join(json.dumps(p) + "\n" for p in pages)
    subprocess.run(["target/debug/examples/store65", store], input=data, text=True, check=True)


def projects(directory, store):
    keys = rows(ROOT / "pypi-65/questions.jsonl")
    private = rows(directory / "private-questions.jsonl")
    for key, question in zip(keys, private, strict=True):
        answer, = question["expected"]
        digest = hashlib.sha256(answer.encode()).hexdigest()
        if digest != key.pop("expected_sha256") or key != {k: v for k, v in question.items() if k != "expected"}:
            raise ValueError(f"Question or answer changed: {key['id']}")
        name = key["pages"][0]["url"].split("/")[-2].lower()
        key["path"] = str(directory / (name + ".html"))
        key["time"] = int(datetime.datetime.fromisoformat(key["read"].replace("Z", "+00:00")).timestamp())
    build(store, keys)
    return private


def compare(args, directory):
    synthetic = ROOT / "independent-65"
    pages = rows(synthetic / "pages.jsonl")
    questions = rows(synthetic / "questions.jsonl")
    for site in sorted({q["site"] for q in questions}):
        build(directory / site, [p for p in pages if p["url"].startswith(f"https://{site}/")])
    real = projects(args.pypi, directory / "pypi.org")
    for q in questions + real:
        result = {"id": q["id"]}
        for variant, binary in [("base", args.base), ("off", args.branch), ("A", args.branch)]:
            os.environ["SOURCIER_EXPERIMENT_65"] = "A" if variant == "A" else ""
            hits = measure.ask(binary, directory / q["site"], q.get("query", q.get("question")), [])
            if variant == "base":
                baseline = hits
            if variant == "off" and hits != baseline:
                raise ValueError(f"Default changed: {q['id']}")
            if "query" in q:
                result[variant] = measure.first(hits, lambda h: h["text"] == q["expected"])
            else:
                result[variant] = measure.judge(q, hits)
        print(json.dumps(result, ensure_ascii=False))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("base")
    parser.add_argument("pypi", type=Path)
    parser.add_argument("--branch", default="target/debug/sourcier")
    with tempfile.TemporaryDirectory() as tmp:
        compare(parser.parse_args(), Path(tmp))
