"""US-020: calibration history & candidate management.

Persistent management of calibration runs and their candidate
configurations, built on top of us015 (optimiser runs) and us017
(jobs). Core safety rule (AC 5/8): candidates live in their OWN store
and are NEVER applied automatically — promotion/`export` is always an
explicit user action, and the exported file is inert until the user
applies it by hand.

Store layout (append-only, all writes atomic):

    us020-candidates/
      runs/<run-id>/run.json        provenance + settings snapshot
      runs/<run-id>/candidates.json candidate registry for that run
      exports/<name>.json           user-exported configurations

run-id is derived from the source run (`<source>:<name>` with ':' ->
'_'), so importing the same source twice updates in place instead of
duplicating.

Candidate record (AC 2) carries the best fitness, the FULL US-016
fitness breakdown, baseline comparison deltas, physical parameters, and
user metadata (label, retained/discarded).

Commands:
    import   <run-dir> [--job <id>]        ingest a us015/us017 run
    list     [<run-id>]                    runs and/or their candidates
    show     <run-id> <candidate-id>       full candidate detail
    compare  <run-id> [cand1 cand2 ...]    vs each other AND baseline (AC 3)
    label    <run-id> <cand-id> <text>     label a candidate (AC 4)
    retain   <run-id> <cand-id> [--note]   retain as promising (AC 4)
    discard  <run-id> <cand-id>            mark discarded (AC 4)
    export   <run-id> <cand-id> <name>     write exports/<name>.json (AC 7)
    selftest                                known-input tests (AC 9-ish)

No candidate is ever promoted or applied: `export` only writes the file
and prints the manual next step (AC 8).
"""
from __future__ import annotations

import argparse
import json
import os
import sys
import time
from datetime import datetime, timezone
from pathlib import Path

HERE = Path(__file__).resolve().parent
WORKSPACE = HERE.parent
sys.path.insert(0, str(WORKSPACE / "us016-fitness"))

RUNS_ROOT = HERE / "runs"
EXPORTS_ROOT = HERE / "exports"

sys.path.insert(0, str(WORKSPACE / "knowledge"))
import provenance as prov  # noqa: E402  (knowledge/provenance.py)


def _now_iso() -> str:
    return datetime.now(timezone.utc).isoformat(timespec="seconds")


def _atomic_json(path: Path, data) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = Path(str(path) + f".tmp{os.getpid()}")
    tmp.write_text(json.dumps(data, indent=1, default=str),
                   encoding="utf-8")
    tmp.replace(path)


def _read_json(path: Path):
    try:
        return json.loads(Path(path).read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError):
        return None


def run_id_for(source_run: str) -> str:
    return source_run.replace(":", "_")


def run_dir(run_id: str) -> Path:
    return RUNS_ROOT / run_id


def _cands_path(run_id: str) -> Path:
    return run_dir(run_id) / "candidates.json"


def _load_run(run_id: str) -> dict:
    return _read_json(run_dir(run_id) / "run.json") or {}


def _load_cands(run_id: str) -> dict:
    return _read_json(_cands_path(run_id)) or {}


def _save_cands(run_id: str, data: dict) -> None:
    _atomic_json(_cands_path(run_id), data)


def _require_run(run_id: str) -> bool:
    if not run_dir(run_id).exists():
        print(f"unknown run '{run_id}' — import it first "
              f"(us020-candidates/runs/{run_id})")
        return False
    return True


def _require_cand(run_id: str, cand_id: str) -> dict | None:
    reg = _load_cands(run_id)
    return (reg.get("candidates") or {}).get(cand_id)


# ------------------------------------------------------------------- import

