# US-016 — Scientifically meaningful fitness function

`fitness.py` is the transparent objective used to score how closely a Rust
candidate reproduces the original game's observed behaviour. It is the
evaluation path of `us015-optimise/optimise.py` in dataset mode.

## Measurement families (AC 1)

| Family | Contents | Error metric |
|---|---|---|
| `time_series` | shared channels `cells`, `food_mass`, `age_hours` | index-fraction aligned RMSE, normalised |
| `final_state` | shared final values `cells`, `food_mass` | relative error vs target |
| `event_timing` | first division / first death position | abs step offset / window length |
| `categorical` | derived `food_present_ever`, `survived_to_end`, `trend` | mismatch cost 1.0 |

## Normalisation (AC 2)

Time-series RMSE is divided by the **smaller** of the two series means
(falling back to the larger when the smaller is ≈0). Errors therefore read
as multiples of the smaller observation — symmetric, dimensionless, and
unbounded. (The us009 paired-comparison convention divides by the larger
mean, which bounds every error at 1.0 and would make the severe threshold
unreachable — documented here as a deliberate divergence.)

## Transparency & anti-concealment (AC 3, 6, 8)

* Every component is a `Component` with `family`, `quantity`, `status`,
  `error`, `weight`, `contribution` and a human note; the full list is
  returned in `FitnessResult.components` and serialised via `to_dict()`.
* Aggregation = weighted mean of available components **plus** an additive,
  unbounded severe penalty: any compared component with normalised error
  above `severe_threshold` (default 2.0) adds `severe_weight` (default
  4.0) × excess. A candidate can never cancel a catastrophic discrepancy
  on one channel by matching another; reweighting cannot remove it.
* `severe_hits` lists the offending components by name.

## Missing / invalid data (AC 5, 10)

* Components absent on either side are `status="unavailable"`, contribute 0
  to the weighted mean, and stay visible with a note.
* "No events on either side" is explicitly **not** rewarded as agreement —
  it is marked unavailable.
* Failed runs and empty candidate/target data yield `FAIL_PENALTY` (1e6)
  with a `fail_reason`; nothing comparable ⇒ failed, never "0 error".

## Weights (AC 4)

`DEFAULT_WEIGHTS = {time_series: 1.0, final_state: 1.0,
event_timing: 0.5, categorical: 0.5}`; overridable per call and via
`optimise.py run --weights-file <json>`. Every `FitnessResult` records the
weights it used, and the optimiser records the whole fitness config
(`fitness_config`) in `checkpoint.json` and `result.json`.

## Baseline comparison (AC 7)

`compare_to_baseline(candidate_res, baseline_res)` returns per-component
deltas with a `regressed` flag, so improvements next to regressions stay
visible instead of being summed away. `optimise.py --baseline` stores the
best candidate's breakdown (`fitness_breakdown`) and the per-component
delta table (`baseline_comparison`) in `result.json`.

## Known-input tests (AC 9)

```
python us016-fitness/fitness.py test        # 24 checks, expected exit 0
python us016-fitness/fitness.py weights     # dump default config JSON
```

Covers: identical inputs ≈ 0; scaled channel normalised error; severe
penalty engages, is unbounded and cannot be reweighted away; contribution
sums; unavailable-not-rewarded events; failed/empty handling; event timing
known case; categorical mismatch flagging; baseline regressions;
determinism; JSON serialisation.

## Optimiser integration

`make_sim_evaluator` in [../us015-optimise/optimise.py](../us015-optimise/optimise.py)
calls `compute_fitness` per candidate; history entries carry
`severe_hits` and per-evaluation `fitness_components`; the run result
carries `fitness_breakdown`, `baseline_comparison` and `fitness_config`.
The legacy plain-RMSE helper is kept (marked LEGACY) for reference only.