"""US-014: reference calibration datasets (collect, store, inspect, reuse).

Snapshots measurements produced by the US-006 framework into IMMUTABLE,
VERSIONED dataset files that optimisation may read but never write.

Design:
  * A dataset is `us014-dataset/datasets/<name>/vN/dataset.json` plus
    `<name>/current.lock.json` (points at the current version). Builds
    are append-only: an existing version is never rewritten, so previous
    calibration results stay interpretable (AC 5).
  * Only `status == "ok"` repetitions are included; failed/incomplete
    runs are listed explicitly as exclusions and can never silently
    enter a dataset (AC 6).
  * Each entry keeps the definition reference (id + definition_hash),
    initial conditions, parameter settings, repetitions, measurement
    intervals, environment information (provenance: git commit, binary
    hash, APK version) and backend origin, distinguishing original-game
    from rust measurements (AC 1-4).
  * `build` requires a deliberate selection (include list / --all-ok /
    explicit roots); the selection is audited inside the dataset (AC 7).
  * Optimisation consumes datasets read-only via `load`; `verify`
    detects any modification through content hashes (AC 8).

Usage:
    python dataset.py build ref-v1 --include a b c [--exclude x]
    python dataset.py build ref-all --all-ok
    python dataset.py list
    python dataset.py inspect ref-v1 [--backend original|rust]
    python dataset.py verify ref-v1
    python dataset.py load ref-v1            # prints path for optimisation
"""
from __future__ import annotations

import argparse
import hashlib
import json
import sys
from datetime import datetime, timezone
from pathlib import Path

HERE = Path(__file__).resolve().parent
WORKSPACE = HERE.parent
DATASETS_DIR = HERE / "datasets"

DEFAULT_ROOTS = [
    WORKSPACE / "us006-framework" / "results",
    WORKSPACE / "us006-framework" / "results-verify",
    WORKSPACE / "us007-catalog" / "results-sample",
    WORKSPACE / "us007-catalog" / "results-x13-smoke",
    WORKSPACE / "us009-compare" / "results",
    WORKSPACE / "us009-compare" / "results-e2e",
]
DEF_ROOTS = [
    WORKSPACE / "us007-catalog" / "experiments",
    WORKSPACE / "us006-framework" / "experiments",
]


def _now_iso() -> str:
    return datetime.now(timezone.utc).isoformat(timespec="seconds")


def _sha256_text(text: str) -> str:
    return hashlib.sha256(text.encode("utf-8")).hexdigest()


def _load_json(path: Path):
    try:
        return json.loads(path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError):
        return None


def discover_runs(roots: list[Path]) -> dict:
    """(exp, backend, rep) -> {meta, root, dir, sha256_meta}."""
    found: dict = {}
    for root in roots:
        if not root.is_dir():
            continue
        for exp_dir in sorted(root.iterdir()):
            if not exp_dir.is_dir():
                continue
            for backend_dir in sorted(exp_dir.iterdir()):
                if not backend_dir.is_dir():
                    continue
                for rep_dir in sorted(backend_dir.iterdir()):
                    meta_path = rep_dir / "meta.json"
                    if not (rep_dir.is_dir() and meta_path.is_file()):
                        continue
                    meta = _load_json(meta_path) or {}
                    key = (exp_dir.name, backend_dir.name, rep_dir.name)
                    found[key] = {
                        "meta": meta,
                        "root": str(root),
                        "dir": str(rep_dir),
                        "sha256_meta": _sha256_text(
                            meta_path.read_text(encoding="utf-8")),
                    }
    return found


def load_definition(exp_id: str) -> dict | None:
    for root in DEF_ROOTS:
        path = root / f"{exp_id}.json"
        if path.is_file():
            return _load_json(path)
    return None


def lock_path_for(name: str) -> Path:
    return DATASETS_DIR / name / "current.lock.json"


def current_version(name: str) -> int | None:
    lock = _load_json(lock_path_for(name))
    return int(lock["version"]) if lock else None


def next_version(name: str) -> int:
    v = current_version(name)
    return 1 if v is None else v + 1


def _canonical_text(payload: dict) -> str:
    return json.dumps(payload, indent=1, default=str, sort_keys=False)


