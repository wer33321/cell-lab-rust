# US-023 — Unified user-controlled calibration workflow

`workflow.py` is the thin integration layer that turns the separate
components into one coherent, manual workflow. It adds no simulation or
optimisation logic of its own — it delegates to the existing pieces.

## The full workflow (every step explicit, AC 13/14)

```
1. datasets   list reference datasets                          (AC 1)
2. params     inspect tunable parameters + bounds              (AC 2)
3. start-test create + run a SMALL bounded calibration job,
              auto-import candidates, compare vs baseline     (AC 4/5/6)
4. results    import any finished run + compare                (AC 6)
5. validate   score a candidate on held-out experiments       (AC 7)
6. export     write an inert candidate config file            (AC 8/14)
```

Under the hood `start-test` delegates to `us017-jobs/calmgr.py`
(which drives `us015-optimise`, evaluated through `us016-fitness` over
`us014-dataset` references), `results`/`export` to `us020-candidates`,
and `validate` to `us021-validate`. Experiment definitions still come
from the unified framework (`us006-framework`).

## Commands

| Command | Does | AC |
|---|---|---|
| `doctor` | component health + framework validation + component self-tests + honest limitations | 9, 11, 12 |
| `datasets` | list reference datasets | 1 |
| `params [--id PATTERN]` | tunable parameters, bounds, calibratable/excluded | 2 |
| `start-test` | bounded job (popsize<=16, generations<=20), import, compare | 4, 5, 6, 13 |
| `results <dir-or-job>` | import a finished run + compare vs baseline | 6 |
| `validate <run> <cand>` | held-out validation | 7 |
| `export <run> <cand> <name>` | inert config export | 8, 14 |
| `selftest` | bounded e2e with controlled data + component self-tests | 10, 13 |

## Safety properties

* **AC 13** — nothing launches automatically; `start-test` is bounded by
  design (rejects popsize>16 or generations>20) and larger calibration
  is a deliberate `calmgr run`. The e2e selftest uses one small
  synthetic job only.
* **AC 14** — no command touches the Rust game config; `export` writes
  an inert file the user must apply by hand.
* **AC 12** — `doctor` prints known limitations (frozen-sandbox
  original-side caveat, cell_tuning has no CLI spec surface, discrete
  params excluded from CMA-ES, spawns-after-sampling bias) instead of
  hiding them.

## Live verification performed

* `doctor`: all components healthy, 357-experiment catalogue validates,
  fitness/candidates/validation self-tests pass.
* `start-test wf-live2` on `nutri-rate-025` (viscosity+salinity):
  ran 2 generations, imported 3 candidates, compared vs baseline.
* `validate wf-live2 best`: 3 true held-out experiments, all improved,
  aggregate 1.057 -> 0.966, validated=true.
* `selftest`: 11/11 e2e checks pass through the full chain.

## Component map

| Component | Path |
|---|---|
| Parameter registry | `us013-params/` |
| Reference datasets | `us014-dataset/` |
| Optimiser (CMA-ES) | `us015-optimise/` |
| Fitness objective | `us016-fitness/` |
| Job manager | `us017-jobs/calmgr.py` |
| Dashboard | `us010-dashboard/` |
| Candidate management | `us020-candidates/` |
| Independent validation | `us021-validate/` |
| Unified experiment framework | `us006-framework/` |
| This workflow layer | `us023-workflow/workflow.py` |