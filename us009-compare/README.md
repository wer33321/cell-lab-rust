# US-009 — Automated Cross-Backend Result Comparison

Compares results of the SAME experiment definition executed against both
implementations (original game via ADB/WSA, Rust sim headless), operating
on variables, entity properties, time-series trajectories, and overall
experimental outcomes.

```
cd us009-compare
python compare.py                                  # scan all default roots
python compare.py --experiment salinity-stress     # one pair
python compare.py --roots A B --out myreport       # custom roots/out
```

Default result roots scanned: `us006-framework/results`,
`us006-framework/results-verify`, `us009-compare/results`.

## What it compares (AC mapping)

| layer | AC | how |
|---|---|---|
| pairing | 1, 7 | same experiment id on both backends; `definition_hash` must match or the pair is marked `incompatible`; missing `meta.json` (run in flight/aborted) is reported as `incomplete-run`, never guessed |
| initial conditions | 2 | intended parameter vs original's *realized* slider value (from two-stage drag accounting) vs rust's set value; abs + relative error per variable |
| trajectories | 3, 4 | shared channels (`cells`, `food_mass`, `age_hours`) compared at index-fraction alignment: MAE, RMSE, max error, bias, relative error (scaled by the larger backend mean so near-zero references stay sane) |
| event timing | 5 | division/death events derived from cell-count steps on both sides: event counts, first-event index, mean/max index offset (with the sample-resolution caveat stated) |
| categorical | 6 | discrete outcomes: survival, population trend, cap compliance, food presence, spawn acceptance/rejection, final-inspect hit — mismatches listed per outcome |
| missing data | 7, 11 | explicit `unavailable` / `unverified` statuses; rust-only channels (births, deaths, nitrates, bonds, food_particles) are never silently compared; backend channels that were not recorded yield `None`, not fabricated values |
| per-variable display | 8 | tables in COMPARISON.md per experiment |
| aggregation | 9 | cross-experiment per-quantity ranking (mean/max relative error) |
| discrepancy sources | 10 | variable ranking + mechanics attribution via the US-008 registry (`mec.*` contribution scores) |
| measured vs unverified | 11 | every printed row carries a status; structural biases (original spawns entities only after the sampling window; discrete feed is rust-only; original display units) are flagged as notes on the pair |

## Outputs

- `report/comparison-report.json` — full machine-readable comparison + ranking
- `report/COMPARISON.md` — human report

## Key finding from the first full run (2026-12-15)

Across 6 paired experiments (5 fresh + salinity-stress), **every original
trajectory read constant zero** while rust progressed. Live diagnosis
(overlay probes): synthesizer spawns DO register in the original overlay
(cells 0→1 immediately), but substrate age/food never advance — the
launched Quick-Sandbox **simulation clock never starts** on the am-start
automation path. This mirrors the rust app's own frozen-start behavior
(`a_new_blank_plate_starts_frozen_empty`); the original's unfreeze gesture
is still UNKNOWN (plain taps don't release it). Recorded in the US-008
registry as `mec.instrumentation-frozen-sandbox-start`. The comparator
detects this state from the DATA (all shared original channels zero while
rust progresses) and prints the caveat on affected pairs automatically —
so trajectory gaps are labeled frozen-vs-stepping simulation, not blamed
on the physics model. Initial-condition comparisons (slider realization)
and spawn/discrete-outcome layers remain fully valid.

## Honest-limitations design

The comparator never invents agreement: structurally biased comparisons are
labelled (entity spawn timing), resolution-limited ones carry caveats
(original substrate age advances in coarse sim-hours), and channels one
backend cannot record are excluded from mismatch counts instead of being
compared against a fabricated default.