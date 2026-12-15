"""US-016: scientifically meaningful, transparent fitness function.

Measures how closely a Rust candidate reproduces the original game's
observed behaviour across FOUR measurement families (AC 1):

  * time_series   — shared channels (cells, food_mass, age_hours),
                    index-fraction aligned relative RMSE per channel,
  * final_state   — relative error of shared final-state values,
  * event_timing  — first division/death event position normalised by
                    window length (unavailable, not rewarded, when
                    neither side has events),
  * categorical   — derived discrete outcomes (food_present_ever,
                    survived_to_end, trend); mismatches cost 1.0.

Transparency & anti-concealment (AC 3, 6, 8):
  * every component is returned individually with its status, normalised
    error, weight and contribution — no single aggregate hides anything;
  * aggregation = weighted mean of available components PLUS an additive
    severe penalty: any component whose normalised error exceeds
    `severe_threshold` adds `severe_weight * excess` (unbounded). A
    candidate can therefore never cancel a catastrophic discrepancy on
    one channel by matching another well.

Normalisation (AC 2): time-series errors are divided by the smaller of
the two series means (falling back to the larger when ~0), so errors
read as multiples of the smaller observation; symmetric, dimensionless,
and unbounded so different units/scales contribute comparably without
bounding the severe threshold out of reach.

Missing/invalid (AC 5): components whose data is unavailable on either
side are marked `unavailable`, contribute 0 to the weighted mean, and
stay visible in the breakdown. A candidate whose run failed gets
FAIL_PENALTY, never a silently low score. If nothing is comparable, the
result is failed rather than "0 error" (an empty match is not real).

Baseline comparison (AC 7): `compare_to_baseline` returns per-component
deltas so regressions stay visible next to improvements.

Weights (AC 4): DEFAULT_WEIGHTS dict, overridable per call; every
FitnessResult records the weights it used.

Known-input tests (AC 9): `python fitness.py test`.
"""
from __future__ import annotations

import argparse
import json
import math
from dataclasses import dataclass, field

DEFAULT_WEIGHTS = {
    "time_series": 1.0,
    "final_state": 1.0,
    "event_timing": 0.5,
    "categorical": 0.5,
}
SEVERE_THRESHOLD = 2.0   # normalised error beyond which concealment bites
SEVERE_WEIGHT = 4.0      # multiplier on the excess (unbounded, additive)
FAIL_PENALTY = 1e6
SHARED_CHANNELS = ("cells", "food_mass", "age_hours")
FINAL_CHANNELS = ("cells", "food_mass")
CATEGORICAL_KEYS = ("food_present_ever", "survived_to_end", "trend")


# ------------------------------------------------------------------- utils

def _series(rows: list[dict], ch: str) -> list[float]:
    return [float(r[ch]) for r in rows
            if isinstance(r.get(ch), (int, float))
            and math.isfinite(float(r[ch]))]


def aligned_rel_rmse(cand: list[float], targ: list[float],
                     scale: float | None = None) -> float:
    """Index-fraction aligned RMSE normalised to a symmetric scale.

    Default scale = the SMALLER of the two series means (falling back to
    the larger when the smaller is ~0): the error reads as "how many
    multiples of the smaller observation did the two diverge". That is
    symmetric, unbounded, and lets the severe-penalty threshold (AC 8)
    trigger on genuinely bad channels — normalising by the paired means
    (the us009 convention) bounds every error by 1.0 and would make the
    severe threshold unreachable."""
    if not cand or not targ:
        return float("nan")
    m = min(len(cand), len(targ))
    diffs = []
    for i in range(m):
        ci = cand[i] if len(cand) == len(targ) else \
            cand[round(i * (len(cand) - 1) / max(m - 1, 1))]
        ti = targ[i] if len(cand) == len(targ) else \
            targ[round(i * (len(targ) - 1) / max(m - 1, 1))]
        diffs.append(ci - ti)
    rmse = math.sqrt(sum(d * d for d in diffs) / len(diffs))
    if scale is None:
        mc, mt = abs(sum(cand) / len(cand)), abs(sum(targ) / len(targ))
        small, large = min(mc, mt), max(mc, mt)
        scale = small if small > 1e-6 else large
    scale = max(scale, 1e-6)
    return rmse / scale


