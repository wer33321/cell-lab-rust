"""US-006: experiment executor + CLI (AC 4, 5, 6, 7, 8, 9, 10).

Runs neutral experiment definitions against registered backends with
repetitions, records results SEPARATELY from definitions (results only
reference the definition id + hash), and reports failure/incomplete states
explicitly â€” never silently.

Usage:
    python runner.py list
    python runner.py validate [ID ...]
    python runner.py run ID --backend rust --reps 2 --out results
    python runner.py run --all --out results
    python runner.py new my-experiment        # scaffold a definition file
"""
from __future__ import annotations

import argparse
import json
import os
import sys
import threading
import time
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime, timezone
from pathlib import Path

FRAMEWORK_DIR = Path(__file__).resolve().parent
WORKSPACE = FRAMEWORK_DIR.parent
sys.path.insert(0, str(FRAMEWORK_DIR))
sys.path.insert(0, str(WORKSPACE / "knowledge"))

from backends import available_backends, get_backend  # noqa: E402
from schema import Experiment, discover  # noqa: E402

DEFAULT_EXPERIMENT_ROOTS = [FRAMEWORK_DIR / "experiments"]
DEFAULT_RESULTS = FRAMEWORK_DIR / "results"


def _now_iso() -> str:
    return datetime.now(timezone.utc).isoformat(timespec="seconds")


def _write(path: Path, data) -> None:
    """Atomic write (tmp + os.replace): a crash mid-write can never leave a
    half-written results file behind (US-011 AC 9)."""
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_suffix(path.suffix + ".tmp")
    tmp.write_text(json.dumps(data, indent=1, default=str), encoding="utf-8")
    tmp.replace(path)


def experiment_roots(extra: list[str] | None) -> list[Path]:
    roots = list(DEFAULT_EXPERIMENT_ROOTS)
    if extra:
        roots += [Path(p) for p in extra]
    return roots


# Provenance is identical for every repetition/backend of one runner
# invocation, so capture it once and reuse (pure speed; identical output).
_PROV_CACHE: dict[str, dict] = {}
_PROV_LOCK = threading.Lock()


def _provenance(backend_name: str) -> dict:
    key = "original" if backend_name == "original" else "rust"
    with _PROV_LOCK:
        if key not in _PROV_CACHE:
            try:
                import provenance
                _PROV_CACHE[key] = provenance.collect_provenance(
                    include_apk=key == "original")
            except Exception as exc:  # provenance must never block a run
                _PROV_CACHE[key] = {"error":
                                    f"provenance capture failed: {exc}"}
        return _PROV_CACHE[key]


_PRINT_LOCK = threading.Lock()


def _print(*args, **kwargs) -> None:
    # flush so redirected log files (and the progress parser built on them)
    # always see completed lines instead of waiting on the stdout buffer
    kwargs.setdefault("flush", True)
    with _PRINT_LOCK:
        print(*args, **kwargs)


def run_experiment(experiment: Experiment, backend_name: str,
                   repetitions: int, out_root: Path) -> list[dict]:
    backend = get_backend(backend_name)
    base = out_root / experiment.id / backend_name
    prov = _provenance(backend_name)
    metas = []
    for rep in range(repetitions):
        started = _now_iso()
        _print(f"[{experiment.id}/{backend_name}] rep {rep + 1}/{repetitions} "
              f"starting...")
        try:
            meta = backend.execute(experiment, rep + 1, base / f"rep-{rep + 1}")
        except Exception as exc:  # backend crash -> explicit failure (AC 7)
            # US-011 AC 9: salvage samples the backend flushed incrementally
            # during the run before it died, instead of losing them.
            salvaged = []
            partial = base / f"rep-{rep + 1}" / "samples.partial.json"
            if partial.is_file():
                try:
                    salvaged = json.loads(partial.read_text(encoding="utf-8"))
                except Exception:
                    salvaged = []
            meta = {
                "backend": backend_name,
                "experiment_id": experiment.id,
                "definition_hash": experiment.definition_hash,
                "repetition": rep + 1,
                "status": "failed",
                "error": f"executor caught {type(exc).__name__}: {exc}"
                + (f"; salvaged {len(salvaged)} partial sample(s)"
                   if salvaged else ""),
                "started_wall": time.time(),
                "ended_wall": time.time(),
                "duration_wall": 0,
                "initial_conditions": backend._initial_conditions(experiment),
                "samples": salvaged, "final": None, "readouts": [],
                "native": {},
            }
        meta.setdefault("started_iso", started)
        meta.setdefault("provenance", prov)
        meta["finished_iso"] = _now_iso()
        _write(base / f"rep-{rep + 1}" / "meta.json", meta)
        _write(base / f"rep-{rep + 1}" / "samples.json", meta.get("samples", []))
        partial = base / f"rep-{rep + 1}" / "samples.partial.json"
        if partial.exists():  # samples are fully persisted now
            partial.unlink(missing_ok=True)
        if meta.get("final") is not None:
            _write(base / f"rep-{rep + 1}" / "final.json", meta["final"])
        if meta.get("readouts"):
            _write(base / f"rep-{rep + 1}" / "readouts.json",
                   meta["readouts"])
        verdict = meta["status"]
        symbol = {"ok": "PASS", "failed": "FAIL", "incomplete": "PARTIAL"}
        _print(f"[{experiment.id}/{backend_name}] rep {rep + 1}: "
              f"{symbol.get(verdict, verdict)}"
              + (f" ({meta.get('error')})" if meta.get("error") else ""))
        metas.append(meta)
    _write(base / "summary.json", {
        "experiment_id": experiment.id,
        "backend": backend_name,
        "repetitions": repetitions,
        "definitions_are_separate": experiment.source_path,
        "results": [
            {"repetition": m["repetition"], "status": m["status"],
             "duration_wall": m["duration_wall"],
             "samples": len(m.get("samples", []))} for m in metas
        ],
    })
    return metas


