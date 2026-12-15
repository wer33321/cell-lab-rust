"""US-012: end-to-end workflow orchestrator.

One command per experiment: select -> validate -> execute on BOTH
backends -> compare -> rebuild the dashboard. Every stage is logged with
timestamps, per-stage exit codes, and captured output tails; a stage log
(`pipeline-report.json` + console) makes failures diagnosable without
re-running the experiment (AC 7). Experiments are re-runnable by id —
configuration always comes from the persisted definition file, never
reconstructed manually (AC 8).

Stages:
  preflight   adb/device + rust binary reachability checks
  rust        execute on the rust implementation (subprocess, fast)
  original    execute on the original game via WSA (subprocess, minutes)
  compare     us009-compare over the result root
  dashboard   regenerate us010-dashboard site/

Usage:
    python pipeline.py list                     # dual-backend experiments
    python pipeline.py run <id> [--out DIR]     # full workflow, one id
    python pipeline.py run <id> --only rust     # skip original stage
    python pipeline.py run <id> --skip compare,dashboard
"""
from __future__ import annotations

import argparse
import json
import subprocess
import sys
import time
from datetime import datetime, timezone
from pathlib import Path

HERE = Path(__file__).resolve().parent
WORKSPACE = HERE.parent
CATALOG_DIR = WORKSPACE / "us007-catalog" / "experiments"
DEFAULT_OUT = WORKSPACE / "us009-compare" / "results-e2e"


def _now_iso() -> str:
    return datetime.now(timezone.utc).isoformat(timespec="seconds")


def _run_stage(name: str, cmd: list[str], cwd: Path, report: dict,
               tail_lines: int = 12) -> bool:
    """Execute one stage, log start/end/exit code + output tail."""
    entry = {"stage": name, "cmd": " ".join(str(c) for c in cmd),
             "started_iso": _now_iso(), "status": "pending"}
    report["stages"].append(entry)
    print(f"\n=== [{name}] {' '.join(str(c) for c in cmd[:4])}... ===")
    t0 = time.monotonic()
    try:
        proc = subprocess.run([str(c) for c in cmd], cwd=str(cwd),
                              capture_output=True, text=True, timeout=3600)
        out = (proc.stdout or "") + (proc.stderr or "")
        entry["exit_code"] = proc.returncode
        entry["output_tail"] = out.strip().splitlines()[-tail_lines:]
        entry["status"] = "ok" if proc.returncode == 0 else "failed"
        entry["seconds"] = round(time.monotonic() - t0, 1)
        for line in entry["output_tail"]:
            print(f"  {line}")
        if proc.returncode != 0:
            print(f"  !! stage {name} FAILED (exit {proc.returncode}); "
                  f"full output shown above")
            return False
        return True
    except subprocess.TimeoutExpired:
        entry["status"] = "timeout"
        entry["seconds"] = round(time.monotonic() - t0, 1)
        print(f"  !! stage {name} TIMED OUT (1h cap)")
        return False
    except Exception as exc:
        entry["status"] = "error"
        entry["error"] = f"{type(exc).__name__}: {exc}"
        entry["seconds"] = round(time.monotonic() - t0, 1)
        print(f"  !! stage {name} ERRORED: {exc}")
        return False


def discover_dual() -> dict:
    """id -> definition path for experiments declaring both backends."""
    out = {}
    roots = [CATALOG_DIR, WORKSPACE / "us006-framework" / "experiments"]
    for root in roots:
        for p in sorted(root.glob("*.json")):
            try:
                d = json.loads(p.read_text(encoding="utf-8"))
            except json.JSONDecodeError:
                continue
            backends = set(d.get("backends") or [])
            if {"rust", "original"} <= backends:
                out.setdefault(d["id"],
                               {"path": p, "duration_s": d.get("duration_s")})
    return out


def cmd_list(args) -> int:
    dual = discover_dual()
    for exp_id in sorted(dual):
        info = dual[exp_id]
        print(f"{exp_id:38s} dur={info['duration_s']}s  "
              f"({Path(info['path']).parent.name})")
    print(f"\n{len(dual)} dual-backend experiments ready")
    return 0


def _save(out: Path, report: dict) -> None:
    p = out / report["experiment_id"] / "pipeline-report.json"
    p.parent.mkdir(parents=True, exist_ok=True)
    tmp = p.with_suffix(".json.tmp")
    tmp.write_text(json.dumps(report, indent=1), encoding="utf-8")
    tmp.replace(p)