def import_run(source_dir: Path, job_id: str | None = None) -> str:
    """Ingest us015 run artefacts (and optionally a us017 job record)
    into the persistent candidate store (AC 1/2/6)."""
    source_dir = Path(source_dir)
    result = _read_json(source_dir / "result.json")
    if not isinstance(result, dict):
        raise SystemExit(
            f"no result.json in {source_dir} — not a finished run "
            f"(incomplete runs have nothing to register)")
    rid = run_id_for(str(result.get("run", source_dir.name)))
    job = _read_json(Path(job_id) / "state.json") if job_id else None
    # software version (AC 1): git truth + rust binary hash where available
    try:
        version = prov.collect_provenance()
    except Exception:
        version = {"git": None, "rust_binary": None}
    run_meta = {
        "run_id": rid,
        "source_dir": str(source_dir),
        "job": job_id,
        "imported_at": _now_iso(),
        "dataset": (result.get("base", {}) or {}).get("experiment_id"),
        "objective": result.get("objective"),
        "optimiser_settings": {
            "seed": result.get("seed"),
            "space": result.get("space"),
            "exclusions": result.get("exclusions"),
            "fitness_config": result.get("fitness_config"),
            "config_note": result.get("config_note"),
        },
        "parameter_bounds": {s["name"]: [s["lo"], s["hi"]]
                             for s in (result.get("space") or [])},
        "software_version": version,
        "reproduce_hint": (
            f"python us015-optimise/optimise.py run --dataset "
            f"{(result.get('base', {}) or {}).get('dataset')} "
            f"--experiment "
            f"{(result.get('base', {}) or {}).get('experiment_id')} "
            f"--seed {result.get('seed')} "
            f"(plus --include of the space names)"),
    }
    # candidate registry: the finished run yields the best candidate plus
    # per-generation bests as additional candidates (AC 2, 6)
    reg: dict = {"run_id": rid, "candidates": {}}
    best = {
        "candidate_id": "best",
        "origin": "final",
        "fitness": result.get("best_fitness"),
        "parameters": result.get("best_parameters"),
        "normalized": result.get("best_normalized"),
        "fitness_breakdown": result.get("fitness_breakdown"),
        "baseline_fitness": result.get("baseline_fitness"),
        "baseline_comparison": result.get("baseline_comparison"),
        "improved_over_baseline": result.get("improved_over_baseline"),
        "label": "best of run",
        "retained": False,
        "discarded": False,
        "imported_at": _now_iso(),
    }
    reg["candidates"][best["candidate_id"]] = best
    hist_path = source_dir / "history.json"
    hist = _read_json(hist_path)
    if isinstance(hist, list):
        for entry in hist:
            gi = entry.get("generation")
            if gi is None:
                continue
            cid = f"gen{gi}"
            if cid in reg["candidates"]:
                continue
            evs = entry.get("evaluations") or []
            good = [e for e in evs
                    if isinstance(e.get("f"), (int, float))]
            if not good:
                continue
            top = min(good, key=lambda e: e["f"])
            reg["candidates"][cid] = {
                "candidate_id": cid,
                "origin": f"generation {gi}",
                "fitness": entry.get("best_f"),
                "parameters": top.get("params"),
                "fitness_components": (top.get("fitness_components")
                                       or top.get("components")),
                "severe_hits": top.get("severe_hits"),
                "n_invalid": entry.get("n_invalid", 0),
                "label": f"generation {gi} best",
                "retained": False,
                "discarded": False,
                "imported_at": _now_iso(),
            }
    if job:
        run_meta["job_state_at_import"] = {
            k: job.get(k) for k in
            ("status", "current_generation", "generations_done",
             "evaluations_total", "evaluations_invalid", "best_fitness")}
    _atomic_json(run_dir(rid) / "run.json", run_meta)
    _save_cands(rid, reg)
    print(f"imported '{rid}': {len(reg['candidates'])} candidates, "
          f"bounds+seed+version recorded, reproduce hint stored")
    return rid


# -------------------------------------------------------------- list/show

def cmd_list(filter_run: str | None) -> int:
    if not RUNS_ROOT.exists():
        print("(no imported runs)")
        return 0
    for d in sorted(RUNS_ROOT.iterdir()):
        if not d.is_dir():
            continue
        meta = _read_json(d / "run.json") or {}
        reg = _read_json(d / "candidates.json") or {}
        cands = reg.get("candidates") or {}
        print(f"run {meta.get('run_id', d.name)}")
        print(f"  dataset={meta.get('dataset')} "
              f"seed={meta.get('optimiser_settings', {}).get('seed')} "
              f"imported={meta.get('imported_at')}")
        if filter_run is None or filter_run == d.name:
            for c in cands.values():
                flags = ("retained" if c.get("retained")
                         else "discarded" if c.get("discarded") else
                         "unlabeled")
                print(f"    {c['candidate_id']:<10} f={c.get('fitness')} "
                      f"[{flags}] {c.get('label') or ''}")
    return 0


def cmd_show(run_id: str, cand_id: str) -> int:
    if not _require_run(run_id):
        return 2
    c = _require_cand(run_id, cand_id)
    if c is None:
        print(f"unknown candidate '{cand_id}'")
        return 2
    print(json.dumps(c, indent=1, default=str))
    print(f"\nrun provenance: {run_dir(run_id) / 'run.json'}")
    return 0


# ---------------------------------------------------------------- compare