def cmd_build(args) -> int:
    roots = [Path(r) for r in (args.roots or DEFAULT_ROOTS)]
    runs = discover_runs(roots)
    include = set(args.include or [])
    exclude = set(args.exclude or [])

    name = args.name
    # AC 5: builds are append-only; the same name always creates vN+1
    version = next_version(name)

    entries = []
    excluded_log = []
    for (exp_id, backend, rep), info in sorted(runs.items()):
        meta = info["meta"]
        status = meta.get("status")
        record = {
            "experiment_id": exp_id, "backend": backend, "rep": rep,
            "status": status, "root": info["root"],
        }
        # AC 6: non-ok runs can never be included, even when explicitly
        # requested — they are logged as exclusions with the reason.
        if status != "ok":
            record["reason"] = (f"run status {status!r} is not a valid "
                                "measurement")
            excluded_log.append(record)
            continue
        if include and exp_id not in include:
            continue
        if exp_id in exclude:
            record["reason"] = "excluded by user"
            excluded_log.append(record)
            continue
        definition = load_definition(exp_id)
        rep_dir = Path(info["dir"])
        samples = _load_json(rep_dir / "samples.json") or []
        final = _load_json(rep_dir / "final.json")
        readouts = _load_json(rep_dir / "readouts.json") or []
        ic = meta.get("initial_conditions") or {}
        prov = meta.get("provenance") or {}
        entries.append({
            # identity / provenance (AC 4)
            "source_implementation": backend,  # original = Android game
            "experiment_id": exp_id,
            "definition_hash": meta.get("definition_hash"),
            "run_rep": meta.get("repetition"),
            # AC 2: definition + initial conditions + parameters
            "definition": definition,
            "initial_conditions": ic,
            "measurement": {
                "interval_s": ic.get("measure_every_s"),
                "duration_s": ic.get("duration_s"),
                "n_samples": len(samples),
                "time_series": samples,   # AC 3
                "final_state": final,     # AC 3
                "final_readouts": readouts,
            },
            "timestamps": {
                "started": meta.get("started_iso"),
                "finished": meta.get("finished_iso"),
                "wall_seconds": meta.get("duration_wall"),
            },
            "environment": {
                "provenance": prov,
                "native": meta.get("native"),
            },
            "evidence": {
                "meta_sha256": info["sha256_meta"],
                "result_dir": info["dir"],
            },
        })

    if not entries:
        print("no ok runs matched the selection; dataset not created")
        print(f"  (runs seen/excluded: {len(excluded_log)})")
        return 1

    payload = {
        "schema": 1,
        "dataset": name,
        "version": version,
        "created": _now_iso(),
        "generated_by": "us014-dataset/dataset.py",
        "selection": {
            "include": sorted(include) or
            (["<all ok runs in roots>"] if args.all_ok else []),
            "exclude": sorted(exclude),
            "roots": [str(r) for r in roots],
            "n_included": len(entries),
            "n_excluded": len(excluded_log),
        },
        "exclusions": excluded_log,
        "backends_present": sorted({e["source_implementation"]
                                    for e in entries}),
        "entries": entries,
    }
    payload["sha256"] = _sha256_text(_canonical_text(payload))
    text = _canonical_text(payload)

    base = DATASETS_DIR / name
    vdir = base / f"v{version}"
    if vdir.exists():  # defensive: versions are append-only
        print(f"version {version} already exists — refusing to overwrite")
        return 1
    vdir.mkdir(parents=True, exist_ok=True)
    vfile = vdir / "dataset.json"
    tmp = vfile.with_suffix(".json.tmp")
    tmp.write_text(text, encoding="utf-8")
    tmp.replace(vfile)
    lock = {"dataset": name, "version": version,
            "file": str(vfile.relative_to(WORKSPACE)),
            "sha256": payload["sha256"], "created": _now_iso()}
    lpath = lock_path_for(name)
    ltmp = lpath.with_suffix(".json.tmp")
    ltmp.write_text(json.dumps(lock, indent=1), encoding="utf-8")
    ltmp.replace(lpath)

    counts = {}
    for e in entries:
        counts[e["source_implementation"]] = \
            counts.get(e["source_implementation"], 0) + 1
    print(f"dataset {name} v{version}: {len(entries)} entries "
          f"({', '.join(f'{k}={v}' for k, v in sorted(counts.items()))}), "
          f"{len(excluded_log)} excluded")
    print(f"  file: {vfile.relative_to(WORKSPACE)}")
    return 0