def cmd_list(args) -> int:
    found = discover(experiment_roots(args.dirs))
    for exp in found.values():
        print(f"{exp.id:24s} backends={','.join(exp.backends):20s} "
              f"reps={exp.repetitions} dur={exp.duration_s}s  "
              f"({exp.source_path})")
    print(f"\nregistered backends: {', '.join(available_backends())}")
    return 0 if found else 1


def cmd_validate(args) -> int:
    found = discover(experiment_roots(args.dirs))
    targets: list[Experiment] = [found[i] for i in args.ids if i in found]
    for target in args.ids:
        if target in found:
            continue
        path = Path(target)  # allow validating an arbitrary file directly
        if path.is_file():
            try:
                targets.append(Experiment.from_file(path))
            except Exception as exc:
                print(f"BAD  {path.name}: {exc}")
        else:
            print(f"unknown experiment {target!r}")
    if not targets and not args.ids:
        targets = list(found.values())
    bad = 0
    for exp in targets:
        try:
            exp.validate()
            print(f"OK   {exp.id}")
        except Exception as exc:
            print(f"BAD  {exp.id}: {exc}")
            bad += 1
    return 1 if bad else 0


def cmd_run(args) -> int:
    found = discover(experiment_roots(args.dirs))
    if args.all:
        selected = list(found.values())
        if not selected:
            print("no experiments discovered")
            return 1
    else:
        if not args.ids:
            print("run requires an experiment id or --all")
            return 1
        selected = []
        for target in args.ids:
            if target in found:
                selected.append(found[target])
                continue
            path = Path(target)
            if path.is_file():
                selected.append(Experiment.from_file(path))
            else:
                print(f"unknown experiment {target!r}")
                return 1
    out_root = Path(args.out)
    total_failed = 0
    # Build the work list. Rust tasks are independent processes and can run
    # concurrently; backends that drive one shared device (the Android/WSA
    # 'original' backend, via adb) stay strictly serial.
    tasks: list[tuple[Experiment, str, int]] = []
    for exp in selected:
        backends = [args.backend] if args.backend else exp.backends
        for backend_name in backends:
            if backend_name not in available_backends():
                _print(f"[{exp.id}] backend {backend_name!r} not registered "
                       f"(have: {available_backends()})")
                total_failed += 1
                continue
            reps = args.reps if args.reps is not None else exp.repetitions
            tasks.append((exp, backend_name, reps))

    SERIAL_BACKENDS = {"original"}  # drives Android devices via adb lanes
    # Each worker is a short-lived subprocess; slight oversubscription wins
    # because process-spawn overhead overlaps with simulation time.
    jobs = args.jobs if args.jobs else max(
        1, min(16, (os.cpu_count() or 2) * 2))
    failed_lock = threading.Lock()

    def _do(exp: Experiment, backend_name: str, reps: int) -> int:
        metas = run_experiment(exp, backend_name, reps, out_root)
        return sum(1 for m in metas if m["status"] != "ok")

    def _accumulate(bad: int) -> None:
        nonlocal total_failed
        with failed_lock:
            total_failed += bad

    rust_tasks = [t for t in tasks if t[1] not in SERIAL_BACKENDS]
    serial_tasks = [t for t in tasks if t[1] in SERIAL_BACKENDS]

    # Tier 2: device lanes. Original-backend experiments run concurrently,
    # one per reachable Android device (WSA + any AVD lanes in
    # us006-framework/devices.json). With a single device this degenerates
    # to exactly the old serial behaviour; the per-device lock keeps the
    # same device from ever being double-booked.
    lanes = 1
    if serial_tasks:
        try:
            import original_backend  # importing registers the backend
            lanes = max(1, original_backend.device_count())
        except Exception as exc:
            _print(f"device-lane detection failed ({exc}); "
                   "original tasks run serially on one device")
    if lanes > 1:
        _print(f"original tasks will run on {lanes} device lane(s) "
               "in parallel")
    lane_workers = lanes if lanes > 1 else 1

    if jobs <= 1 or not rust_tasks:
        if serial_tasks and lane_workers > 1:
            with ThreadPoolExecutor(max_workers=lane_workers) as pool:
                futures = [pool.submit(_do, exp, b, r)
                           for exp, b, r in serial_tasks]
                for fut in futures:
                    try:
                        _accumulate(fut.result())
                    except Exception as exc:
                        _print(f"worker error: {exc}")
                        with failed_lock:
                            total_failed += 1
            for exp, backend_name, reps in rust_tasks:
                _accumulate(_do(exp, backend_name, reps))
        else:
            for exp, backend_name, reps in tasks:
                _accumulate(_do(exp, backend_name, reps))
    else:
        with ThreadPoolExecutor(max_workers=jobs) as pool:
            futures = [pool.submit(_do, exp, b, r)
                       for exp, b, r in rust_tasks]
            for fut in futures:
                try:
                    _accumulate(fut.result())
                except Exception as exc:
                    _print(f"worker error: {exc}")
                    with failed_lock:
                        total_failed += 1
            # serial (adb) tasks: one pool worker per device lane
            if serial_tasks and lane_workers > 1:
                with ThreadPoolExecutor(max_workers=lane_workers) as pool2:
                    futures2 = [pool2.submit(_do, exp, b, r)
                                for exp, b, r in serial_tasks]
                    for fut in futures2:
                        try:
                            _accumulate(fut.result())
                        except Exception as exc:
                            _print(f"worker error: {exc}")
                            with failed_lock:
                                total_failed += 1
            else:
                for exp, backend_name, reps in serial_tasks:
                    _accumulate(_do(exp, backend_name, reps))
    _print(f"\ndone: {total_failed} non-ok repetition(s)")
    return 1 if total_failed else 0