def cmd_compare(run_id: str, cand_ids: list[str]) -> int:
    """Compare candidates against each other and against the baseline
    (AC 3). Uses US-016 component errors + contribution visibility."""
    if not _require_run(run_id):
        return 2
    reg = _load_cands(run_id)
    cands = reg.get("candidates") or {}
    if not cand_ids:
        cand_ids = sorted(cands)
    if len(cand_ids) < 1:
        print("no candidates to compare")
        return 2

    # baseline reference per candidate: prefer each candidate's own
    # baseline_comparison, else the best candidate's baseline_fitness
    baseline_f = None
    for cid in cand_ids:
        c = cands.get(cid)
        if c and c.get("baseline_fitness") is not None:
            baseline_f = c["baseline_fitness"]
            break
    print(f"run '{run_id}' — comparing {len(cand_ids)} candidates")
    if baseline_f is not None:
        print(f"baseline (default config) fitness: {baseline_f}")
    header = f"{'candidate':<12}{'fitness':>14}{'vs baseline':>14}"
    print(header)
    rows = []
    for cid in cand_ids:
        c = cands.get(cid)
        if c is None:
            print(f"  unknown candidate '{cid}'")
            continue
        f = c.get("fitness")
        if not isinstance(f, (int, float)):
            print(f"{cid:<12}{'n/a':>14}{'n/a':>14}")
            continue
        db = ("n/a" if baseline_f is None or not isinstance(
            baseline_f, (int, float)) else f"{f - baseline_f:+.6g}")
        print(f"{cid:<12}{f:>14.6g}{str(db):>14}")
        rows.append((cid, f, c))

    # shared-component view (AC 3: per-variable transparency)
    comps: dict[str, dict[str, float]] = {}
    for cid, f, c in rows:
        bd = c.get("fitness_breakdown") or {}
        comp_list = bd.get("components") or c.get("fitness_components") or []
        for comp in comp_list:
            if comp.get("status") != "compared":
                continue
            key = f"{comp['family']}:{comp['quantity']}"
            comps.setdefault(key, {})[cid] = comp.get("error")
    if comps:
        print("\nper-component normalised errors:")
        names = [cid for cid, _, _ in rows]
        print(f"{'component':<34}" + "".join(f"{n:>12}" for n in names))
        for key, per in sorted(comps.items()):
            print(f"{key:<34}" + "".join(
                f"{(per.get(n) if isinstance(per.get(n), (int,float)) else float('nan')):>12.4g}"
                for n in names))
        # largest discrepancy per candidate (identification aid)
        print("\nworst component per candidate:")
        for cid, _, _ in rows:
            per = [(k, comps[k][cid]) for k in comps
                   if isinstance(comps[k].get(cid), (int, float))]
            if per:
                k, val = max(per, key=lambda kv: kv[1])
                print(f"  {cid}: {k} err={val:.4g}")
    return 0


# -------------------------------------------------------- user lifecycle

def cmd_label(run_id: str, cand_id: str, text: str) -> int:
    if not _require_run(run_id):
        return 2
    reg = _load_cands(run_id)
    c = (reg.get("candidates") or {}).get(cand_id)
    if c is None:
        print(f"unknown candidate '{cand_id}'")
        return 2
    c["label"] = text
    c["labeled_at"] = _now_iso()
    _save_cands(run_id, reg)
    print(f"candidate '{cand_id}' labeled: {text}")
    return 0


def cmd_retain(run_id: str, cand_id: str, note: str | None) -> int:
    if not _require_run(run_id):
        return 2
    reg = _load_cands(run_id)
    c = (reg.get("candidates") or {}).get(cand_id)
    if c is None:
        print(f"unknown candidate '{cand_id}'")
        return 2
    if c.get("discarded"):
        print(f"candidate '{cand_id}' is discarded — undeclare it is "
              f"not supported; import a fresh run instead")
        return 2
    c["retained"] = True
    c["retain_note"] = note or ""
    c["retained_at"] = _now_iso()
    _save_cands(run_id, reg)
    print(f"candidate '{cand_id}' retained (explicit decision recorded; "
          f"export it with `export` when you want to reuse it)")
    return 0


def cmd_discard(run_id: str, cand_id: str) -> int:
    if not _require_run(run_id):
        return 2
    reg = _load_cands(run_id)
    c = (reg.get("candidates") or {}).get(cand_id)
    if c is None:
        print(f"unknown candidate '{cand_id}'")
        return 2
    c["discarded"] = True
    c["discarded_at"] = _now_iso()
    _save_cands(run_id, reg)
    print(f"candidate '{cand_id}' marked discarded (record kept in "
          f"history for traceability)")
    return 0


# ------------------------------------------------------------------ export

