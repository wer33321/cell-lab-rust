"""US-011: changelog + integrity snapshots for project knowledge (AC 7).

Appends an append-only history of changes to experiment definitions,
findings, registries and coverage data, so the project can answer
"what changed, when, and to what" without relying on git alone.

Usage:
    python record_change.py record --kind definition --target us007-catalog/experiments/salt-050-mid-salinity.json --note "tuned duration"
    python record_change.py snapshot                 # hash all knowledge surfaces, record one entry
    python record_change.py verify                   # compare current hashes vs last snapshot
    python record_change.py tail [--n 10]            # show recent changelog entries
"""
from __future__ import annotations

import argparse
import hashlib
import json
import sys
from datetime import datetime, timezone
from pathlib import Path

KNOWLEDGE_DIR = Path(__file__).resolve().parent
WORKSPACE = KNOWLEDGE_DIR.parent
CHANGELOG = KNOWLEDGE_DIR / "changelog.jsonl"

# knowledge surfaces tracked by `snapshot`/`verify`
SNAPSHOT_TARGETS = [
    ("definitions", KNOWLEDGE_DIR.parent / "us006-framework" / "experiments"),
    ("definitions-catalog", KNOWLEDGE_DIR.parent / "us007-catalog" / "experiments"),
    ("coverage", KNOWLEDGE_DIR.parent / "us007-catalog" / "coverage.json"),
    ("registry", KNOWLEDGE_DIR.parent / "us008-registry" / "registry.json"),
    ("mechanics", KNOWLEDGE_DIR.parent / "us008-registry" / "mechanics.json"),
    ("findings", KNOWLEDGE_DIR / "findings.json"),
    ("comparison-report", KNOWLEDGE_DIR.parent / "us009-compare" / "report"
     / "comparison-report.json"),
]


def _now_iso() -> str:
    return datetime.now(timezone.utc).isoformat(timespec="seconds")


def file_sha256(path: Path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def digest_tree(root: Path) -> dict:
    """Relative-path -> sha256 map for a file or directory."""
    if root.is_file():
        return {str(root.relative_to(WORKSPACE)): file_sha256(root)}
    out = {}
    if root.is_dir():
        for p in sorted(root.rglob("*")):
            if p.is_file() and "__pycache__" not in p.parts:
                out[str(p.relative_to(WORKSPACE))] = file_sha256(p)
    return out


def last_snapshot() -> dict:
    """Most recent snapshot entry keyed by target kind."""
    entries = {}
    if CHANGELOG.is_file():
        with open(CHANGELOG, encoding="utf-8") as f:
            for line in f:
                line = line.strip()
                if not line:
                    continue
                e = json.loads(line)
                if e.get("kind") == "snapshot" and e.get("digests"):
                    entries = e["digests"]
    return entries


def append_entry(entry: dict) -> None:
    CHANGELOG.parent.mkdir(parents=True, exist_ok=True)
    with open(CHANGELOG, "a", encoding="utf-8") as f:
        f.write(json.dumps(entry, default=str) + "\n")


def cmd_record(args) -> int:
    target = (WORKSPACE / args.target).resolve()
    if not target.exists():
        print(f"target does not exist: {args.target}")
        return 1
    entry = {
        "ts": _now_iso(),
        "kind": args.kind,
        "target": str(target.relative_to(WORKSPACE)),
        "sha256": file_sha256(target) if target.is_file() else None,
        "note": args.note,
        "actor": args.actor,
    }
    append_entry(entry)
    print(f"recorded -> {CHANGELOG.name}: {entry['kind']} "
          f"{entry['target']}")
    return 0


def cmd_snapshot(args) -> int:
    digests = {}
    for kind, path in SNAPSHOT_TARGETS:
        digests[kind] = digest_tree(path)
    append_entry({"ts": _now_iso(), "kind": "snapshot", "note": args.note,
                  "actor": args.actor, "digests": digests})
    total = sum(len(v) for v in digests.values())
    print(f"snapshot recorded ({total} files across "
          f"{len(digests)} surfaces)")
    return 0


def cmd_verify(args) -> int:
    prev = last_snapshot()
    if not prev:
        print("no snapshot recorded yet; run `snapshot` first")
        return 1
    drift = 0
    for kind, path in SNAPSHOT_TARGETS:
        current = digest_tree(path)
        before = prev.get(kind, {})
        changed = [k for k, v in current.items()
                   if before.get(k) != v]
        removed = [k for k in before if k not in current]
        if changed or removed:
            drift += 1
            print(f"{kind}: {len(changed)} modified/added-of-tracked, "
                  f"{len(removed)} removed")
            for k in changed[:10]:
                tag = "added" if k not in before else "modified"
                print(f"  {tag}  {k}")
            for k in removed[:10]:
                print(f"  REMOVED   {k}")
    if not drift:
        print("no drift: all knowledge surfaces match the last snapshot")
    return 0


def cmd_tail(args) -> int:
    if not CHANGELOG.is_file():
        print("changelog is empty")
        return 0
    lines = CHANGELOG.read_text(encoding="utf-8").splitlines()
    for line in lines[-args.n:]:
        e = json.loads(line)
        note = (e.get("note") or "")[:60]
        extra = ""
        if e.get("kind") == "snapshot" and e.get("digests"):
            extra = f" ({sum(len(v) for v in e['digests'].values())} files)"
        print(f"{e.get('ts')}  {e.get('kind'):12s} "
              f"{e.get('target', '-')}{extra}  {note}")
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(prog="record_change.py",
                                 description=__doc__)
    sub = ap.add_subparsers(dest="cmd", required=True)
    r = sub.add_parser("record")
    r.add_argument("--kind", required=True,
                   choices=["definition", "finding", "registry", "coverage",
                            "results", "doc"])
    r.add_argument("--target", required=True)
    r.add_argument("--note", default="")
    r.add_argument("--actor", default="agent")
    s = sub.add_parser("snapshot")
    s.add_argument("--note", default="periodic knowledge snapshot")
    s.add_argument("--actor", default="agent")
    v = sub.add_parser("verify")
    t = sub.add_parser("tail")
    t.add_argument("--n", type=int, default=10)
    args = ap.parse_args()
    if args.cmd == "record":
        return cmd_record(args)
    if args.cmd == "snapshot":
        return cmd_snapshot(args)
    if args.cmd == "verify":
        return cmd_verify(args)
    if args.cmd == "tail":
        return cmd_tail(args)
    return 2


if __name__ == "__main__":
    sys.exit(main())