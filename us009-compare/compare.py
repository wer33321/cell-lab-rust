"""US-009: automated comparison of identical experiments across backends.

Compares result directories produced by the US-006 executor for the SAME
experiment definition run against both implementations:

  <root>/<experiment-id>/<backend>/rep-N/{meta,samples,final,readouts}.json

Comparison layers (AC mapping):
  * pairing + definition-hash compatibility            (AC 1, 7)
  * initial-condition / realized-variable comparison   (AC 2)
  * time-series trajectory metrics per shared variable (AC 3, 4)
  * derived event timing (division/death from cell counts) (AC 5)
  * categorical / discrete outcomes                    (AC 6)
  * explicit missing/unavailable/unverified handling   (AC 7, 11)
  * per-variable and per-experiment reporting          (AC 8)
  * cross-experiment aggregation + discrepancy ranking (AC 9, 10), with
    mechanics attribution via the US-008 registry.

Outputs: comparison-report.json + COMPARISON.md in the --out directory.

Usage:
  python compare.py                      # scan default result roots
  python compare.py --roots A B --out R  # custom roots
  python compare.py --experiment ID      # restrict to one experiment
"""
from __future__ import annotations

import argparse
import json
import math
import sys
from collections import defaultdict
from pathlib import Path

HERE = Path(__file__).parent
WORKSPACE = HERE.parent

DEFAULT_ROOTS = [
    WORKSPACE / "us006-framework" / "results",
    WORKSPACE / "us006-framework" / "results-verify",
    HERE / "results",
    # US-012 end-to-end workflow root; LAST so a fresh pipeline run of an
    # experiment supersedes older copies in the roots above (last wins in
    # discover_pairs).
    HERE / "results-e2e",
]
CATALOG_DIR = WORKSPACE / "us007-catalog" / "experiments"
FRAMEWORK_EXPERIMENTS = WORKSPACE / "us006-framework" / "experiments"
MECHANICS_JSON = WORKSPACE / "us008-registry" / "mechanics.json"

# trajectory variables that can exist on BOTH backends' sample rows
SHARED_TRAJECTORY_VARS = ("cells", "food_mass", "age_hours")
# variables the original overlay simply does not expose (AC 11)
ORIGINAL_ABSENT = ("food_particles", "bonds", "nitrates", "births", "deaths",
                   "sim_seconds")

# canonical manipulation key -> registry variable id
CANONICAL_TO_VAR_ID = {}
for _name in ("radiation", "viscosity", "dynamic_friction", "static_friction",
              "nutrient_rate", "nutrient_chunk_size", "nutrient_lumpiness",
              "nutrient_lump_size", "nutrient_coating", "salinity",
              "light_amount", "light_range", "light_rotation", "gravity",
              "density", "density_gradient"):
    CANONICAL_TO_VAR_ID[_name] = f"var.slider.{_name}"
for _name in ("contamination", "kill_at_edge", "point_mutations_only",
              "cell_aging", "mobile_food"):
    CANONICAL_TO_VAR_ID[_name] = f"var.checkbox.{_name}"
CANONICAL_TO_VAR_ID["nitrates_enabled"] = "var.checkbox.nitrates_enabled"
CANONICAL_TO_VAR_ID["feed"] = "var.control.feed"
CANONICAL_TO_VAR_ID["speed"] = "var.control.speed"
for _name in ("cell_limit", "food_limit", "initial_nitrates"):
    CANONICAL_TO_VAR_ID[f"plate.{_name}"] = f"var.plate.{_name}"
CANONICAL_TO_VAR_ID["plate.dish_diameter"] = "var.plate.dish_radius"
CANONICAL_TO_VAR_ID["plate.max_age_hours"] = "var.slider.max_age_hours"
# original slider name (as realized) -> canonical key
ORIGINAL_SLIDER_TO_CANONICAL = {
    "food": "nutrient_rate", "fricd": "dynamic_friction",
    "frics": "static_friction", "food_size": "nutrient_chunk_size",
    "food_lump": "nutrient_lumpiness",
    "food_lump_size": "nutrient_lump_size",
    "food_layer": "nutrient_coating", "light": "light_amount",
    "lightRange": "light_range", "lightT": "light_rotation",
    "grav": "gravity", "dens": "density", "grad": "density_gradient",
}