def cmd_new(args) -> int:
    template = {
        "schema": 1,
        "id": args.name,
        "name": args.name.replace("-", " ").title(),
        "description": "",
        "backends": ["rust", "original"],
        "repetitions": 1,
        "duration_s": 60,
        "measure_every_s": 3,
        "parameters": {"salinity": 0.6},
        "checkboxes": {"cell_aging": True},
        "entities": [{"kind": "phagocyte", "position": [0.0, 0.0],
                      "count": 1}],
        "feed": 10,
        "plate": {},
        "measure_final": True,
    }
    target = Path(args.path) if args.path else \
        DEFAULT_EXPERIMENT_ROOTS[0] / f"{args.name}.json"
    target.write_text(json.dumps(template, indent=2), encoding="utf-8")
    print(f"wrote {target}")
    return 0


def main(argv: list[str] | None = None) -> int:
    # make sibling backends importable for registration side effects
    import original_backend  # noqa: F401  (registers 'original')
    import rust_backend  # noqa: F401  (registers 'rust')

    ap = argparse.ArgumentParser(prog="runner.py",
                                 description=__doc__)
    ap.add_argument("--dirs", action="append", default=None,
                    help="extra experiment directories to scan")
    sub = ap.add_subparsers(dest="cmd", required=True)

    sub.add_parser("list")
    v = sub.add_parser("validate")
    v.add_argument("ids", nargs="*", help="experiment ids or file paths")
    r = sub.add_parser("run")
    r.add_argument("ids", nargs="*", help="experiment ids or file paths")
    r.add_argument("--all", action="store_true")
    r.add_argument("--backend", choices=None,
                   help="force one backend (default: experiment's own list)")
    r.add_argument("--reps", type=int, default=None,
                   help="override repetitions")
    r.add_argument("--jobs", type=int, default=None,
                   help="parallel rust experiment workers "
                        "(default: min(8, cpu count); original stays serial)")
    r.add_argument("--out", default=str(DEFAULT_RESULTS))
    n = sub.add_parser("new")
    n.add_argument("name")
    n.add_argument("--path", default=None)

    args = ap.parse_args(argv)
    if args.cmd == "list":
        return cmd_list(args)
    if args.cmd == "validate":
        return cmd_validate(args)
    if args.cmd == "run":
        return cmd_run(args)
    if args.cmd == "new":
        return cmd_new(args)
    return 2


if __name__ == "__main__":
    raise SystemExit(main())
