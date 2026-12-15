"""US-015: black-box parameter optimiser for the Rust simulation.

Searches Rust substrate parameter configurations that minimise
discrepancy against the US-014 reference dataset (or a synthetic
verifiable objective), using CMA-ES via us015-optimise/cmaes.py.

Candidates are evaluated through the EXISTING Rust testing interface
(AC 1): a --test-cli spec per candidate, run headlessly, samples parsed,
compared to the reference time series on shared channels. Nothing else
is written: the optimiser never touches experiment definitions, the
dataset, or any active game configuration (AC 10) — all artefacts live
under us015-optimise/runs/<run-name>/.

Parameter handling (AC 3, 4):
  * only CONTINUOUS, spec-exposable surface parameters are optimised
    (sliders + initial_nitrates + dish_diameter via dish_radius);
  * booleans, quantized integers, and cell_tuning multipliers are
    EXCLUDED with explicit reasons logged (cell_tuning has no CLI spec
    surface; bools are discrete);
  * every candidate is mapped through registry bounds into normalized
    [0,1] space, decoded back, and substrate validity is re-checked —
    invalid candidates get a recorded penalty instead of crashing.

Usage:
    python optimise.py run --dataset calibration-ref --experiment salt-050-mid-salinity
    python optimise.py run --synthetic quadratic --include "viscosity,salinity"
    python optimise.py run ... --resume runs/<name>
"""
from __future__ import annotations

import argparse
import json
import subprocess
import sys
import time
from datetime import datetime, timezone
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
WORKSPACE = HERE.parent
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(WORKSPACE / "us006-framework"))
sys.path.insert(0, str(WORKSPACE / "us014-dataset"))
sys.path.insert(0, str(WORKSPACE / "us016-fitness"))

from cmaes import CMAESRunner  # noqa: E402
from fitness import (  # noqa: E402
    SEVERE_THRESHOLD, SEVERE_WEIGHT, compare_to_baseline, compute_fitness)

PARAMS_JSON = WORKSPACE / "us013-params" / "parameters.json"
RUNS_DIR = HERE / "runs"
BIN = WORKSPACE / "target" / "debug" / "cell-lab-rust.exe"

PENALTY = 1e6  # fitness assigned to invalid/failed candidates
SHARED_CHANNELS = ("cells", "food_mass", "age_hours")


def _now_iso() -> str:
    return datetime.now(timezone.utc).isoformat(timespec="seconds")


HELDOUT_JSON = WORKSPACE / "us021-validate" / "heldout.json"


def heldout_blocks_experiment(experiment_id: str) -> bool:
    """US-021 AC 1/2: designated held-out experiments may never be used
    for calibration."""
    try:
        data = json.loads(HELDOUT_JSON.read_text(encoding="utf-8"))
        return experiment_id in (data if isinstance(data, dict) else {})
    except (OSError, json.JSONDecodeError):
        return False


# -------------------------------------------------------------------------
# parameter space
# -------------------------------------------------------------------------

def load_registry() -> dict:
    return json.loads(PARAMS_JSON.read_text(encoding="utf-8"))


def build_space(include: list[str] | None, exclusions: dict) -> list[dict]:
    """Selected optimisable parameters with normalized bounds mapping."""
    reg = load_registry()
    by_id = {p["id"]: p for p in reg["parameters"]}
    chosen = []
    want = include or [f"param.substrate.{s}" for s in DEFAULT_SURFACE]
    for pid in want:
        p = by_id.get(pid)
        if p is None:
            raise SystemExit(f"unknown parameter {pid}")
        chosen.append(p)
    # AC 4: log why everything not chosen cannot join a CMA-ES run
    for p in reg["parameters"]:
        reasons = []
        if p["type"] == "boolean":
            reasons.append("boolean: discrete, not CMA-ES suitable")
        elif p["type"] == "integer" or p.get("quantized"):
            reasons.append("integer/quantized: handled by rounding, not "
                           "continuous CMA-ES")
        elif p["family"] == "tuning":
            reasons.append("cell_tuning: no --test-cli spec surface "
                           "(excluded from CLI-driven optimisation)")
        if reasons and p["id"] not in want:
            exclusions[p["id"]] = "; ".join(reasons)
    for p in chosen:
        if p["type"] != "continuous":
            raise SystemExit(
                f"{p['id']} is {p['type']}: not suitable for continuous "
                "CMA-ES (AC 4)")
    space = []
    for p in chosen:
        lo, hi = p["bounds"]["min"], p["bounds"]["max"]
        space.append({
            "id": p["id"], "name": p["id"].split(".", 2)[-1],
            "lo": float(lo), "hi": float(hi),
            "default": float(p["default"] if p["default"] is not None
                             else (lo + hi) / 2),
        })
    return space