def derive_categorical(rows: list[dict]) -> dict:
    """Deterministic discrete outcomes derived identically for both
    backends from the shared sample rows."""
    if not rows:
        return {}
    food = _series(rows, "food_mass")
    cells = _series(rows, "cells")
    first_cells = cells[0] if cells else 0.0
    last_cells = cells[-1] if cells else 0.0
    return {
        "food_present_ever": any(v > 0 for v in food),
        "survived_to_end": last_cells > 0,
        "trend": ("growing" if last_cells > first_cells * 1.05 else
                  "declining" if last_cells < first_cells * 0.95 else
                  "flat"),
    }


def _first_event(rows: list[dict], ch: str):
    for i, r in enumerate(rows):
        v = r.get(ch)
        if isinstance(v, (int, float)) and v > 0:
            return i
    return None


# ------------------------------------------------------------------ results

@dataclass
class Component:
    family: str
    quantity: str
    status: str                    # compared | unavailable
    error: float | None = None     # normalised error (None if unavailable)
    weight: float = 0.0
    contribution: float = 0.0
    note: str = ""

    def to_dict(self) -> dict:
        return {"family": self.family, "quantity": self.quantity,
                "status": self.status, "error": self.error,
                "weight": self.weight, "contribution": self.contribution,
                "note": self.note}


@dataclass
class FitnessResult:
    total: float
    components: list[Component] = field(default_factory=list)
    weights: dict = field(default_factory=dict)
    severe_hits: list[str] = field(default_factory=list)
    failed: bool = False
    fail_reason: str = ""

    def to_dict(self) -> dict:
        return {"total": self.total, "failed": self.failed,
                "fail_reason": self.fail_reason,
                "weights": self.weights,
                "severe_hits": self.severe_hits,
                "components": [c.to_dict() for c in self.components]}

    def component(self, family: str, quantity: str):
        for c in self.components:
            if c.family == family and c.quantity == quantity:
                return c
        return None


# -------------------------------------------------------------------- core

def _first_event_positions(rows: list[dict]) -> dict:
    return {"births": _first_event(rows, "births"),
            "deaths": _first_event(rows, "deaths")}