def load_json(path: Path):
    try:
        return json.loads(path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError):
        return None


def discover_pairs(roots: list[Path], only: str | None) -> dict:
    """root/<exp>/<backend>/rep-N -> {exp: {backend: {"reps": [dir...]}}}"""
    found: dict[str, dict[str, dict]] = defaultdict(lambda: defaultdict(dict))
    for root in roots:
        if not root.is_dir():
            continue
        for exp_dir in sorted(root.iterdir()):
            if not exp_dir.is_dir():
                continue
            exp_id = exp_dir.name
            if only and exp_id != only:
                continue
            for backend_dir in sorted(exp_dir.iterdir()):
                if not backend_dir.is_dir():
                    continue
                reps = sorted(d for d in backend_dir.iterdir()
                              if d.is_dir() and d.name.startswith("rep-"))
                if reps:
                    found[exp_id][backend_dir.name]["reps"] = [
                        str(r) for r in reps]
                    found[exp_id][backend_dir.name]["root"] = str(root)
    return found


def load_definition(exp_id: str) -> dict | None:
    for root in (CATALOG_DIR, FRAMEWORK_EXPERIMENTS):
        path = root / f"{exp_id}.json"
        if path.is_file():
            return load_json(path)
    return None


def load_run(rep_dir: str) -> dict:
    meta = load_json(Path(rep_dir) / "meta.json") or {}
    samples = load_json(Path(rep_dir) / "samples.json") or []
    readouts = load_json(Path(rep_dir) / "readouts.json") or []
    final = load_json(Path(rep_dir) / "final.json")
    return {"meta": meta, "samples": samples, "readouts": readouts,
            "final": final}


# ------------------------------------------------------------------ metrics

def num(x):
    return isinstance(x, (int, float)) and not isinstance(x, bool)


def series_metrics(ref: list, test: list) -> dict:
    """Absolute/relative error metrics over aligned (ref, test) pairs."""
    pairs = [(r, t) for r, t in zip(ref, test) if num(r) and num(t)]
    if not pairs:
        return {"status": "unavailable",
                "reason": "no numerically paired samples"}
    diffs = [t - r for r, t in pairs]
    abs_d = [abs(d) for d in diffs]
    mae = sum(abs_d) / len(abs_d)
    rmse = math.sqrt(sum(d * d for d in diffs) / len(diffs))
    max_err = max(abs_d)
    ref_mean = sum(r for r, _ in pairs) / len(pairs)
    test_mean = sum(t for _, t in pairs) / len(pairs)
    # scale by the larger backend mean so a near-zero reference does not
    # explode the relative figure; 0/0 reads as perfect agreement
    scale = max(abs(ref_mean), abs(test_mean), 1e-9)
    if max(abs(ref_mean), abs(test_mean)) < 1e-12:
        rel = 0.0 if mae < 1e-12 else float("inf")
    else:
        rel = mae / scale
    return {
        "status": "compared",
        "n_pairs": len(pairs),
        "mean_ref": ref_mean,
        "mean_test": test_mean,
        "mae": mae,
        "rmse": rmse,
        "max_error": max_err,
        "relative_error": rel,  # MAE relative to the larger mean magnitude
        "bias": sum(diffs) / len(diffs),
    }


def cell_events(samples: list, key: str = "cells") -> list:
    """Division/death events derived from the cells series: each step where
    the count changes produces events at that sample's progress point."""
    events = []
    prev = None
    for i, s in enumerate(samples):
        c = s.get(key)
        if not num(c):
            continue
        if prev is not None and c != prev:
            events.append({"index": i, "delta": c - prev})
        prev = c
    return events