# spec-exposable continuous surface sliders (AC 4: cell_tuning excluded)
DEFAULT_SURFACE = [
    "radiation", "viscosity", "dynamic_friction", "static_friction",
    "nutrient_rate", "nutrient_chunk_size", "nutrient_lumpiness",
    "nutrient_coating", "salinity", "light_amount", "light_range",
    "light_rotation", "gravity", "density", "density_gradient",
    "max_age_hours", "initial_nitrates",
]


def decode(norm: list[float], space: list[dict]) -> dict:
    phys = {}
    for x, s in zip(norm, space):
        phys[s["name"]] = s["lo"] + float(np.clip(x, 0.0, 1.0)) * (
            s["hi"] - s["lo"])
    return phys


def encode(phys: dict, space: list[dict]) -> list[float]:
    out = []
    for s in space:
        v = phys.get(s["name"], s["default"])
        span = (s["hi"] - s["lo"]) or 1.0
        out.append(float(np.clip((v - s["lo"]) / span, 0.0, 1.0)))
    return out


# -------------------------------------------------------------------------
# candidate evaluation through the existing Rust testing interface (AC 1)
# -------------------------------------------------------------------------

def build_spec(phys: dict, base: dict, dish_default: float) -> dict:
    """Candidate substrate overrides merged over a base spec skeleton."""
    substrate = dict(base.get("substrate", {}))
    dish = None
    for name, value in phys.items():
        if name == "dish_diameter":
            dish = value / dish_default
            continue
        substrate[name] = value
    spec: dict = {"substrate": substrate}
    if dish is not None:
        spec["dish_radius"] = dish
    if base.get("spawn"):
        spec["spawn"] = base["spawn"]
    if base.get("feed") is not None:
        spec["feed"] = base["feed"]
    spec["ticks"] = base.get("ticks", 3600)
    spec["sample_every"] = base.get("sample_every", 180)
    spec["inspect_after"] = False
    return spec


def run_candidate(spec: dict, run_dir: Path, timeout_s: float):
    """One --test-cli run; returns (samples, error)."""
    run_dir.mkdir(parents=True, exist_ok=True)
    spec_path = run_dir / f"spec-{int(time.time() * 1e6)}.json"
    spec_path.write_text(json.dumps(spec), encoding="utf-8")
    try:
        proc = subprocess.run(
            [str(BIN), "--test-cli", "run", "--spec", str(spec_path)],
            capture_output=True, text=True, encoding="utf-8",
            timeout=timeout_s, cwd=str(WORKSPACE))
    except subprocess.TimeoutExpired:
        return None, "timeout"
    except OSError as exc:
        return None, str(exc)
    finally:
        spec_path.unlink(missing_ok=True)
    if proc.returncode != 0:
        return None, (proc.stderr or proc.stdout or "nonzero exit")[:500]
    try:
        data = json.loads(proc.stdout)
    except json.JSONDecodeError as exc:
        return None, f"invalid result JSON: {exc}"
    return data.get("samples", []), None


# -------------------------------------------------------------------------
# fitness
# -------------------------------------------------------------------------