def cmd_export(run_id: str, cand_id: str, name: str) -> int:
    """Explicit user export (AC 7/8): writes exports/<name>.json.
    The file is INERT — nothing in this system applies it automatically."""
    if not _require_run(run_id):
        return 2
    c = _require_cand(run_id, cand_id)
    if c is None:
        print(f"unknown candidate '{cand_id}'")
        return 2
    params = c.get("parameters")
    if not isinstance(params, dict) or not params:
        print(f"candidate '{cand_id}' has no parameter set to export")
        return 2
    payload = {
        "format": "us020-exported-candidate-1",
        "exported_at": _now_iso(),
        "run_id": run_id,
        "candidate_id": cand_id,
        "label": c.get("label"),
        "fitness": c.get("fitness"),
        "source_run_source_dir": _load_run(run_id).get("source_dir"),
        "provenance": {
            "seed": _load_run(run_id)
            .get("optimiser_settings", {}).get("seed"),
            "bounds": _load_run(run_id).get("parameter_bounds"),
        },
        "parameters": params,
        # explicit reminder (AC 8): inert until a user applies it
        "apply_note": (
            "This export is NOT applied automatically. To try it, feed "
            "the 'parameters' values into a us013 parameter override or "
            "an experiment spec by hand, after reviewing them."),
    }
    out = EXPORTS_ROOT / f"{name}.json"
    _atomic_json(out, payload)
    print(f"exported '{name}' from {run_id}:{cand_id} -> {out}")
    print("NOTE: nothing was applied to the game config (AC 8). Apply "
          "deliberately and after review.")
    return 0


# ----------------------------------------------------------------- selftest

def cmd_selftest() -> int:
    """Known-input tests over a synthetic fixture run (no simulation,
    no Android game, bounded). Tagged infrastructure-test by nature."""
    fails = 0

    def check(name, ok, detail=""):
        nonlocal fails
        print(("PASS " if ok else "FAIL ") + name +
              ("" if ok else f"  ({detail})"))
        fails += 0 if ok else 1

    stamp = time.strftime("%H%M%S")
    rid = run_id_for(f"selftest:{stamp}")  # = "selftest_<stamp>"
    src = RUNS_ROOT / f"__fixture-src-{stamp}"
    # synthetic finished-run fixture mirroring us015 result.json shape
    fixture = {
        "run": f"selftest:{stamp}", "finished": _now_iso(),
        "seed": 4242, "objective": "reference-dataset",
        "best_fitness": 0.8, "best_normalized": [0.5, 0.5],
        "best_parameters": {"viscosity": 1.2, "salinity": 0.4},
        "baseline_fitness": 1.1,
        "fitness_config": {"weights": None, "severe_threshold": 2.0,
                           "severe_weight": 4.0},
        "space": [{"id": "param.substrate.viscosity",
                   "name": "viscosity", "lo": 0.0, "hi": 2.0,
                   "default": 1.0},
                  {"id": "param.substrate.salinity",
                   "name": "salinity", "lo": 0.0, "hi": 1.0,
                   "default": 0.5}],
        "exclusions": {"param.substrate.density": "not included"},
        "base": {"mode": "dataset", "dataset": "calibration-ref",
                 "experiment": "salt-050-mid-salinity"},
        "fitness_breakdown": {
            "total": 0.8, "failed": False, "weights": {},
            "severe_hits": [],
            "components": [
                {"family": "time_series", "quantity": "cells",
                 "status": "compared", "error": 0.9, "weight": 1.0,
                 "contribution": 0.3},
                {"family": "time_series", "quantity": "food_mass",
                 "status": "unavailable", "error": None, "weight": 1.0,
                 "contribution": 0.0}],
        },
        "baseline_comparison": [
            {"family": "time_series", "quantity": "cells",
             "delta": -0.2, "regressed": False}],
    }
    hist = [{"generation": 1, "best_f": 1.0, "best_x": [],
             "n_invalid": 1,
             "evaluations": [
                 {"x": [], "f": 100.0, "params": None, "error": "boom",
                  "severe_hits": None, "fitness_components": None},
                 {"x": [], "f": 1.0, "params": None,
                  "severe_hits": [],
                  "fitness_components": [
                      {"family": "time_series", "quantity": "cells",
                       "status": "compared", "error": 1.0,
                       "weight": 1.0, "contribution": 0.4},
                      {"family": "categorical", "quantity": "trend",
                       "status": "compared", "error": 1.0,
                       "weight": 0.5, "contribution": 0.2}]}]}]
    _atomic_json(src / "result.json", fixture)
    _atomic_json(src / "history.json", hist)

    try:
        got = import_run(src)
        check("import registers run", got == rid, got)
        check("import records bounds/seed/version",
              _load_run(rid)["parameter_bounds"]["viscosity"] ==
              [0.0, 2.0]
              and _load_run(rid)["optimiser_settings"]["seed"] == 4242)
        reg = _load_cands(rid)
        check("candidates stored (best + generation best)",
              set(reg["candidates"]) == {"best", "gen1"})
        g1 = reg["candidates"]["gen1"]
        check("failed evaluation accounted (n_invalid) without "
              "corrupting candidate record",
              g1["n_invalid"] == 1 and g1["fitness"] == 1.0)
        check("per-candidate components stored",
              len(g1["fitness_components"]) == 2)

        # compare (AC 3)
        rc = cmd_compare(rid, ["best", "gen1"])
        check("compare runs over best+gen1", rc == 0)

        # lifecycle (AC 4)
        check("label", cmd_label(rid, "best", "my pick") == 0)
        check("retain", cmd_retain(rid, "best", "looks good") == 0)
        check("discard gen1", cmd_discard(rid, "gen1") == 0)
        reg2 = _load_cands(rid)
        check("lifecycle persisted",
              reg2["candidates"]["best"]["retained"]
              and reg2["candidates"]["best"]["label"] == "my pick"
              and reg2["candidates"]["gen1"]["discarded"])

        # export (AC 7/8)
        name = f"st-export-{stamp}"
        rc = cmd_export(rid, "best", name)
        exp_path = EXPORTS_ROOT / f"{name}.json"
        ok = rc == 0 and exp_path.exists()
        check("export writes file", ok)
        if ok:
            exp = _read_json(exp_path)
            check("export contains parameters + inert note",
                  exp["parameters"] == {"viscosity": 1.2,
                                        "salinity": 0.4}
                  and "NOT applied automatically" in exp["apply_note"])
            check("export separate from game config (AC 5)",
                  "src/sim" not in str(exp_path))
        rc = cmd_export(rid, "gen1", f"st-x2-{stamp}")
        check("candidate without usable params refuses export", rc == 2)

        # re-import stability: importing twice must not duplicate
        import_run(src)
        check("re-import is idempotent",
              set(_load_cands(rid)["candidates"]) == {"best", "gen1"})

        # missing run handling
        check("unknown run handled",
              cmd_show("nope", "x") == 2)
    finally:
        import shutil
        shutil.rmtree(src, ignore_errors=True)

    print(f"\n{'ALL SELFTEST CHECKS PASSED' if not fails else str(fails) + ' FAILURES'}")
    return 1 if fails else 0