def cmd_run(args) -> int:
    dual = discover_dual()
    if args.id not in dual:
        print(f"unknown or not-dual experiment {args.id!r}; "
              f"run `pipeline.py list` to see candidates")
        return 2
    out = Path(args.out) if args.out else DEFAULT_OUT
    out.mkdir(parents=True, exist_ok=True)
    skip = {s.strip() for s in (args.skip or "").split(",") if s.strip()}
    only = {s.strip() for s in (args.only or "").split(",") if s.strip()}
    report = {"experiment_id": args.id, "definition": str(
        dual[args.id]["path"]), "out": str(out), "started_iso": _now_iso(),
        "stages": [], "workflow": "pass"}
    py = sys.executable
    runner = WORKSPACE / "us006-framework" / "runner.py"
    dirs_arg = ["--dirs", str(CATALOG_DIR)]
    run_cmd = [py, runner] + dirs_arg + ["run", args.id, "--out", str(out)]
    need_rust = (not only) or "rust" in only
    need_original = (not only) or "original" in only

    # preflight: rust binary + adb reachability (AC 7 early diagnostics)
    if "preflight" not in skip:
        ok = True
        if need_original:
            adb = Path.home() / ".rea-tools" / "platform-tools" / "adb.exe"
            try:
                dev = subprocess.run([str(adb), "devices"],
                                     capture_output=True, text=True,
                                     timeout=10).stdout
                if "device" not in dev:
                    ok = False
                    print("preflight: no ADB device connected")
            except Exception as exc:
                ok = False
                print(f"preflight: adb unreachable: {exc}")
        if need_rust and not (WORKSPACE / "target" / "debug" /
                              "cell-lab-rust.exe").is_file():
            print("preflight: rust binary missing (build with cargo build)")
            ok = False
        report["stages"].append({"stage": "preflight",
                                 "status": "ok" if ok else "failed"})
        if not ok and not args.force:
            report["workflow"] = "failed-at-preflight"
            _save(out, report)
            return 1

    if need_rust and "rust" not in skip:
        _run_stage("rust-validate", [py, runner] + dirs_arg +
                   ["validate", args.id], WORKSPACE, report)
        if not _run_stage("rust", run_cmd + ["--backend", "rust"],
                          WORKSPACE, report):
            report["workflow"] = "failed-at-rust"
            _save(out, report)
            print(f"\nDiagnostics: rust stage output above; result dir "
                  f"{out / args.id / 'rust'}")
            return 1

    if need_original and "original" not in skip:
        if not _run_stage("original", run_cmd, WORKSPACE, report):
            report["workflow"] = "failed-at-original"
            _save(out, report)
            print("\nDiagnostics: original stage output above; WSA app "
                  "state may need manual recovery")
            return 1

    if "compare" not in skip:
        # compare over ALL default roots: results-e2e is scanned last, so
        # this run's results supersede older copies of the same experiment
        # in the shared comparison report the dashboard reads.
        if not _run_stage("compare", [py, WORKSPACE / "us009-compare" /
                                      "compare.py"],
                          WORKSPACE, report, tail_lines=25):
            report["workflow"] = "failed-at-compare"
            _save(out, report)
            return 1

    if "dashboard" not in skip:
        if not _run_stage("dashboard", [py, WORKSPACE / "us010-dashboard" /
                                        "build_dashboard.py"],
                          WORKSPACE, report):
            report["workflow"] = "failed-at-dashboard"
            _save(out, report)
            return 1

    report["finished_iso"] = _now_iso()
    report["workflow"] = "pass"
    _save(out, report)
    print(f"\nWORKFLOW PASS: {args.id} -> results in {out}")
    print(f"  stage log: {out / args.id / 'pipeline-report.json'}")
    print(f"  dashboard: us010-dashboard/site/index.html (Comparison view)")
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(prog="pipeline.py", description=__doc__)
    sub = ap.add_subparsers(dest="cmd", required=True)
    sub.add_parser("list")
    r = sub.add_parser("run")
    r.add_argument("id")
    r.add_argument("--out", default=None)
    r.add_argument("--only", default=None,
                   help="comma list of backends/stages (rust,original)")
    r.add_argument("--skip", default=None,
                   help="comma list of stages to skip")
    r.add_argument("--force", action="store_true",
                   help="run even if preflight fails")
    args = ap.parse_args()
    if args.cmd == "list":
        return cmd_list(args)
    return cmd_run(args)


if __name__ == "__main__":
    sys.exit(main())