def align_rmse(candidate: list[dict], target: list[dict]) -> float:
    """LEGACY (US-015): plain aligned RMSE over shared channels only.
    Superseded by us016-fitness.compute_fitness, which adds final-state,
    event-timing and categorical families, per-component visibility, and
    the anti-concealment severe penalty. Kept for reference/fallback."""
    errors = []
    n_c, n_t = len(candidate), len(target)
    if not n_c or not n_t:
        return float("inf")
    for ch in SHARED_CHANNELS:
        cs = [s.get(ch) for s in candidate]
        ts = [s.get(ch) for s in target]
        cs = [float(v) for v in cs if isinstance(v, (int, float))]
        ts = [float(v) for v in ts if isinstance(v, (int, float))]
        if not cs or not ts:
            continue
        m = min(len(cs), len(ts))
        diffs = []
        for i in range(m):
            ci = cs[round(i * (len(cs) - 1) / max(m - 1, 1))] \
                if len(cs) != len(ts) else cs[i]
            ti = ts[round(i * (len(ts) - 1) / max(m - 1, 1))] \
                if len(cs) != len(ts) else ts[i]
            diffs.append(ci - ti)
        if not diffs:
            continue
        rmse = float(np.sqrt(np.mean(np.square(diffs))))
        scale = max(abs(float(np.mean(cs))), abs(float(np.mean(ts))), 1e-9)
        errors.append(rmse / scale)
    return float(np.mean(errors)) if errors else float("inf")


def make_sim_evaluator(space: list[dict], base_spec: dict,
                       target: list[dict], run_dir: Path,
                       timeout_s: float, fitness_cfg: dict | None = None):
    """Dataset evaluator using the US-016 transparent fitness function.

    fitness_cfg may carry 'weights', 'severe_threshold', 'severe_weight';
    every evaluation also stores the full FitnessResult in
    info['fitness_result'] so per-component contributions stay visible.
    """
    cfg = fitness_cfg or {}
    counter = {"n": 0}

    def evaluate(norm: list[float]) -> tuple[float, dict, bool]:
        counter["n"] += 1
        phys = decode(norm, space)
        spec = build_spec(phys, base_spec, 520.0)
        samples, err = run_candidate(
            spec, run_dir / f"eval-{counter['n']:04d}", timeout_s)
        info = {"params": phys, "spec_keys": sorted(
            (spec.get("substrate") or {}).keys())}
        res = compute_fitness(
            {"samples": samples or [], "run_failed": err is not None,
             "error": err or ""},
            {"samples": target},
            weights=cfg.get("weights"),
            severe_threshold=cfg.get("severe_threshold",
                                     SEVERE_THRESHOLD),
            severe_weight=cfg.get("severe_weight", SEVERE_WEIGHT))
        info["fitness_result"] = res
        if res.failed or not np.isfinite(res.total):
            info["error"] = res.fail_reason or "non-finite fitness"
            return PENALTY, info, True
        info["fitness"] = res.total
        info["severe_hits"] = res.severe_hits
        return res.total, info, False

    return evaluate


def make_synthetic_evaluator(space: list[dict], optimum_norm: list[float],
                             weights: list[float]):
    def evaluate(norm: list[float]) -> tuple[float, dict, bool]:
        x = np.clip(np.array(norm), 0.0, 1.0)
        o = np.array(optimum_norm)
        w = np.array(weights)
        fit = float(np.sum(w * (x - o) ** 2))
        return fit, {"params": decode(norm, space)}, False

    return evaluate


# -------------------------------------------------------------------------
# dataset access (read-only, AC of US-014 contract)
# -------------------------------------------------------------------------

def load_reference(dataset: str, experiment: str, target_backend: str):
    from dataset import _current_dataset  # us014-dataset on sys.path
    lock, data, rel = _current_dataset(dataset)
    if not data:
        raise SystemExit(f"dataset {dataset!r} not found")
    entries = [e for e in data["entries"]
               if e["experiment_id"] == experiment
               and e["source_implementation"] == target_backend
               and (e["measurement"].get("time_series") or [])]
    if not entries:
        raise SystemExit(
            f"no {target_backend} time-series entry for {experiment} "
            f"in {dataset} v{data['version']}")
    entry = entries[0]
    definition = entry.get("definition") or {}
    base = {
        "substrate": {},
        "ticks": int(round((definition.get("duration_s") or 90) * 60.0)),
        "sample_every": int(round(
            (definition.get("measure_every_s") or 3.0) * 60.0)),
    }
    import naming  # us006-framework on sys.path
    from rust_backend import KIND_ALIASES
    dish_radius = 260.0 * ((definition.get("plate") or {}).get(
        "dish_diameter", 520) / 520.0)
    for ent in definition.get("entities") or []:
        kind = str(ent["kind"])
        kind = KIND_ALIASES.get(kind.lower(), kind)
        base.setdefault("spawn", []).append({
            "kind": kind,
            "pos": naming.entity_world_position(dish_radius,
                                                ent.get("position",
                                                        [0.0, 0.0])),
            "count": int(ent.get("count", 1))})
    if definition.get("feed") is not None:
        base["feed"] = int(definition["feed"])
    meta = {
        "dataset": f"{dataset} v{data['version']}",
        "dataset_sha256": data["sha256"],
        "experiment_id": experiment,
        "target_backend": target_backend,
        "definition_hash": entry.get("definition_hash"),
        "n_target_samples": entry["measurement"]["n_samples"],
    }
    return entry["measurement"]["time_series"], base, meta


