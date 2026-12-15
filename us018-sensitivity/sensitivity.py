"""US-018: parameter sensitivity & identifiability analysis.

Method (AC 1): controlled perturbations of the RUST simulation. For
every analysed parameter, the experiment is run at its default value
and at +/- delta (a fraction of the registry parameter range). The
observable response is the signed relative change of each shared
channel (cells, food_mass, age_hours) against the unperturbed baseline
run, normalised by the smaller of the two series means (the us016
convention, so effects are dimensionless and comparable).

What is reported (AC 2/3/4):
  * per parameter: total sensitivity = mean |effect| across experiments
    and channels, plus the per-experiment/per-channel breakdown;
  * pairwise Pearson correlation of the signed effect vectors — pairs
    with |corr| >= CORR_THRESHOLD are flagged as CORRELATED and their
    effects may not be separable with the available experiments;
  * classification distinguishes:
      weak-influence     — |effect| below WEAK_THRESHOLD (little
                          observable influence on these experiments),
      non-identifiable   — sensitive BUT correlated with another
                          parameter (the dataset cannot tell them apart),
      identifiable       — sensitive and not strongly correlated.
  The two failure modes are reported separately (AC 4): "barely moves
  anything" vs "moves things the experiment set cannot distinguish".

Storage (AC 5): every analysis is stored under
    us018-sensitivity/analysis/<name>.json
tied to the dataset version, experiment list, parameter bounds/defaults
used, perturbation settings, provenance (rust binary hash) and method
description, so results can be inspected later (AC 6, via `report`).

Honesty limit (AC 7): this analysis measures OBSERVABLE behaviour of
the Rust simulation only. It never claims hidden original-game
parameters were measured — every report carries that disclaimer, and
the analysis runs entirely against the Rust `--test-cli` (no Android
game involvement is required for interpretation).

Usage:
    python sensitivity.py run [--dataset calibration-ref]
        [--experiments e1,e2] [--include a,b,c] [--delta 0.1]
        [--name NAME]
    python sensitivity.py report <name>
    python sensitivity.py list
    python sensitivity.py selftest
"""
from __future__ import annotations

import argparse
import json
import math
import os
import statistics
import sys
import time
from datetime import datetime, timezone
from pathlib import Path

HERE = Path(__file__).resolve().parent
WORKSPACE = HERE.parent
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(WORKSPACE / "us006-framework"))
sys.path.insert(0, str(WORKSPACE / "us013-params"))
sys.path.insert(0, str(WORKSPACE / "us014-dataset"))
sys.path.insert(0, str(WORKSPACE / "knowledge"))

import rust_backend   # noqa: E402  (spec builder + binary locator)
import schema         # noqa: E402  (Experiment)

ANALYSIS_ROOT = HERE / "analysis"
CHANNELS = ("cells", "food_mass", "age_hours")
DEFAULT_DELTA = 0.1        # fraction of the registry range
DEFAULT_LEVELS = (-1, 1)   # both directions
WEAK_THRESHOLD = 0.02      # |effect| below this => weak influence
CORR_THRESHOLD = 0.95      # |corr| at/above => non-identifiable pair
MAX_EXPERIMENTS = 4        # bounded by default; user may override
OBSERVABLE_ONLY_NOTE = (
    "Observable-behaviour analysis only: these numbers describe how the "
    "RUST simulation responds to parameter perturbations on the chosen "
    "experiments. Hidden original-game parameters have NOT been "
    "measured; original-game behaviour is estimated only through "
    "observable outputs wherever the original backend is used.")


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


# ------------------------------------------------------------- registry view

def registry_parameters() -> dict:
    data = _read_json(WORKSPACE / "us013-params" / "parameters.json") \
        or {}
    return {p["id"].split(".", 2)[-1]: p
            for p in (data.get("parameters") or [])}


def default_surface_params(n: int = 3) -> list[str]:
    """First n continuous, calibratable surface sliders (bounded default
    so a bare `run` stays cheap)."""
    out = []
    for name, p in registry_parameters().items():
        if p.get("type") == "continuous" \
                and p.get("family") == "surface" \
                and p.get("enabled_by_default"):
            out.append(name)
        if len(out) >= n:
            break
    return out