def event_timing_comparison(orig_events, rust_events) -> dict:
    if not orig_events and not rust_events:
        return {"status": "compared", "note": "no events on either side",
                "orig_events": 0, "rust_events": 0}
    if not orig_events or not rust_events:
        side = "original" if not orig_events else "rust"
        return {"status": "unavailable",
                "reason": f"no cell-count events on {side} — timing cannot "
                          f"be compared (events may exist at finer resolution "
                          f"than sampling, or structurally unavailable)"}
    n = min(len(orig_events), len(rust_events))
    idx_diffs = [abs(o["index"] - r["index"]) for o, r in
                 zip(orig_events[:n], rust_events[:n])]
    return {
        "status": "compared",
        "orig_events": len(orig_events),
        "rust_events": len(rust_events),
        "count_difference": len(orig_events) - len(rust_events),
        "first_event_index": {"original": orig_events[0]["index"],
                              "rust": rust_events[0]["index"]},
        "mean_index_offset": sum(idx_diffs) / len(idx_diffs) if idx_diffs
        else None,
        "max_index_offset": max(idx_diffs) if idx_diffs else None,
        "caveat": "events are derived at SAMPLE resolution; sub-sample "
                  "timing is invisible on both sides",
    }


def trajectory_trend(cells: list) -> str:
    vals = [c for c in cells if num(c)]
    if len(vals) < 2:
        return "insufficient-data"
    first, last = vals[0], vals[-1]
    if last > first:
        return "growing"
    if last < first:
        return "shrinking"
    return "flat"


def discrete_outcomes(definition: dict | None, runs: dict) -> dict:
    """Categorical/discrete outcome comparison (AC 6)."""
    out = {}
    plate = (definition or {}).get("plate") or {}
    cap = plate.get("cell_limit")
    for backend, run in runs.items():
        samples = run["samples"]
        cells = [s.get("cells") for s in samples if num(s.get("cells"))]
        meta = run["meta"]
        native = meta.get("native") or {}
        # both backends record spawns, under different keys (AC 7: never
        # fabricate a value for a channel the backend does not record)
        spawned = native.get("spawned_ids")
        if spawned is None:
            spawned = native.get("spawned")
        rejected = native.get("spawn_rejected")
        final_inspect = native.get("final_inspect")
        outcomes = {
            "survived_to_end": bool(cells and cells[-1] > 0),
            "trend": trajectory_trend(cells),
            "under_cap": (bool(cap) and bool(cells) and cells[-1] <= cap)
            if cap is not None else None,
            "food_present_ever": any(
                num(s.get("food_mass")) and s.get("food_mass", 0) > 0
                for s in samples),
            "spawns_accepted": len(spawned) if spawned is not None else None,
            "spawns_rejected": rejected,
            "final_inspect_hit": (bool(final_inspect.get("ok"))
                                  if isinstance(final_inspect, dict)
                                  else None),
        }
        out[backend] = outcomes
    # pairwise mismatch report
    keys = sorted(set(out.get("original", {})) | set(out.get("rust", {})))
    mismatches = []
    if "original" in out and "rust" in out:
        for k in keys:
            o, r = out["original"].get(k), out["rust"].get(k)
            if o is None or r is None:
                continue  # channel unavailable on one side (AC 11)
            if o != r:
                mismatches.append({"outcome": k, "original": o, "rust": r})
    out["mismatches"] = mismatches
    return out


# ------------------------------------------------------------------ pairing