# ---------------------------------------------------------------------- cli

def main(argv=None) -> int:
    ap = argparse.ArgumentParser(prog="candidates.py",
                                 description=__doc__.splitlines()[0])
    sub = ap.add_subparsers(dest="cmd", required=True)

    i = sub.add_parser("import")
    i.add_argument("run_dir")
    i.add_argument("--job", default=None,
                   help="optional us017 job id whose state is snapshotted")

    l = sub.add_parser("list")
    l.add_argument("run_id", nargs="?")

    s = sub.add_parser("show")
    s.add_argument("run_id")
    s.add_argument("cand")

    c = sub.add_parser("compare")
    c.add_argument("run_id")
    c.add_argument("cands", nargs="*")

    lb = sub.add_parser("label")
    lb.add_argument("run_id")
    lb.add_argument("cand")
    lb.add_argument("text")

    rt = sub.add_parser("retain")
    rt.add_argument("run_id")
    rt.add_argument("cand")
    rt.add_argument("--note", default=None)

    ds = sub.add_parser("discard")
    ds.add_argument("run_id")
    ds.add_argument("cand")

    ex = sub.add_parser("export")
    ex.add_argument("run_id")
    ex.add_argument("cand")
    ex.add_argument("name")

    sub.add_parser("selftest")

    args = ap.parse_args(argv)
    if args.cmd == "import":
        import_run(Path(args.run_dir), args.job)
        return 0
    if args.cmd == "list":
        return cmd_list(args.run_id)
    if args.cmd == "show":
        return cmd_show(args.run_id, args.cand)
    if args.cmd == "compare":
        return cmd_compare(args.run_id, args.cands)
    if args.cmd == "label":
        return cmd_label(args.run_id, args.cand, args.text)
    if args.cmd == "retain":
        return cmd_retain(args.run_id, args.cand, args.note)
    if args.cmd == "discard":
        return cmd_discard(args.run_id, args.cand)
    if args.cmd == "export":
        return cmd_export(args.run_id, args.cand, args.name)
    if args.cmd == "selftest":
        return cmd_selftest()
    return 2


if __name__ == "__main__":
    raise SystemExit(main())