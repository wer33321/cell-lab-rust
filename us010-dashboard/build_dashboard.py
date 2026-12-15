"""US-010: aggregate correctness & coverage dashboard builder.

Aggregates every artifact produced by the program into ONE self-contained
static site (no server, no dependencies — open site/index.html directly):

  experiment inventory   us006/us007 definitions  + all result runs
                         (every executed repetition = one history entry,
                         so improvements/regressions are visible over time)
  variable correctness   US-008 registry  + US-009 comparison metrics
                         (per-variable MAE/RMSE/rel-err, supporting
                         experiment counts, confirmed/caveated status)
  mechanics correctness  US-008 mechanics registry + variable roll-up
  comparisons            US-009 report + embedded time-series so the page
                         can chart original-vs-rust trajectories

Usage: python build_dashboard.py   (then open site/index.html)
"""
from __future__ import annotations

import hashlib
import json
import shutil
import sys
import time
from collections import defaultdict
from pathlib import Path

HERE = Path(__file__).parent
WORKSPACE = HERE.parent
SITE = HERE / "site"

RESULT_ROOTS = [
    WORKSPACE / "us006-framework" / "results",
    WORKSPACE / "us006-framework" / "results-verify",
    WORKSPACE / "us007-catalog" / "results-sample",
    WORKSPACE / "us009-compare" / "results",
    WORKSPACE / "us009-compare" / "results-e2e",
    WORKSPACE / "us007-catalog" / "results-x13-smoke",
]
DEF_ROOTS = [
    WORKSPACE / "us007-catalog" / "experiments",
    WORKSPACE / "us006-framework" / "experiments",
]
COMPARISON_JSON = WORKSPACE / "us009-compare" / "report" / \
    "comparison-report.json"
REGISTRY_JSON = WORKSPACE / "us008-registry" / "registry.json"
MECHANICS_JSON = WORKSPACE / "us008-registry" / "mechanics.json"
KNOWLEDGE_DIR = WORKSPACE / "knowledge"
FINDINGS_JSON = KNOWLEDGE_DIR / "findings.json"
CHANGELOG_JSONL = KNOWLEDGE_DIR / "changelog.jsonl"
UI_HTML = HERE / "index.template.html"

# US-019: calibration surfaces (read-only; the dashboard never launches
# jobs or applies candidates — actions happen via the documented CLIs)
PARAMS_JSON = WORKSPACE / "us013-params" / "parameters.json"
DATASETS_ROOT = WORKSPACE / "us014-dataset" / "datasets"
JOBS_ROOT = WORKSPACE / "us017-jobs" / "jobs"
CANDIDATES_ROOT = WORKSPACE / "us020-candidates" / "runs"
EXPORTS_ROOT = WORKSPACE / "us020-candidates" / "exports"
SENSITIVITY_ROOT = WORKSPACE / "us018-sensitivity" / "analysis"
HELDOUT_JSON = WORKSPACE / "us021-validate" / "heldout.json"


def load_json(path: Path):
    try:
        return json.loads(path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError):
        return None


def collect_definitions() -> dict:
    defs: dict[str, dict] = {}
    for root in DEF_ROOTS:
        if not root.is_dir():
            continue
        for path in sorted(root.glob("*.json")):
            data = load_json(path)
            if not data or "id" not in data:
                continue
            entry = {
                "id": data["id"],
                "name": data.get("name", data["id"]),
                "objective": data.get("objective")
                or (data.get("description") or "")[:160],
                "category": data.get("category", ""),
                "backends": data.get("backends", ["rust"]),
                "tags": data.get("tags", []),
                "repetitions": data.get("repetitions", 1),
                "duration_s": data.get("duration_s"),
                "manipulates": data.get("manipulates", []),
                "measures": data.get("measures", []),
                "entities": len(data.get("entities") or []),
            }
            defs.setdefault(entry["id"], entry)
    return defs