def compare_pair(exp_id: str, pair: dict) -> dict:
    definition = load_definition(exp_id)
    report = {"experiment_id": exp_id,
              "definition_found": definition is not None,
              "backends": sorted(pair.keys())}
    if "original" not in pair or "rust" not in pair:
        report["status"] = "unpaired"
        report["reason"] = (f"only backend(s) present: {sorted(pair)} — "
                            f"a comparison requires both implementations")
        return report

    orig_dir = pair["original"]["reps"][0]
    rust_dir = pair["rust"]["reps"][0]
    orig = load_run(orig_dir)
    rust = load_run(rust_dir)
    om, rm = orig["meta"], rust["meta"]

    # a rep dir without meta.json means the run is still executing (or died
    # before writing) — that is NOT a comparison, it is missing data (AC 7)
    if not om or not rm:
        missing = [b for b, m in (("original", om), ("rust", rm)) if not m]
        report["status"] = "incomplete-run"
        report["reason"] = (f"{', '.join(missing)} run(s) have no meta.json "
                            f"yet (still executing or aborted before "
                            f"writing results)")
        return report

    # AC 1/7: pairing validity
    if om.get("definition_hash") != rm.get("definition_hash"):
        report["status"] = "incompatible"
        report["reason"] = ("definition hashes differ — the two runs were "
                            "not produced from the identical definition")
        return report
    statuses = {"original": om.get("status"), "rust": rm.get("status")}
    report["run_statuses"] = statuses
    incompletes = [b for b, s in statuses.items() if s != "ok"]
    if incompletes:
        report["status"] = "degraded"
        report["reason"] = (f"backend run(s) {incompletes} not 'ok' "
                            f"({ {b: (om if b == 'original' else rm).get('error') for b in incompletes} }) — "
                            f"comparison proceeds on available data only")
    else:
        report["status"] = "complete"

    # structural notes (AC 7/11)
    notes = []
    onative = om.get("native") or {}
    entities = (definition or {}).get("entities") or []
    if entities and onative.get("spawned"):
        notes.append("structural: the original backend spawns entities in "
                     "the microscope phase AFTER the sampling window; the "
                     "rust backend has them from tick 0 — the cells "
                     "trajectory comparison is structurally biased for "
                     "entity experiments")
    if (definition or {}).get("feed") is not None:
        notes.append("structural: discrete feed is rust-only; the original "
                     "governs food via the nutrient-rate slider")
    report["notes"] = notes

    # ---- AC 2: realized initial-condition variables
    realized = {}
    orig_applied = {}
    for entry in onative.get("applied_variables") or []:
        if entry.get("slider") and num(entry.get("value_realized")):
            canon = ORIGINAL_SLIDER_TO_CANONICAL.get(entry["slider"],
                                                     entry["slider"])
            orig_applied[canon] = entry["value_realized"]
    rust_spec = {}
    spec_path = (rust.get("meta", {}).get("native") or {}).get("spec_path")
    if spec_path:
        spec = load_json(Path(spec_path)) or {}
        rust_spec = (spec.get("substrate") or {})
    params = (definition or {}).get("parameters") or {}
    var_cmp = {}
    for canonical, intended in params.items():
        o_val = orig_applied.get(canonical)
        r_field = rust_spec.get(canonical)
        r_val = r_field if num(r_field) else None
        row = {"intended": intended, "original_realized": o_val,
               "rust_set": r_val}
        if o_val is None and r_val is None:
            row["status"] = "unavailable"
            row["reason"] = "no realized value recorded by either backend"
        elif o_val is None:
            row["status"] = "unverified"
            row["reason"] = "original realized value not recorded"
        elif r_val is None:
            row["status"] = "unverified"
            row["reason"] = "rust realized value not readable"
        else:
            abs_err = abs(o_val - r_val)
            scale = max(abs(intended), 1e-9)
            row.update({"status": "compared", "abs_error": abs_err,
                        "rel_error": abs_err / scale})
        var_cmp[canonical] = row
    report["variable_comparison"] = var_cmp

    # ---- AC 3/4: shared time-series trajectories
    os_samples, rs_samples = orig["samples"], rust["samples"]
    report["sample_counts"] = {"original": len(os_samples),
                               "rust": len(rs_samples)}
    trajs = {}
    for var in SHARED_TRAJECTORY_VARS:
        o_series = [s.get(var) for s in os_samples]
        r_series = [s.get(var) for s in rs_samples]
        has_o = any(num(v) for v in o_series)
        has_r = any(num(v) for v in r_series)
        if not has_o or not has_r:
            trajs[var] = {"status": "unavailable",
                          "reason": "series absent/constant-missing on at "
                                    "least one backend"}
            continue
        n = min(len(o_series), len(r_series))
        # index-fraction alignment: backend i-th of n samples ~ same sim
        # progress point (both sample every measure_every_s)
        aligned_o = [o_series[round(i * (len(o_series) - 1) / max(n - 1, 1))]
                     for i in range(n)] if n > 1 else o_series[:1]
        aligned_r = [r_series[round(i * (len(r_series) - 1) / max(n - 1, 1))]
                     for i in range(n)] if n > 1 else r_series[:1]
        row = series_metrics(aligned_o, aligned_r)
        row["alignment"] = "index-fraction (sample cadence equal by " \
                           "definition); age-resolution caveat applies" \
            if var == "age_hours" else "index-fraction (sample cadence " \
            "equal by definition)"
        if var == "age_hours":
            row["caveat"] = ("the original overlay advances substrate age "
                             "in coarse sim-hours and lags; treat age "
                             "deltas as resolution-limited, not "
                             "necessarily wrong")
        if var == "cells" and entities and onative.get("spawned"):
            row["structural_warning"] = ("original entities spawn only "
                                         "after the sampling window — see "
                                         "notes")
        trajs[var] = row
    report["trajectories"] = trajs
    for var in ORIGINAL_ABSENT:
        if any(num(s.get(var)) for s in rs_samples):
            trajs.setdefault("_original_absent", []).append(var)
    if "_original_absent" in trajs:
        trajs["_original_absent_note"] = (
            "rust-only sample channels (no original overlay equivalent): "
            + ", ".join(trajs.pop("_original_absent")))

    # data-driven frozen-simulation caveat: if EVERY shared original series
    # is constant zero while rust moves, the launched sandbox clock plainly
    # never advanced (verified live: spawns register in the overlay, but
    # age/food stay 0,0) — label it instead of blaming the physics model.
    shared_orig_vals = [s.get(var) for var in SHARED_TRAJECTORY_VARS
                        for s in os_samples if num(s.get(var))]
    rust_progressed = any(
        s.get(var) > 0 for var in SHARED_TRAJECTORY_VARS
        for s in rs_samples if num(s.get(var)))
    rust_has_cells = any(num(s.get("cells")) and s.get("cells", 0) > 0
                         for s in rs_samples)
    if shared_orig_vals and all(v == 0 for v in shared_orig_vals) \
            and rust_progressed and rust_has_cells:
        report.setdefault("notes", []).append(
            "frozen-sandbox caveat: every shared ORIGINAL channel read "
            "constant zero across the window while rust progressed — the "
            "launched Quick-Sandbox sim clock did not advance on this "
            "launch path (spawns DO register in the overlay; age/food never "
            "move). Trajectory gaps reflect frozen-vs-stepping simulation, "
            "not necessarily model divergence (registry: "
            "mec.instrumentation-frozen-sandbox-start).")

    # ---- AC 5: event timing
    report["event_timing"] = event_timing_comparison(
        cell_events(os_samples), cell_events(rs_samples))

    # ---- AC 6: discrete outcomes
    report["discrete_outcomes"] = discrete_outcomes(definition,
                                                    {"original": orig,
                                                     "rust": rust})

    # ---- entity/final readouts (categorical kind + display units)
    o_read, r_read = orig["readouts"], rust["readouts"]
    report["final_readouts"] = {
        "original_count": len(o_read), "rust_count": len(r_read),
        "original_kinds": sorted({str(r.get("kind") or r.get("type")
                                       or "?") for r in o_read
                                  if isinstance(r, dict)}),
        "rust_kinds": sorted({str(r.get("kind", "?")) for r in r_read
                              if isinstance(r, dict)}),
        "unit_caveat": "original masses are display-scaled (x10 ng, "
                       "diameters x1000 um) — not numerically comparable "
                       "to rust raw sim units without conversion",
    }
    return report