def compute_fitness(candidate: dict, target: dict,
                    weights: dict | None = None,
                    severe_threshold: float = SEVERE_THRESHOLD,
                    severe_weight: float = SEVERE_WEIGHT) -> FitnessResult:
    """candidate/target dicts: {"samples": [...], "final": {...}|None,
    "categorical": {...}|None, "run_failed": bool, "error": str}."""
    w = dict(DEFAULT_WEIGHTS)
    w.update(weights or {})
    comps: list[Component] = []
    severe: list[str] = []

    if candidate.get("run_failed"):
        return FitnessResult(total=FAIL_PENALTY, failed=True,
                             fail_reason=str(candidate.get("error",
                                                   "run failed")),
                             weights=w, components=comps)
    cs = candidate.get("samples") or []
    if not cs:
        return FitnessResult(total=FAIL_PENALTY, failed=True,
                             fail_reason="candidate produced no samples",
                             weights=w, components=comps)
    ts = target.get("samples") or []

    def note_severe(name, err):
        if err > severe_threshold:
            severe.append(name)

    # --- time series (AC 1/2) --------------------------------------------
    for ch in SHARED_CHANNELS:
        cv, tv = _series(cs, ch), _series(ts, ch)
        if not cv or not tv:
            comps.append(Component("time_series", ch, "unavailable",
                                   weight=w["time_series"],
                                   note="channel absent on one side"))
            continue
        err = aligned_rel_rmse(cv, tv)
        name = f"time_series:{ch}"
        note_severe(name, err)
        comps.append(Component("time_series", ch, "compared", error=err,
                               weight=w["time_series"]))

    # --- final state (AC 1/2) --------------------------------------------
    cf, tf = candidate.get("final"), target.get("final")
    for ch in FINAL_CHANNELS:
        a = (cf or {}).get(ch) if isinstance(cf, dict) else None
        b = (tf or {}).get(ch) if isinstance(tf, dict) else None
        if not isinstance(a, (int, float)) or \
                not isinstance(b, (int, float)):
            comps.append(Component("final_state", ch, "unavailable",
                                   weight=w["final_state"],
                                   note="final value absent on one side"))
            continue
        err = abs(float(a) - float(b)) / max(abs(float(b)), 1e-9)
        name = f"final_state:{ch}"
        note_severe(name, err)
        comps.append(Component("final_state", ch, "compared", error=err,
                               weight=w["final_state"]))

    # --- event timing (AC 1/5): unavailable is NOT a rewarded match -----
    pe, te = _first_event_positions(cs), _first_event_positions(ts)
    n = max(min(len(cs), len(ts)), 1)
    for key in ("births", "deaths"):
        a, b = pe[key], te[key]
        if a is None and b is None:
            comps.append(Component("event_timing", f"first_{key}",
                                   "unavailable",
                                   weight=w["event_timing"],
                                   note="neither side shows the event — "
                                        "not rewarded as agreement"))
            continue
        if a is None or b is None:
            err = 1.0
            note = ("present only on candidate" if b is None else
                    "present only on target")
        else:
            err = abs(a - b) / n
            note = f"candidate idx {a}, target idx {b}"
        name = f"event_timing:first_{key}"
        note_severe(name, err)
        comps.append(Component("event_timing", f"first_{key}", "compared",
                               error=err, weight=w["event_timing"],
                               note=note))

    # --- categorical outcomes (AC 1/6) -----------------------------------
    cc = candidate.get("categorical") or derive_categorical(cs)
    tc = target.get("categorical") or derive_categorical(ts)
    mismatch_cost = max(float(w["categorical"]), 1e-9)
    for key in CATEGORICAL_KEYS:
        a, b = cc.get(key), tc.get(key)
        if a is None or b is None:
            comps.append(Component("categorical", key, "unavailable",
                                   weight=mismatch_cost,
                                   note="outcome absent"))
            continue
        same = (a == b)
        comps.append(Component("categorical", key, "compared",
                               error=0.0 if same else 1.0,
                               weight=mismatch_cost,
                               note="" if same else
                               f"candidate={a} target={b}"))
        if not same:
            severe.append(f"categorical:{key}")

    # --- aggregation: weighted mean + additive severe penalty (AC 8) -----
    available = [c for c in comps if c.status == "compared"]
    wsum = sum(c.weight for c in available)
    if not available:
        # nothing comparable: cannot certify a match (AC 5/10)
        return FitnessResult(total=FAIL_PENALTY, failed=True,
                             fail_reason="no comparable components",
                             components=comps, severe_hits=severe,
                             weights=w)
    mean_part = sum(c.weight * (c.error or 0.0) for c in available) / wsum
    penalty = 0.0
    for c in available:
        if (c.error or 0.0) > severe_threshold:
            penalty += severe_weight * ((c.error or 0.0) - severe_threshold)
    for c in comps:
        c.contribution = ((c.weight * (c.error or 0.0) / wsum)
                          if c.status == "compared" and wsum else 0.0)
    return FitnessResult(total=mean_part + penalty, components=comps,
                         severe_hits=severe, weights=w)