def collect_runs(defs: dict) -> list[dict]:
    """Every executed repetition across all result roots = history (AC 10)."""
    runs: list[dict] = []
    for root in RESULT_ROOTS:
        if not root.is_dir():
            continue
        for exp_dir in sorted(root.iterdir()):
            if not exp_dir.is_dir():
                continue
            exp_id = exp_dir.name
            for backend_dir in sorted(exp_dir.iterdir()):
                if not backend_dir.is_dir():
                    continue
                backend = backend_dir.name
                for rep_dir in sorted(backend_dir.iterdir()):
                    meta_path = rep_dir / "meta.json"
                    if not rep_dir.is_dir() or not meta_path.is_file():
                        continue
                    meta = load_json(meta_path) or {}
                    samples = load_json(rep_dir / "samples.json") or []
                    samples = [
                        {k: s.get(k) for k in
                         ("sim_seconds", "age_hours", "cells", "food_mass",
                          "births", "deaths", "bonds", "nitrates")
                         if isinstance(s.get(k), (int, float))}
                        for s in samples if isinstance(s, dict)]
                    samples = samples[:400]  # bound payload size
                    prov = meta.get("provenance") or {}
                    runs.append({
                        "experiment_id": exp_id,
                        "backend": backend,
                        "rep": rep_dir.name,
                        "root": str(root.relative_to(WORKSPACE)),
                        "status": meta.get("status"),
                        "error": meta.get("error"),
                        "finished_iso": meta.get("finished_iso"),
                        "commit": ((prov.get("git") or {}).get("commit")
                                   or "")[:12],
                        "dirty": (prov.get("git") or {}).get("dirty"),
                        "definition_hash": (meta.get("definition_hash")
                                            or "")[:12],
                        "samples": samples,
                        "n_samples": meta.get("samples") if isinstance(
                            meta.get("samples"), int) else len(samples),
                    })
    runs.sort(key=lambda r: (r["experiment_id"], r["backend"], r["rep"]))
    return runs


def collect_comparisons() -> dict:
    data = load_json(COMPARISON_JSON) or {}
    pairs = []
    for rep in data.get("pairs", []):
        entry = {
            "experiment_id": rep.get("experiment_id"),
            "status": rep.get("status"),
            "reason": rep.get("reason"),
            "notes": rep.get("notes", []),
            "run_statuses": rep.get("run_statuses"),
            "variable_comparison": rep.get("variable_comparison"),
            "trajectories": {k: v for k, v in
                             (rep.get("trajectories") or {}).items()
                             if not k.startswith("_")},
            "traj_notes": {k: v for k, v in
                           (rep.get("trajectories") or {}).items()
                           if k.startswith("_")},
            "event_timing": rep.get("event_timing"),
            "discrete_outcomes": rep.get("discrete_outcomes"),
            "final_readouts": rep.get("final_readouts"),
            "sample_counts": rep.get("sample_counts"),
        }
        pairs.append(entry)
    return {"pairs": pairs, "ranking": data.get("ranking", {})}