# ------------------------------------------------------------------ ranking

def load_mechanics() -> dict:
    data = load_json(MECHANICS_JSON) or {}
    return {m["id"]: m for m in data.get("mechanics", [])}


def rank_discrepancies(reports: list, mechanics: dict) -> dict:
    """AC 9/10: aggregate per variable; rank contributions; map variables
    to mechanics for the mechanics-level attribution."""
    per_var: dict[str, list] = defaultdict(list)
    for rep in reports:
        for canonical, row in (rep.get("variable_comparison") or {}).items():
            if row.get("status") == "compared":
                per_var[f"init:{canonical}"].append(row["rel_error"])
        for var, row in (rep.get("trajectories") or {}).items():
            if isinstance(row, dict) and row.get("status") == "compared":
                per_var[f"traj:{var}"].append(row.get("relative_error", 0.0))
    ranked = []
    for name, errs in per_var.items():
        ranked.append({"quantity": name, "experiments": len(errs),
                       "mean_rel_error": sum(errs) / len(errs),
                       "max_rel_error": max(errs)})
    ranked.sort(key=lambda r: r["max_rel_error"], reverse=True)

    # mechanics attribution via registry variable ids
    var_to_mechs = defaultdict(set)
    for mid, m in mechanics.items():
        for vid in m.get("variables", []):
            var_to_mechs[vid].add(mid)
    mech_score: dict[str, float] = defaultdict(float)
    for row in ranked:
        quantity = row["quantity"]
        kind, _, key = quantity.partition(":")
        if kind == "init":
            vid = CANONICAL_TO_VAR_ID.get(key)
        else:
            vid = {"cells": "var.aggregate.cells",
                   "food_mass": "var.aggregate.food_mass",
                   "age_hours": "var.aggregate.age_hours"}.get(key)
        if vid:
            for mid in var_to_mechs.get(vid, ()):
                mech_score[mid] += row["mean_rel_error"]
    mech_rank = sorted(({"mechanic": k, "attribution_score": v}
                        for k, v in mech_score.items()),
                       key=lambda r: r["attribution_score"], reverse=True)
    return {"variable_ranking": ranked[:25], "mechanic_ranking": mech_rank[:15],
            "note": "attribution_score sums each mechanic's variables' mean "
                    "relative errors; it ranks CONTRIBUTION to observed "
                    "discrepancy, not causation"}


