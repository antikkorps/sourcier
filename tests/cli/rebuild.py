"""Independent JSON reader for the CLI integration test."""
import json
import sys

lines = map(json.loads, sys.stdin.buffer)
doc = next(lines)
assert doc["schema"] == "sourcier-v1" and doc["type"] == "document"
assert doc["chain"] == [doc["url"]]
text = bytearray()
for p in lines:
    assert p["schema"] == doc["schema"] and p["type"] == "passage"
    text.extend(p["before"].encode())
    assert len(text) == p["start"]
    text.extend(p["text"].encode())
    assert len(text) == p["end"]
text.extend(doc["after"].encode())
assert len(text) == doc["text_bytes"]
sys.stdout.buffer.write(text)