def cmd_list(args) -> int:
    if not DATASETS_DIR.is_dir():
        print("no datasets yet")
        return 0
    for name_dir in sorted(DATASETS_DIR.iterdir()):
        lock = _load_json(name_dir / "current.lock.json")
        if not lock:
            print(f"{name_dir.name}: no current lock")
            continue
        data = _load_json(WORKSPACE / lock["file"]) or {}
        n = len(data.get("entries", []))
        print(f"{name_dir.name}: v{lock['version']} ({n} entries, "
              f"{lock['created']}) sha={lock['sha256'][:12]}")
    return 0


def _current_dataset(name: str):
    lock = _load_json(lock_path_for(name))
    if not lock:
        return None, None, None
    data = _load_json(WORKSPACE / lock["file"])
    return lock, data, lock["file"]


def cmd_inspect(args) -> int:
    lock, data, _ = _current_dataset(args.name)
    if not data:
        print(f"dataset {args.name!r} not found")
        return 1
    entries = data["entries"]
    if args.backend:
        entries = [e for e in entries
                   if e["source_implementation"] == args.backend]
    print(f"{data['dataset']} v{data['version']} "
          f"(sha {data['sha256'][:12]})")
    sel = data["selection"]
    excl = data.get("exclusions") or []
    print(f"  include: {sel['include']}")
    print(f"  exclude: {sel['exclude'] or '-'} | logged exclusions: "
          f"{len(excl)}")
    for e in entries:
        m = e["measurement"]
        prov = (e["environment"].get("provenance") or {})
        commit = ((prov.get("git") or {}).get("commit") or "?")[:8]
        print(f"  {e['experiment_id']:35s} {e['source_implementation']:8s} "
              f"rep={e['run_rep']} samples={m['n_samples']:3d} "
              f"final={'y' if m['final_state'] else 'n'} "
              f"readouts={len(m['final_readouts'])} git={commit}")
    return 0


def cmd_verify(args) -> int:
    lock, data, rel = _current_dataset(args.name)
    if not data:
        print(f"dataset {args.name!r} not found")
        return 1
    payload = dict(data)
    stored = payload.pop("sha256")
    current = _sha256_text(_canonical_text(payload))
    if current == stored and (lock is None or lock["sha256"] == stored):
        print(f"OK: {args.name} v{data['version']} intact "
              f"(sha {stored[:12]})")
        return 0
    print(f"MODIFIED: stored {stored[:12]} vs current {current[:12]} — "
          "the dataset changed after creation; calibration results based "
          "on it are no longer interpretable")
    return 1


def cmd_load(args) -> int:
    lock, data, rel = _current_dataset(args.name)
    if not data:
        print(f"dataset {args.name!r} not found")
        return 1
    print(str((WORKSPACE / rel).resolve()))
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(prog="dataset.py", description=__doc__)
    sub = ap.add_subparsers(dest="cmd", required=True)
    b = sub.add_parser("build")
    b.add_argument("name")
    b.add_argument("--include", nargs="*", default=None)
    b.add_argument("--exclude", nargs="*", default=None)
    b.add_argument("--roots", nargs="*", default=None)
    b.add_argument("--all-ok", action="store_true",
                   help="explicit flag: include every ok run in roots")
    sub.add_parser("list")
    i = sub.add_parser("inspect")
    i.add_argument("name")
    i.add_argument("--backend", default=None,
                   choices=["original", "rust"])
    v = sub.add_parser("verify")
    v.add_argument("name")
    l = sub.add_parser("load")
    l.add_argument("name")
    args = ap.parse_args()
    if args.cmd == "build":
        if not (args.all_ok or args.include or args.roots):
            print("build requires --include <ids>, --all-ok, or explicit "
                  "--roots (selection must be deliberate, AC 7)")
            return 2
        return cmd_build(args)
    if args.cmd == "list":
        return cmd_list(args)
    if args.cmd == "inspect":
        return cmd_inspect(args)
    if args.cmd == "verify":
        return cmd_verify(args)
    if args.cmd == "load":
        return cmd_load(args)
    return 2


if __name__ == "__main__":
    sys.exit(main())