def collect_calibration() -> dict:
    """US-019: every recorded calibration artifact, read-only. All
    numbers come from actual stored state — nothing is invented
    (AC 12)."""
    # --- tunable parameters (AC 1/2)
    params_data = load_json(PARAMS_JSON) or {}
    params = []
    for p in params_data.get("parameters") or []:
        b = p.get("bounds") or {}
        params.append({
            "id": p.get("id"),
            "name": p.get("id", "").split(".", 2)[-1],
            "family": p.get("family"),
            "type": p.get("type"),
            "unit": p.get("unit"),
            "default": p.get("default"),
            "lo": b.get("min"), "hi": b.get("max"),
            "inclusive": b.get("inclusive"),
            "status": (p.get("semantics") or {}).get("status"),
            "enabled": bool(p.get("enabled_by_default")),
            "excluded_reason": p.get("excluded_reason"),
        })

    # --- reference datasets (AC 3)
    datasets = []
    if DATASETS_ROOT.is_dir():
        for d in sorted(DATASETS_ROOT.iterdir()):
            lock = load_json(d / "current.lock.json")
            if not isinstance(lock, dict):
                continue
            meta = {}
            dj = load_json(d / f"v{lock.get('version')}" / "dataset.json")
            if isinstance(dj, dict):
                meta = {"created": dj.get("created"),
                        "entries": len(dj.get("entries") or []),
                        "experiments": sorted({
                            e.get("experiment_id")
                            for e in (dj.get("entries") or [])})}
            datasets.append({"name": d.name, "version": lock.get("version"),
                             "sha256": str(lock.get("sha256"))[:16],
                             **meta})

    # --- calibration jobs (AC 4/5)
    jobs = []
    if JOBS_ROOT.is_dir():
        for d in sorted(JOBS_ROOT.iterdir()):
            if not d.is_dir():
                continue
            cfg = load_json(d / "job.json") or {}
            st = load_json(d / "state.json") or {}
            ctl = sorted(p.name for p in (d / "control").glob("*")) \
                if (d / "control").is_dir() else []
            jobs.append({
                "id": d.name,
                "kind": cfg.get("kind"),
                "objective": ("synthetic:" + str(cfg.get("synthetic"))
                              if cfg.get("synthetic") else
                              cfg.get("dataset")),
                "experiment": cfg.get("experiment"),
                "include": cfg.get("include"),
                "generations_budget": cfg.get("generations"),
                "popsize": cfg.get("popsize"),
                "seed": cfg.get("seed"),
                "priority": cfg.get("priority"),
                "note": cfg.get("note", ""),
                "status": st.get("status"),
                "current_generation": st.get("current_generation"),
                "generations_done": st.get("generations_done"),
                "evaluations_total": st.get("evaluations_total"),
                "evaluations_invalid": st.get("evaluations_invalid"),
                "best_fitness": st.get("best_fitness"),
                "fitness_history": st.get("fitness_history") or [],
                "updated_at": st.get("updated_at"),
                "control_signals": ctl,
                "runner_alive": bool((d / "lock").exists()),
            })

    # --- candidates + validation (AC 6/7/9)
    runs = []
    if CANDIDATES_ROOT.is_dir():
        for d in sorted(CANDIDATES_ROOT.iterdir()):
            if not d.is_dir():
                continue
            meta = load_json(d / "run.json") or {}
            reg = load_json(d / "candidates.json") or {}
            cands = []
            for cid, c in (reg.get("candidates") or {}).items():
                cands.append({
                    "candidate_id": cid,
                    "fitness": c.get("fitness"),
                    "label": c.get("label"),
                    "retained": bool(c.get("retained")),
                    "discarded": bool(c.get("discarded")),
                    "parameters": c.get("parameters"),
                    "origin": c.get("origin"),
                    "fitness_breakdown": c.get("fitness_breakdown"),
                    "fitness_components": c.get("fitness_components"),
                    "validation_status": c.get("validation_status"),
                    "last_validation": c.get("last_validation"),
                })
            val_reports = sorted((d / "validation").glob("*.json")) \
                if (d / "validation").is_dir() else []
            runs.append({
                "run_id": meta.get("run_id", d.name),
                "dataset": meta.get("dataset"),
                "seed": (meta.get("optimiser_settings") or {}).get("seed"),
                "bounds": meta.get("parameter_bounds"),
                "imported_at": meta.get("imported_at"),
                "reproduce_hint": meta.get("reproduce_hint"),
                "candidates": cands,
                "n_validation_reports": len(val_reports),
            })
    exports = []
    if EXPORTS_ROOT.is_dir():
        for p in sorted(EXPORTS_ROOT.glob("*.json")):
            e = load_json(p) or {}
            exports.append({"name": p.stem,
                            "run_id": e.get("run_id"),
                            "candidate_id": e.get("candidate_id"),
                            "fitness": e.get("fitness"),
                            "exported_at": e.get("exported_at"),
                            "n_params": len(e.get("parameters") or {}),
                            "has_apply_note": bool(
                                e.get("apply_note"))})

    # --- sensitivity analyses (AC 8)
    sensitivity = []
    if SENSITIVITY_ROOT.is_dir():
        for p in sorted(SENSITIVITY_ROOT.glob("*.json")):
            a = load_json(p) or {}
            sensitivity.append({
                "name": p.stem,
                "dataset": a.get("dataset"),
                "experiments": a.get("experiments"),
                "created_at": a.get("created_at"),
                "parameters_summary": a.get("parameters_summary") or {},
                "correlated_pairs": a.get("correlated_pairs") or [],
                "disclaimer": a.get("disclaimer"),
                "run_count": a.get("run_count"),
            })

    heldout = load_json(HELDOUT_JSON) or {}
    return {"parameters": params, "datasets": datasets, "jobs": jobs,
            "candidate_runs": runs, "exports": exports,
            "sensitivity": sensitivity, "heldout": heldout}


def collect_knowledge() -> dict:
    """US-011 knowledge store: findings, changelog (newest first, capped),
    and latest snapshot metadata."""
    findings = (load_json(FINDINGS_JSON) or {}).get("findings", [])
    changelog = []
    if CHANGELOG_JSONL.is_file():
        lines = CHANGELOG_JSONL.read_text(encoding="utf-8").splitlines()
        for line in reversed(lines[-200:]):
            try:
                e = json.loads(line)
            except json.JSONDecodeError:
                continue
            if e.get("kind") == "snapshot" and e.get("digests"):
                e = {**e, "digests": {
                    k: len(v) for k, v in e["digests"].items()}}
                e["note"] = "snapshot"
            changelog.append(e)
    return {"findings": findings, "changelog": changelog}