def dataset_experiments(dataset: str) -> tuple[list[str], dict]:
    """Experiment ids of a dataset plus {id: definition} map."""
    lock = _read_json(WORKSPACE / "us014-dataset" / "datasets" /
                      dataset / "current.lock.json")
    if not isinstance(lock, dict) or "version" not in lock:
        raise SystemExit(f"dataset '{dataset}' not found")
    data = _read_json(WORKSPACE / "us014-dataset" / "datasets" /
                      dataset / f"v{lock['version']}" / "dataset.json")
    if not isinstance(data, dict):
        raise SystemExit(f"dataset v{lock['version']} unreadable")
    defs: dict[str, dict] = {}
    for e in data.get("entries") or []:
        eid = e.get("experiment_id")
        if eid and e.get("definition") and \
                e.get("source_implementation") == "rust":
            defs.setdefault(eid, e["definition"])
    return sorted(defs), defs, lock["version"]


# ------------------------------------------------------------------ effects

def _series(rows: list[dict], ch: str) -> list[float]:
    return [float(r[ch]) for r in rows
            if isinstance(r.get(ch), (int, float))]


def effect_vector(base_rows: list[dict],
                  pert_rows: list[dict] | None) -> dict:
    """Signed per-channel relative effect of a perturbation vs the
    baseline run (smaller-mean normalisation, us016 convention)."""
    out = {}
    for ch in CHANNELS:
        b = _series(base_rows, ch)
        p = _series(pert_rows or [], ch)
        if not b or not p:
            out[ch] = None
            continue
        m = min(len(b), len(p))
        scale = max(min(abs(statistics.fmean(b)),
                        abs(statistics.fmean(p))), 1e-6)
        mean_b = statistics.fmean(b[:m])
        mean_p = statistics.fmean(p[:m])
        out[ch] = (mean_p - mean_b) / scale
    return out


def spec_for(definition: dict, overrides: dict | None) -> dict:
    exp = schema.Experiment.from_dict(definition)
    spec = rust_backend.build_spec(exp)
    if overrides:
        sub = spec.setdefault("substrate", {})
        for name, value in overrides.items():
            if isinstance(value, (int, float)):
                sub[name] = value
    return spec


def run_samples(spec: dict, tag: str, timeout_s: float):
    """One headless Rust --test-cli run; returns (samples, error)."""
    import subprocess
    binp = rust_backend.find_binary()
    tmp = HERE / f".sens-spec-{os.getpid()}-{tag}.json"
    try:
        _atomic_json(tmp, spec)
        proc = subprocess.run(
            [str(binp), "--test-cli", "run", "--spec", str(tmp)],
            capture_output=True, text=True, encoding="utf-8",
            timeout=timeout_s, cwd=str(WORKSPACE))
    except subprocess.TimeoutExpired:
        return None, "timeout"
    except OSError as exc:
        return None, str(exc)
    finally:
        tmp.unlink(missing_ok=True)
    if proc.returncode != 0:
        return None, (proc.stderr or proc.stdout
                      or "nonzero exit")[:300]
    try:
        data = json.loads(proc.stdout)
    except json.JSONDecodeError as exc:
        return None, f"invalid JSON: {exc}"
    return data.get("samples") or [], None


# ------------------------------------------------------------------- analysis