# -------------------------------------------------------------------------
# run driver
# -------------------------------------------------------------------------

def cmd_run(args) -> int:
    run_dir = Path(args.out) if args.out else \
        RUNS_DIR / f"{args.name or time.strftime('%Y%m%d-%H%M%S')}"
    run_dir.mkdir(parents=True, exist_ok=True)
    # `--name` overrides the directory basename for the run identity
    # (US-017 jobs pass --out <job dir> + --name <job id>), so imported
    # candidate runs get unique ids instead of sharing "optimise-run".
    name = args.name or run_dir.name
    exclusions: dict = {}
    include = [f"param.substrate.{s}" for s in args.include.split(",")] \
        if args.include else None
    space = build_space(include, exclusions)
    if not space:
        raise SystemExit("empty parameter space")

    # fitness configuration (US-016): weights are configurable and are
    # recorded with the run (AC 4)
    fitness_weights = None
    if args.weights_file:
        fitness_weights = json.loads(
            Path(args.weights_file).read_text(encoding="utf-8"))
    fitness_cfg = {
        "weights": fitness_weights,
        "severe_threshold": args.severe_threshold,
        "severe_weight": args.severe_weight,
    }

    # objective + evaluator
    if args.synthetic:
        seed = args.seed
        rng = np.random.default_rng(seed)
        optimum = [float(x) for x in (args.optimum.split(",")
                   if args.optimum else rng.random(len(space)))]
        w_vec = [1.0] * len(space)
        target, base_meta, base = None, {"mode": "synthetic"}, None
        evaluate = make_synthetic_evaluator(space, optimum, w_vec)
        x0 = encode({s["name"]: (s["lo"] + s["hi"]) / 2 for s in space},
                    space) if args.x0 is None else \
            [float(v) for v in args.x0.split(",")]
        config_note = "synthetic quadratic bowl; known optimum recorded"
    else:
        if heldout_blocks_experiment(args.experiment):
            raise SystemExit(
                f"experiment '{args.experiment}' is designated held-out "
                f"(US-021): it must not be used for calibration — "
                f"remove it from us021-validate/heldout.json first if "
                f"this is a mistake")
        target, base, base_meta = load_reference(
            args.dataset, args.experiment, args.target)
        evaluate = make_sim_evaluator(space, base, target,
                                      run_dir / "evals",
                                      args.eval_timeout, fitness_cfg)
        defaults = {s["name"]: s["default"] for s in space}
        x0 = encode(defaults, space) if args.x0 is None else \
            [float(v) for v in args.x0.split(",")]
        config_note = ("dataset reference; NOTE the frozen-sandbox "
                       "caveat may dominate the original-side reference "
                       "(knowledge/findings.json)")

    config = {
        "popsize": args.popsize, "max_generations": args.generations,
        "seed": args.seed, "sigma0": args.sigma,
        "x_bounds_lo": 0.0, "x_bounds_hi": 1.0,
        "tolfun": args.tolfun, "max_stagnation": args.stagnation,
        "space": space, "exclusions": exclusions,
        "objective": "synthetic" if args.synthetic else "reference-dataset",
        "base": base_meta, "config_note": config_note,
        "fitness_config": fitness_cfg,
        "started": _now_iso(),
    }

    if args.resume:
        runner = CMAESRunner.from_checkpoint(
            Path(args.resume) / "checkpoint.json",
            max_generations=args.generations)
        if runner.history and len(runner.history[0].get("params", [])) \
                != len(space) and runner.dims != len(space):
            raise SystemExit("checkpoint space size mismatch")
        print(f"resuming from {args.resume} at generation "
              f"{runner.generation}")
    else:
        runner = CMAESRunner(x0, args.sigma, popsize=args.popsize,
                             max_generations=args.generations,
                             seed=args.seed,
                             tolfun=args.tolfun,
                             max_stagnation=args.stagnation)

    # baseline fitness of the default configuration gives the improvement
    # reference (AC 7: candidates are compared against the unchanged
    # baseline, per component, via us016-fitness)
    baseline_fit, baseline_info, baseline_invalid = evaluate(
        x0) if args.baseline else (None, {}, False)
    baseline_res = baseline_info.get("fitness_result")

    print(f"[{name}] space: {len(space)} params "
          f"({', '.join(s['name'] for s in space)})")
    for pid, why in sorted(exclusions.items()):
        print(f"  excluded {pid}: {why}")

    history = runner.history
    best_fit_seen = float("inf")
    best_res = None

    # cooperative job control (US-017): control files in a manager-supplied
    # directory let an external job manager pause/cancel this process safely
    # between generations, checkpointing first so recovery never loses work.
    control_dir = Path(args.control_dir) if args.control_dir else None

    def _ctl(name: str) -> bool:
        return control_dir is not None and (control_dir / name).exists()

    def _persist() -> None:
        runner.save_checkpoint(run_dir / "checkpoint.json", config)
        (run_dir / "history.json").write_text(
            json.dumps(history, indent=1, default=str), encoding="utf-8")

    while not runner.stop_requested():
        if _ctl("cancel"):
            _persist()
            print("cancel requested: checkpoint saved, exiting")
            return 3  # job manager maps this to 'cancelled'
        if _ctl("pause"):
            _persist()
            print("pause requested: checkpoint saved, waiting")
            while (_ctl("pause") and not _ctl("resume")
                   and not _ctl("cancel")):
                time.sleep(2.0)
            continue
        xs = runner.ask()
        fs, infos, invalid = [], [], 0
        for i, x in enumerate(xs):
            fit, info, bad = evaluate(x)
            fs.append(fit)
            infos.append(info)
            invalid += int(bad)
            # keep the full component breakdown of the best candidate seen
            # (AC 6/7: per-component visibility, baseline comparison)
            if (not bad and fit < best_fit_seen
                    and info.get("fitness_result") is not None):
                best_fit_seen = fit
                best_res = info["fitness_result"]
        runner.tell(xs, fs)
        runner.record(xs, fs, {"n_invalid": invalid,
                               "evaluations": [
                                   {"x": x, "f": f,
                                    "params": inf.get("params"),
                                    "error": inf.get("error"),
                                    "severe_hits": inf.get("severe_hits"),
                                    "fitness_components": (
                                        inf["fitness_result"].to_dict()
                                        ["components"]
                                        if inf.get("fitness_result")
                                        else None)}
                                   for x, f, inf in zip(xs, fs, infos)]})
        best_x, best_f = runner.best()
        print(f"  gen {runner.generation}: best={best_f:.6g} "
              f"sigma={runner.es.sigma:.3g} invalid={invalid}")
        runner.save_checkpoint(run_dir / "checkpoint.json", config)
        (run_dir / "history.json").write_text(
            json.dumps(history, indent=1, default=str), encoding="utf-8")

    best_x, best_f = runner.best()
    best_phys = decode(best_x, space)
    result = {
        "run": name, "finished": _now_iso(), "seed": args.seed,
        "generations_done": runner.generation,
        "n_evaluations": sum(len(g.get("evaluations", []))
                             for g in history),
        "best_normalized": best_x, "best_fitness": best_f,
        "best_parameters": best_phys,
        "fitness_breakdown": best_res.to_dict() if best_res else None,
        "baseline_fitness": baseline_fit,
        "improved_over_baseline": (baseline_fit is not None
                                   and best_f < baseline_fit),
        "baseline_comparison": (compare_to_baseline(best_res, baseline_res)
                                if baseline_res and best_res else None),
        "objective": config["objective"], "base": base_meta,
        "space": space, "exclusions": exclusions,
        "fitness_config": fitness_cfg,
        "config_note": config_note,
    }
    (run_dir / "result.json").write_text(
        json.dumps(result, indent=1, default=str), encoding="utf-8")
    print(f"\nrun {name}: {runner.generation} generations, "
          f"{result['n_evaluations']} evaluations, best fitness "
          f"{best_f:.6g}")
    print(f"  best parameters: "
          f"{json.dumps({k: round(v, 5) for k, v in best_phys.items()})}")
    if baseline_fit is not None:
        print(f"  baseline {baseline_fit:.6g} -> "
              f"improved: {result['improved_over_baseline']}")
    if best_res is not None:
        worst = max((c for c in best_res.components
                     if c.status == "compared"),
                    key=lambda c: c.error or 0.0, default=None)
        if worst is not None:
            print(f"  worst component: {worst.family}:{worst.quantity} "
                  f"err={worst.error:.4g} contribution={worst.contribution:.4g}")
        if best_res.severe_hits:
            print(f"  severe components: {', '.join(best_res.severe_hits)}")
    print(f"  artefacts: {run_dir}")
    return 0 if (baseline_fit is None or
                 result["improved_over_baseline"]) else 1