def build_payload() -> dict:
    defs = collect_definitions()
    runs = collect_runs(defs)
    comparisons = collect_comparisons()
    registry = load_json(REGISTRY_JSON) or {}
    mechanics = load_json(MECHANICS_JSON) or {}

    # ---- execution accounting (AC 1)
    executed = defaultdict(set)   # exp id -> set of backends with an ok run
    attempted = defaultdict(set)
    for run in runs:
        attempted[run["experiment_id"]].add(run["backend"])
        if run["status"] == "ok":
            executed[run["experiment_id"]].add(run["backend"])
    overview = {
        "total_definitions": len(defs),
        "executed_experiments": len(executed),
        "ok_runs": sum(1 for r in runs if r["status"] == "ok"),
        "non_ok_runs": sum(1 for r in runs if r["status"] != "ok"),
        "runs_total": len(runs),
        "awaiting_execution": len(defs) - len(executed),
        "failures": [
            {"experiment_id": r["experiment_id"], "backend": r["backend"],
             "rep": r["rep"], "status": r["status"], "error": r["error"]}
            for r in runs if r["status"] != "ok"],
    }

    # ---- per-run history joined to definitions (AC 10)
    run_rows = []
    for run in runs:
        d = defs.get(run["experiment_id"], {})
        run_rows.append({
            "experiment_id": run["experiment_id"],
            "name": d.get("name", run["experiment_id"]),
            "category": d.get("category", ""),
            "backend": run["backend"],
            "rep": run["rep"],
            "status": run["status"],
            "error": run["error"],
            "finished_iso": run["finished_iso"],
            "root": run["root"],
            "definition_hash": run["definition_hash"],
            "n_samples": run["n_samples"],
        })

    # ---- per-variable roll-up (AC 2, 3, 4, 5, 9, 12)
    var_rows = []
    for var in registry.get("variables", []):
        exp_links = var.get("experiments") or {}
        manip = exp_links.get("manipulated_by", [])
        meas = exp_links.get("measured_by", [])
        comp_rows = []
        for pair in comparisons["pairs"]:
            vc = pair.get("variable_comparison") or {}
            canon = var["id"].replace("var.slider.", "").replace(
                "var.checkbox.", "").replace("var.plate.", "").replace(
                "var.control.", "")
            row = vc.get(canon) or vc.get(var["id"].split(".", 1)[1])
            if row:
                comp_rows.append({"experiment_id": pair["experiment_id"],
                                  **row})
        rel_errs = [r.get("rel_error") for r in comp_rows
                    if r.get("status") == "compared"
                    and isinstance(r.get("rel_error"), (int, float))]
        var_rows.append({
            "id": var["id"],
            "name": var["name"],
            "status": var["status"],
            "uncertainty": var.get("uncertainty"),
            "description": var.get("description", ""),
            "access": var.get("access"),
            "n_manipulating": len(manip),
            "n_measuring": len(meas),
            "manipulating_sample": manip[:12],
            "measuring_count": len(meas),
            "comparison_rows": comp_rows,
            "mean_rel_error": (sum(rel_errs) / len(rel_errs)
                               if rel_errs else None),
            "max_rel_error": max(rel_errs) if rel_errs else None,
            "evidence": ("compared" if rel_errs else
                         "coverage-only" if (manip or meas) else
                         "no-experiment-evidence"),
        })

    # ---- per-mechanic roll-up (AC 3, 5, 10 mechanics)
    mech_rows = []
    var_by_id = {v["id"]: v for v in var_rows}
    for mec in mechanics.get("mechanics", []):
        var_ids = mec.get("variables", [])
        contrib = [var_by_id[v]["max_rel_error"] for v in var_ids
                   if v in var_by_id
                   and var_by_id[v].get("max_rel_error") is not None]
        mech_rows.append({
            "id": mec["id"],
            "name": mec["name"],
            "status": mec["status"],
            "description": mec.get("description", ""),
            "evidence": mec.get("evidence", ""),
            "notes": mec.get("notes"),
            "variables": var_ids,
            "variable_names": [var_by_id[v]["name"] for v in var_ids
                               if v in var_by_id],
            "n_experiments": len(mec.get("experiments", [])),
            "experiments_sample": (mec.get("experiments") or [])[:12],
            "worst_var_rel_error": max(contrib) if contrib else None,
        })

    # ---- experiment rows for the table (AC 6, 11, 12)
    comp_by_id = {p["experiment_id"]: p for p in comparisons["pairs"]}
    exec_by_id = defaultdict(dict)
    for run in runs:
        exec_by_id[run["experiment_id"]][run["backend"]] = run["status"]
    exp_rows = []
    for exp_id in sorted(defs):
        d = defs[exp_id]
        comp = comp_by_id.get(exp_id, {})
        worst = None
        for row in (comp.get("trajectories") or {}).values():
            if isinstance(row, dict) and isinstance(
                    row.get("relative_error"), (int, float)):
                worst = max(worst or 0, row["relative_error"])
        mism = len((comp.get("discrete_outcomes") or {}).get("mismatches")
                   or [])
        exp_rows.append({
            "id": exp_id,
            "name": d.get("name", exp_id),
            "category": d.get("category", ""),
            "backends": d.get("backends", []),
            "tags": d.get("tags", []),
            "objective": d.get("objective", ""),
            "manipulates": d.get("manipulates", []),
            "run_statuses": exec_by_id.get(exp_id, {}),
            "compared": bool(comp and comp.get("status") in
                             ("complete", "degraded")),
            "comparison_status": comp.get("status"),
            "worst_rel_error": worst,
            "n_mismatches": mism,
            "frozen_caveat": any("frozen-sandbox" in n
                                 for n in comp.get("notes", [])),
        })

    payload = {
        "generated": time.strftime("%Y-%m-%d %H:%M:%S"),
        "overview": overview,
        "definitions": list(defs.values()),
        "runs": run_rows,
        "variables": var_rows,
        "mechanics": mech_rows,
        "experiments": exp_rows,
        "comparisons": comparisons,
        "knowledge": collect_knowledge(),
        "calibration": collect_calibration(),
        "series": {r["experiment_id"] + "/" + r["backend"]: r["samples"]
                   for r in
                   (load_series_runs())},
    }
    return payload