def analyse(dataset: str, experiments: list[str] | None,
            include: list[str] | None, delta: float,
            name: str | None, timeout_s: float) -> dict:
    explist, defs, version = dataset_experiments(dataset)
    experiments = experiments or explist[:MAX_EXPERIMENTS]
    for eid in experiments:
        if eid not in defs:
            raise SystemExit(f"experiment '{eid}' has no rust-side "
                             f"definition in dataset '{dataset}'")
    regs = registry_parameters()
    include = include or default_surface_params()
    for p in include:
        if p not in regs or regs[p].get("type") != "continuous":
            raise SystemExit(f"'{p}' is not a continuous surface "
                             f"parameter in the registry")

    # effect vectors: param -> experiment -> channel -> signed effect
    effects: dict[str, dict[str, dict[str, float | None]]] = {}
    errors: list[str] = []
    try:
        from provenance import rust_binary_hash
        prov = rust_binary_hash()
    except Exception:
        prov = {"rust_binary_sha256": None}

    run_count = 0
    for eid in experiments:
        definition = defs[eid]
        base_rows, base_err = run_samples(
            spec_for(definition, None), f"base-{eid}", timeout_s)
        run_count += 1
        if base_err is not None:
            errors.append(f"{eid}: baseline run failed ({base_err})")
            continue
        for pname in include:
            p = regs[pname]
            lo, hi = float(p["bounds"]["min"]), float(p["bounds"]["max"])
            default = float(p["default"])
            span = (hi - lo) or 1.0
            step = delta * span
            effects.setdefault(pname, {})
            for sign in DEFAULT_LEVELS:
                value = min(max(default + sign * step, lo), hi)
                rows, err = run_samples(
                    spec_for(definition, {pname: value}),
                    f"{pname}{sign:+}-{eid}", timeout_s)
                run_count += 1
                if err is not None:
                    errors.append(f"{eid}/{pname}{sign:+}: {err}")
                    effects[pname].setdefault(eid, {})
                    for ch in CHANNELS:
                        effects[pname][eid][ch] = None
                    continue
                effects[pname][eid] = effect_vector(base_rows, rows)

    # per-parameter summary (AC 2) + classification (AC 4)
    summary = {}
    for pname in include:
        per_exp = effects.get(pname, {})
        ch_effects = [v for exp in per_exp.values()
                      for v in exp.values() if v is not None]
        magnitude = statistics.fmean(abs(v) for v in ch_effects) \
            if ch_effects else 0.0
        summary[pname] = {
            "sensitivity": magnitude,
            "per_experiment": per_exp,
            "runs_attempted": len(DEFAULT_LEVELS) * len(experiments),
        }

    # effect-vector correlation -> identifiability (AC 3)
    def vector(pname: str) -> list[float]:
        v = []
        for eid in experiments:
            for ch in CHANNELS:
                val = effects.get(pname, {}).get(eid, {}).get(ch)
                if val is not None:
                    v.append(val)
        return v

    vectors = {pname: vector(pname) for pname in include}
    pairs = []
    correlated = set()
    for i, a in enumerate(include):
        for b in include[i + 1:]:
            va, vb = vectors[a], vectors[b]
            if len(va) < 2 or len(vb) < 2:
                continue
            corr = _pearson(va, vb)
            if corr is not None and abs(corr) >= CORR_THRESHOLD:
                pairs.append({"parameters": [a, b],
                              "correlation": corr,
                              "flag": "correlated"})
                correlated.add(a)
                correlated.add(b)

    for pname in include:
        s = summary[pname]["sensitivity"]
        if s < WEAK_THRESHOLD:
            cls = "weak-influence"
            why = (f"mean |effect| {s:.4g} < weak threshold "
                   f"{WEAK_THRESHOLD} on the analysed experiments")
        elif pname in correlated:
            cls = "non-identifiable"
            pair = next((p["parameters"] for p in pairs
                         if pname in p["parameters"]), None)
            why = (f"sensitive but correlated with "
                   f"{', '.join(x for x in pair if x != pname)} "
                   f"(|corr| >= {CORR_THRESHOLD}); the experiment set "
                   f"cannot separate their effects")
        else:
            cls = "identifiable"
            why = "sensitive and not strongly correlated with the " \
                  "other analysed parameters"
        summary[pname]["classification"] = cls
        summary[pname]["classification_reason"] = why

    result = {
        "name": name or time.strftime("%Y%m%d-%H%M%S"),
        "created_at": _now_iso(),
        "method": ("controlled +/- perturbations (fraction of registry "
                   f"range delta={delta}) of the Rust simulation; "
                   "signed per-channel relative effects vs the "
                   "unperturbed baseline; Pearson correlation of "
                   "effect vectors for identifiability"),
        "dataset": f"{dataset}#v{version}",
        "experiments": experiments,
        "parameters": {pname: {
            "bounds": [regs[pname]["bounds"]["min"],
                       regs[pname]["bounds"]["max"]],
            "default": regs[pname]["default"],
            "unit": regs[pname].get("unit"),
        } for pname in include},
        "delta": delta,
        "thresholds": {"weak": WEAK_THRESHOLD,
                       "correlation": CORR_THRESHOLD},
        "provenance": prov,
        "run_count": run_count,
        "errors": errors,
        "parameters_summary": summary,
        "correlated_pairs": pairs,
        "disclaimer": OBSERVABLE_ONLY_NOTE,
    }
    _atomic_json(ANALYSIS_ROOT / f"{result['name']}.json", result)
    return result