def _apply_priority(name: str) -> None:
    """CPU resource control (US-017 AC 8): set this process's Windows
    priority class. No-op on other platforms."""
    if sys.platform != "win32":
        return
    import ctypes
    classes = {"idle": 0x00000040, "below_normal": 0x00004000,
               "normal": 0x00000020, "high": 0x00000080}
    ctypes.windll.kernel32.SetPriorityClass(
        ctypes.windll.kernel32.GetCurrentProcess(), classes[name])


def main() -> int:
    ap = argparse.ArgumentParser(prog="optimise.py", description=__doc__)
    sub = ap.add_subparsers(dest="cmd", required=True)
    r = sub.add_parser("run")
    r.add_argument("--name", default=None)
    r.add_argument("--out", default=None)
    r.add_argument("--include", default=None,
                   help="comma list of slider names (substrate surface)")
    r.add_argument("--dataset", default="calibration-ref")
    r.add_argument("--experiment", default=None)
    r.add_argument("--target", default="original",
                   choices=["original", "rust"])
    r.add_argument("--synthetic", default=None,
                   help="synthetic objective: quadratic")
    r.add_argument("--optimum", default=None,
                   help="comma list of normalized optimum (synthetic)")
    r.add_argument("--popsize", type=int, default=8)
    r.add_argument("--generations", type=int, default=12)
    r.add_argument("--sigma", type=float, default=0.3)
    r.add_argument("--seed", type=int, default=20261215)
    r.add_argument("--tolfun", type=float, default=0.0)
    r.add_argument("--stagnation", type=int, default=None)
    r.add_argument("--eval-timeout", type=float, default=240.0)
    r.add_argument("--x0", default=None,
                   help="comma list of normalized start point")
    r.add_argument("--baseline", action="store_true",
                   help="evaluate the default config first as reference")
    r.add_argument("--weights-file", default=None,
                   help="JSON file with fitness weights "
                        "(time_series/final_state/event_timing/"
                        "categorical); defaults recorded in the run")
    r.add_argument("--severe-threshold", type=float,
                   default=SEVERE_THRESHOLD,
                   help="normalised error beyond which the anti-"
                        "concealment penalty engages")
    r.add_argument("--severe-weight", type=float, default=SEVERE_WEIGHT,
                   help="multiplier on the excess over the severe "
                        "threshold (unbounded, additive)")
    r.add_argument("--resume", default=None,
                   help="run directory containing checkpoint.json; "
                        "--generations then sets the REMAINING budget")
    r.add_argument("--control-dir", default=None,
                   help="directory with pause/resume/cancel control files "
                        "(US-017 job manager)")
    r.add_argument("--priority", default=None,
                   choices=["idle", "below_normal", "normal", "high"],
                   help="Windows process priority class for CPU control "
                        "(US-017 AC 8)")
    args = ap.parse_args()
    if args.cmd == "run":
        if getattr(args, "priority", None):
            _apply_priority(args.priority)
        if not args.synthetic and not args.experiment:
            print("--experiment <id> is required for dataset mode "
                  "(or use --synthetic)")
            return 2
        return cmd_run(args)
    return 2


if __name__ == "__main__":
    sys.exit(main())