def load_series_runs() -> list[dict]:
    """Series payload keyed by experiment/backend (bounded)."""
    out = []
    for root in RESULT_ROOTS:
        if not root.is_dir():
            continue
        for exp_dir in sorted(root.iterdir()):
            if not exp_dir.is_dir():
                continue
            for backend_dir in sorted(exp_dir.iterdir()):
                if not backend_dir.is_dir():
                    continue
                for rep_dir in sorted(backend_dir.iterdir()):
                    meta_path = rep_dir / "samples.json"
                    if not rep_dir.is_dir() or not meta_path.is_file():
                        continue
                    samples = load_json(meta_path) or []
                    samples = [
                        {k: s.get(k) for k in
                         ("sim_seconds", "age_hours", "cells", "food_mass",
                          "births", "deaths")
                         if isinstance(s, dict)
                         and isinstance(s.get(k), (int, float))}
                        for s in samples if isinstance(s, dict)]
                    out.append({
                        "experiment_id": exp_dir.name,
                        "backend": backend_dir.name,
                        "root": str(root.relative_to(WORKSPACE)),
                        "samples": samples[:400],
                    })
    return out


def main() -> int:
    payload = build_payload()
    SITE.mkdir(parents=True, exist_ok=True)
    data_js = "window.DATA = " + json.dumps(payload, separators=(",", ":")) \
        + ";\n"
    (SITE / "data.js").write_text(data_js, encoding="utf-8")
    template = UI_HTML.read_text(encoding="utf-8")
    (SITE / "index.html").write_text(template, encoding="utf-8")
    print(f"dashboard built at {SITE / 'index.html'}")
    cal = payload["calibration"]
    print(f"  payload: {len(data_js) / 1024:.0f} KB, "
          f"{payload['overview']['total_definitions']} definitions, "
          f"{payload['overview']['runs_total']} runs, "
          f"{len(payload['variables'])} variables, "
          f"{len(payload['mechanics'])} mechanics, "
          f"{len(payload['comparisons']['pairs'])} comparison pairs")
    print(f"  calibration: {len(cal['parameters'])} parameters, "
          f"{len(cal['datasets'])} datasets, {len(cal['jobs'])} jobs, "
          f"{len(cal['candidate_runs'])} candidate runs, "
          f"{len(cal['exports'])} exports, "
          f"{len(cal['sensitivity'])} sensitivity analyses")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())