def _pearson(a: list[float], b: list[float]):
    if len(a) != len(b) or len(a) < 2:
        return None
    ma, mb = statistics.fmean(a), statistics.fmean(b)
    num = sum((x - ma) * (y - mb) for x, y in zip(a, b))
    da = math.sqrt(sum((x - ma) ** 2 for x in a))
    db = math.sqrt(sum((y - mb) ** 2 for y in b))
    if da == 0 or db == 0:
        return None
    return num / (da * db)


# -------------------------------------------------------------------- report

def cmd_report(name: str) -> int:
    data = _read_json(ANALYSIS_ROOT / f"{name}.json")
    if not isinstance(data, dict):
        print(f"unknown analysis '{name}' "
              f"(us018-sensitivity/analysis/{name}.json)")
        return 2
    print(f"analysis '{name}'  dataset={data['dataset']}  "
          f"experiments={len(data['experiments'])}  "
          f"runs={data.get('run_count')}")
    print(f"method: {data['method']}")
    print("\nper-parameter sensitivity (AC 2/4):")
    rows = sorted(data["parameters_summary"].items(),
                  key=lambda kv: -kv[1]["sensitivity"])
    for pname, s in rows:
        print(f"  {pname:<20} sensitivity={s['sensitivity']:.4g}  "
              f"[{s['classification']}]")
        print(f"      {s['classification_reason']}")
        for eid, per in sorted(s.get("per_experiment", {}).items()):
            chans = ", ".join(
                f"{ch}={per.get(ch):+.3g}" if per.get(ch) is not None
                else f"{ch}=n/a" for ch in CHANNELS)
            print(f"      {eid}: {chans}")
    if data.get("correlated_pairs"):
        print("\ncorrelated pairs / non-identifiability (AC 3):")
        for p in data["correlated_pairs"]:
            print(f"  {p['parameters'][0]} ~ {p['parameters'][1]} "
                  f"corr={p['correlation']:+.4f}")
    else:
        print("\nno strongly correlated parameter pairs found "
              "(all analysed effects separable on this experiment set)")
    if data.get("errors"):
        print(f"\n{len(data['errors'])} run issues:")
        for e in data["errors"][:8]:
            print(f"  - {e}")
    print(f"\n{data['disclaimer']}")
    return 0


def cmd_list() -> int:
    if not ANALYSIS_ROOT.exists():
        print("(no analyses stored)")
        return 0
    for p in sorted(ANALYSIS_ROOT.glob("*.json")):
        d = _read_json(p) or {}
        print(f"{p.stem:<28} dataset={d.get('dataset')} "
              f"experiments={len(d.get('experiments') or [])} "
              f"params={len((d.get('parameters') or {}))} "
              f"created={d.get('created_at')}")
    return 0


# ------------------------------------------------------------------ selftest