def render_markdown(reports: list, ranking: dict) -> str:
    lines = ["# US-009 — Cross-Backend Comparison Report", ""]
    statuses = defaultdict(int)
    for r in reports:
        statuses[r["status"]] += 1
    lines += [
        f"{len(reports)} experiment pair(s): " +
        ", ".join(f"{k}={v}" for k, v in sorted(statuses.items())),
        "",
    ]
    for rep in reports:
        lines += [f"## {rep['experiment_id']} — {rep['status']}", ""]
        if rep.get("reason"):
            lines += [f"> {rep['reason']}", ""]
        for note in rep.get("notes", []):
            lines.append(f"- note: {note}")
        if rep["status"] in ("unpaired", "incompatible"):
            lines.append("")
            continue
        if rep.get("variable_comparison"):
            lines += ["### Initial-condition variables", "",
                      "| variable | intended | original | rust | status | "
                      "rel err |", "|---|---|---|---|---|---|"]
            for name, row in sorted(rep["variable_comparison"].items()):
                lines.append(
                    f"| `{name}` | {row['intended']} | "
                    f"{row.get('original_realized')} | "
                    f"{row.get('rust_set')} | {row['status']} | "
                    f"{row.get('rel_error', '-')} |")
            lines.append("")
        if rep.get("trajectories"):
            lines += ["### Trajectories", "",
                      "| variable | status | n | MAE | RMSE | max err | "
                      "rel err |", "|---|---|---|---|---|---|---|"]
            for var, row in rep["trajectories"].items():
                if not isinstance(row, dict):
                    lines.append(f"| _{var}_ | {row} | | | | | |")
                    continue
                if row.get("status") != "compared":
                    lines.append(f"| `{var}` | {row.get('status')} | - | - | "
                                 f"- | - | - |")
                else:
                    lines.append(
                        f"| `{var}` | compared | {row['n_pairs']} | "
                        f"{row['mae']:.4g} | {row['rmse']:.4g} | "
                        f"{row['max_error']:.4g} | "
                        f"{row['relative_error']:.3g} |")
            lines.append("")
        ev = rep.get("event_timing") or {}
        lines += ["### Event timing", "", f"- status: {ev.get('status')}",
                  f"- {ev.get('reason') or json.dumps({k: v for k, v in ev.items() if k not in ('status',)})}",
                  ""]
        dc = rep.get("discrete_outcomes") or {}
        if dc.get("mismatches") is not None:
            lines += ["### Discrete outcomes", ""]
            if dc["mismatches"]:
                lines += ["| outcome | original | rust |", "|---|---|---|"]
                for m in dc["mismatches"]:
                    lines.append(f"| {m['outcome']} | {m['original']} | "
                                 f"{m['rust']} |")
            else:
                lines.append("- no mismatches among comparable outcomes")
            for backend in ("original", "rust"):
                if backend in dc:
                    lines.append(f"- {backend}: "
                                 + json.dumps(dc[backend]))
            lines.append("")
    lines += ["## Aggregate discrepancy ranking (AC 9/10)", "",
              "| rank | quantity | experiments | mean rel err | "
              "max rel err |", "|---|---|---|---|---|"]
    for i, row in enumerate(ranking.get("variable_ranking", []), 1):
        lines.append(f"| {i} | `{row['quantity']}` | {row['experiments']} | "
                     f"{row['mean_rel_error']:.3g} | "
                     f"{row['max_rel_error']:.3g} |")
    lines += ["", "### Mechanics contribution (via US-008 registry)", "",
              "| rank | mechanic | attribution score |", "|---|---|---|"]
    for i, row in enumerate(ranking.get("mechanic_ranking", []), 1):
        lines.append(f"| {i} | `{row['mechanic']}` | "
                     f"{row['attribution_score']:.3g} |")
    lines += ["", ranking.get("note", ""), "",
              "## Measured vs unverified (AC 11)", "",
              "- Every row above is either `compared` (numeric evidence), "
              "`unavailable` (data missing on one side), `unverified` (no "
              "recording), or flagged with a structural caveat.",
              "- Rust-only channels (births/deaths/nitrates/bonds/"
              "food_particles) have no original overlay equivalent and are "
              "never silently compared.",
              "- Original per-cell state outside the final diagnostics "
              "overlay is unreachable; entity-kind/mass comparisons carry "
              "the display-unit caveat.", ""]
    return "\n".join(lines)


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(prog="compare.py", description=__doc__)
    ap.add_argument("--roots", nargs="*", default=None,
                    help="result roots to scan")
    ap.add_argument("--out", default=str(HERE / "report"),
                    help="output directory")
    ap.add_argument("--experiment", default=None,
                    help="restrict to one experiment id")
    args = ap.parse_args(argv)

    roots = [Path(r) for r in (args.roots or DEFAULT_ROOTS)]
    pairs = discover_pairs(roots, args.experiment)
    if not pairs:
        print("no result pairs found under", [str(r) for r in roots])
        return 1

    reports = [compare_pair(exp_id, pair)
               for exp_id, pair in sorted(pairs.items())]
    mechanics = load_mechanics()
    ranking = rank_discrepancies(reports, mechanics)

    out_dir = Path(args.out)
    out_dir.mkdir(parents=True, exist_ok=True)
    (out_dir / "comparison-report.json").write_text(
        json.dumps({"pairs": reports, "ranking": ranking}, indent=1),
        encoding="utf-8")
    md = render_markdown(reports, ranking)
    (out_dir / "COMPARISON.md").write_text(md, encoding="utf-8")

    for rep in reports:
        print(f"[{rep['experiment_id']}] {rep['status']}"
              + (f" — {rep['reason']}" if rep.get("reason") else ""))
    print(f"\nwrote {out_dir / 'comparison-report.json'}")
    print(f"wrote {out_dir / 'COMPARISON.md'}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())