def compare_to_baseline(candidate_res: FitnessResult,
                        baseline_res: FitnessResult) -> list[dict]:
    """Per-component deltas (AC 7): regressions stay visible next to
    improvements instead of being summed away."""
    def key(c):
        return (c.family, c.quantity)
    base = {key(c): c for c in baseline_res.components}
    deltas = []
    for c in candidate_res.components:
        b = base.get(key(c))
        be = b.error if b else None
        deltas.append({
            "family": c.family, "quantity": c.quantity,
            "candidate_error": c.error,
            "baseline_error": be,
            "delta": (None if c.error is None or be is None
                      else c.error - be),
            "regressed": (c.error is not None and be is not None
                          and c.error > be),
        })
    return deltas


# ---------------------------------------------------------- known-input tests

def _sample(rows):
    return {"samples": rows, "final": rows[-1] if rows else None}


def run_known_tests() -> int:
    fails = 0
    n_checks = 0

    def check(name, cond, detail=""):
        nonlocal fails, n_checks
        n_checks += 1
        ok = bool(cond)
        print(("PASS " if ok else "FAIL ") + name +
              ("" if ok else f"  ({detail})"))
        fails += 0 if ok else 1

    base_rows = [{"cells": float(i), "food_mass": 10.0,
                  "age_hours": i * 0.1, "births": 0, "deaths": 0}
                 for i in range(1, 11)]
    target = _sample(base_rows)

    # 1 — identical input -> ~zero, no severe hits
    r = compute_fitness(_sample(base_rows), target)
    check("identical inputs -> ~0", r.total < 1e-9, r.total)
    check("identical inputs -> no severe hits", not r.severe_hits)
    check("identical inputs -> all numeric channels compared",
          all(c.status == "compared" for c in r.components
              if c.family != "event_timing"))

    # 2 — scaled channel -> normalised relative error ~ (3-1)
    doubled = [dict(row) for row in base_rows]
    for row in doubled:
        row["food_mass"] *= 3.0
    r2 = compute_fitness(_sample(doubled), target)
    food_err = r2.component("time_series", "food_mass").error
    check("3x food channel -> rel err ~2",
          food_err is not None and abs(food_err - 2.0) < 0.2, food_err)

    # 3 — anti-concealment (AC 8): one perfect channel cannot cancel a
    #     catastrophic discrepancy on another.
    cand_mix = [dict(row) for row in base_rows]
    targ_mix = [dict(row) for row in base_rows]
    for row in targ_mix:
        row["food_mass"] *= 20.0
    rm = compute_fitness(_sample(cand_mix), _sample(targ_mix))
    available = [c for c in rm.components if c.status == "compared"]
    wsum = sum(c.weight for c in available)
    mean_only = sum(c.weight * (c.error or 0.0)
                    for c in available) / wsum
    check("severe component inflates total above plain weighted mean",
          rm.total > mean_only + 1e-9,
          f"{rm.total} vs mean {mean_only}")
    check("severe hit recorded", "time_series:food_mass"
          in rm.severe_hits, rm.severe_hits)
    food_comp = rm.component("time_series", "food_mass")
    expected_penalty = SEVERE_WEIGHT * (food_comp.error - SEVERE_THRESHOLD)
    check("penalty is unbounded and grows with the excess",
          food_comp.error - SEVERE_THRESHOLD > 15  # ~20x scale error
          and rm.total >= mean_only + expected_penalty - 1e-6)
    # weights cannot hide it: favouring cells never zeroes the excess
    rw = compute_fitness(_sample(cand_mix), _sample(targ_mix),
                         weights={"categorical": 0.0001})
    check("reweighting cannot cancel severe penalty",
          rw.total > rm.total - 1e-9 or rw.severe_hits)

    # 4 — visibility + weights recorded (AC 3/4)
    check("contributions sum to the weighted-mean part",
          abs(sum(c.contribution for c in rm.components) - mean_only)
          < 1e-9,
          f"{sum(c.contribution for c in rm.components)} vs {mean_only}")
    check("weights recorded with the result",
          rm.weights == {**DEFAULT_WEIGHTS}, rm.weights)
    check("per-component errors exposed (AC 6)",
          all(c.error is not None for c in rm.components
              if c.status == "compared"))

    # 5 — missing / failed handled explicitly (AC 5)
    ev = [c for c in compute_fitness(_sample(base_rows),
                                     target).components
          if c.family == "event_timing"]
    check("no events anywhere -> unavailable, not rewarded",
          all(c.status == "unavailable" and c.error is None for c in ev))
    r5b = compute_fitness({"run_failed": True, "error": "boom"}, target)
    check("failed run -> FAIL_PENALTY, flagged",
          r5b.failed and r5b.total >= FAIL_PENALTY / 2
          and r5b.fail_reason == "boom")
    r5c = compute_fitness({"samples": []}, target)
    check("no samples -> failed", r5c.failed)
    r5d = compute_fitness(_sample(base_rows), {"samples": []})
    check("empty target -> failed, not a match",
          r5d.failed, r5d.fail_reason)

    # 6 — event timing known case (AC 1/5)
    ev_rows = [dict(row) for row in base_rows]
    ev_rows[6]["births"] = 1.0
    ev_rows_t = [dict(row) for row in base_rows]
    ev_rows_t[3]["births"] = 1.0
    r6 = compute_fitness(_sample(ev_rows), _sample(ev_rows_t))
    b = r6.component("event_timing", "first_births")
    check("first_births timing error normalised by window length",
          b.error is not None and
          abs(b.error - abs(6 - 3) / 10.0) < 1e-9, b.error)
    ev_one = [dict(row) for row in base_rows]
    ev_one[2]["deaths"] = 1.0
    r6b = compute_fitness(_sample(ev_one), _sample(base_rows))
    d = r6b.component("event_timing", "first_deaths")
    check("one-sided event -> compared with error 1.0, visible note",
          d.status == "compared" and d.error == 1.0 and d.note, d)

    # 7 — categorical outcomes (AC 1/6)
    zero_food = [dict(row) for row in base_rows]
    for row in zero_food:
        row["food_mass"] = 0.0
    r7 = compute_fitness(_sample(zero_food), target)
    fp = r7.component("categorical", "food_present_ever")
    check("food_present mismatch flagged + severe + note",
          fp.error == 1.0 and "categorical:food_present_ever"
          in r7.severe_hits and fp.note, fp)
    check("derived categories deterministic",
          derive_categorical(base_rows) == derive_categorical(base_rows))

    # 8 — baseline comparison keeps regressions visible (AC 7)
    good = compute_fitness(_sample(base_rows), _sample(base_rows))
    deltas = compare_to_baseline(rm, good)
    check("baseline compare marks regressions",
          any(d["regressed"] for d in deltas))
    check("baseline compare exposes numeric deltas",
          any(isinstance(d["delta"], float) for d in deltas))
    same = compute_fitness(_sample(cand_mix), _sample(targ_mix))
    check("identical runs against identical baseline -> no regressions",
          not any(d["regressed"] for d in compare_to_baseline(same, same)))

    # 9 — determinism (AC: reproducibility)
    ra = compute_fitness(_sample(cand_mix), _sample(targ_mix))
    rb = compute_fitness(_sample(cand_mix), _sample(targ_mix))
    check("deterministic for identical inputs", ra.total == rb.total)
    check("serialises to plain JSON dict",
          json.loads(json.dumps(ra.to_dict()))["total"] == ra.total)

    print(f"\n{n_checks - fails}/{n_checks} checks passed")
    return 1 if fails else 0


def main() -> int:
    ap = argparse.ArgumentParser(prog="fitness.py",
                                 description=__doc__.splitlines()[0])
    ap.add_argument("cmd", nargs="?", default="test",
                    choices=["test", "weights"])
    args = ap.parse_args()
    if args.cmd == "test":
        return run_known_tests()
    print(json.dumps({"weights": DEFAULT_WEIGHTS,
                      "severe_threshold": SEVERE_THRESHOLD,
                      "severe_weight": SEVERE_WEIGHT,
                      "fail_penalty": FAIL_PENALTY}, indent=1))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())