def cmd_selftest() -> int:
    """Known-input tests with injected fake runs (no simulation)."""
    fails = 0

    def check(name_, ok, detail=""):
        nonlocal fails
        print(("PASS " if ok else "FAIL ") + name_ +
              ("" if ok else f"  ({detail})"))
        fails += 0 if ok else 1

    real = (globals()["run_samples"], globals()["dataset_experiments"],
            globals()["registry_parameters"])

    definitions = {f"exp-{i}": {"id": f"exp-{i}", "name": f"exp-{i}",
                                "duration_s": 6,
                                "measure_every_s": 3.0}
                   for i in (1, 2)}
    globals()["dataset_experiments"] = lambda ds: (
        sorted(definitions), definitions, 1)
    globals()["registry_parameters"] = lambda: {
        "alpha": {"type": "continuous", "family": "surface",
                  "enabled_by_default": True,
                  "bounds": {"min": 0.0, "max": 1.0}, "default": 0.5,
                  "unit": "u"},
        "beta": {"type": "continuous", "family": "surface",
                 "enabled_by_default": True,
                 "bounds": {"min": 0.0, "max": 1.0}, "default": 0.5,
                 "unit": "u"},
        "flat": {"type": "continuous", "family": "surface",
                 "enabled_by_default": True,
                 "bounds": {"min": 0.0, "max": 1.0}, "default": 0.5,
                 "unit": "u"},
    }

    def fake_run_samples(spec, tag, timeout_s):
        sub = spec.get("substrate", {})
        rows = [{"cells": 1.0, "food_mass": 1.0, "age_hours": 0.1}]
        if "base" in tag:
            return rows, None
        # alpha and beta have IDENTICAL signed effects (correlated ->
        # non-identifiable); flat has none (weak influence)
        delta = sub.get("alpha", 0.5) - 0.5
        beta = sub.get("beta", 0.5) - 0.5
        flat = sub.get("flat", 0.5) - 0.5
        cells = 1.0 + 10.0 * (delta + beta)
        return [{"cells": cells, "food_mass": 1.0,
                 "age_hours": 0.1}], None

    globals()["run_samples"] = fake_run_samples
    try:
        res = analyse("fake", None, ["alpha", "beta", "flat"],
                      0.1, "st", 5.0)
        s = res["parameters_summary"]
        check("alpha classified non-identifiable (corr with beta)",
              s["alpha"]["classification"] == "non-identifiable",
              s["alpha"]["classification"])
        check("beta classified non-identifiable",
              s["beta"]["classification"] == "non-identifiable")
        check("flat classified weak-influence (AC 4 distinction)",
              s["flat"]["classification"] == "weak-influence",
              s["flat"]["classification"])
        check("weak vs non-identifiable reported as different modes",
              s["alpha"]["classification"] != s["flat"]["classification"])
        check("correlated pair recorded with correlation value",
              res["correlated_pairs"] and
              abs(res["correlated_pairs"][0]["correlation"]) > 0.99)
        check("per-experiment channel effects recorded (AC 2)",
              all(res["parameters_summary"]["alpha"]["per_experiment"]
                  [eid] for eid in ("exp-1", "exp-2")))
        check("disclaimer present (AC 7)",
              "NOT been measured" in res["disclaimer"])
        check("stored tied to dataset+config (AC 5)",
              (ANALYSIS_ROOT / "st.json").exists() and
              res["dataset"].endswith("#v1") and
              res["parameters"]["alpha"]["bounds"] == [0.0, 1.0])
        rc = cmd_report("st")
        check("report renders", rc == 0)
    finally:
        globals()["run_samples"], globals()["dataset_experiments"], \
            globals()["registry_parameters"] = real
        (ANALYSIS_ROOT / "st.json").unlink(missing_ok=True)

    print(f"\n{'ALL SELFTEST CHECKS PASSED' if not fails else str(fails) + ' FAILURES'}")
    return 1 if fails else 0


# ----------------------------------------------------------------------- cli

def main(argv=None) -> int:
    ap = argparse.ArgumentParser(prog="sensitivity.py",
                                 description=__doc__.splitlines()[0])
    sub = ap.add_subparsers(dest="cmd", required=True)

    r = sub.add_parser("run")
    r.add_argument("--dataset", default="calibration-ref")
    r.add_argument("--experiments", default=None,
                   help="comma list (default: first "
                        f"{MAX_EXPERIMENTS} dataset experiments)")
    r.add_argument("--include", default=None,
                   help="comma list of continuous surface parameters "
                        "(default: first 3 calibratable)")
    r.add_argument("--delta", type=float, default=DEFAULT_DELTA,
                   help="perturbation as fraction of registry range")
    r.add_argument("--name", default=None)
    r.add_argument("--timeout", type=float, default=120.0)

    rp = sub.add_parser("report")
    rp.add_argument("name")
    sub.add_parser("list")
    sub.add_parser("selftest")

    args = ap.parse_args(argv)
    if args.cmd == "run":
        experiments = args.experiments.split(",") \
            if args.experiments else None
        include = args.include.split(",") if args.include else None
        res = analyse(args.dataset, experiments, include, args.delta,
                      args.name, args.timeout)
        print(f"analysis '{res['name']}' stored "
              f"(inspector: `sensitivity.py report {res['name']}`)")
        print(res["disclaimer"])
        return 0
    if args.cmd == "report":
        return cmd_report(args.name)
    if args.cmd == "list":
        return cmd_list()
    if args.cmd == "selftest":
        return cmd_selftest()
    return 2


if __name__ == "__main__":
    raise SystemExit(main())