# Knowledge Index (US-011)

Quick map of what is persisted where. Details: [DATA-FORMATS.md](DATA-FORMATS.md).

## This store

| File | Contents |
|---|---|
| `findings.json` | 11 reverse-engineering findings with evidence pointers (AC 3) |
| `changelog.jsonl` | append-only change history + integrity snapshots (AC 7) |
| `provenance.py` | git/rust-binary/python/apk version capture for run metas (AC 6) |
| `record_change.py` | changelog + drift-verification CLI |

## Where the rest lives

| Knowledge | Location |
|---|---|
| Experiment definitions | `us006-framework/experiments/` (2), `us007-catalog/experiments/` (207) |
| Coverage | `us007-catalog/coverage.json`, `COVERAGE.md` |
| Variable registry (55) | `us008-registry/registry.json` |
| Mechanics registry (25) | `us008-registry/mechanics.json` |
| Comparison results | `us009-compare/report/comparison-report.json` |
| RE evidence | `us002-evidence/`, `US-002-RE-REPORT.md` |
| Original-game docs | `us004-runner/VARIABLES.md`, `GAPS.md`, `README.md` |
| Differences | `DIFFERENCES.md`, `RUST-INTERFACE.md` |
| Results | `us006-framework/results*/`, `us007-catalog/results-sample/`, `us009-compare/results/`, `us009-compare/results-e2e/` |
| End-to-end workflow | `us012-e2e/pipeline.py`, `WORKFLOW.md` (single-command dual-backend runs) |
| Tunable parameter registry | `us013-params/parameters.json` (73 parameters: surface + cell-tuning; calibration source of truth) |
| Reference calibration datasets | `us014-dataset/dataset.py` + `datasets/calibration-ref/` (immutable versioned snapshots; `verify` for integrity) |
| Parameter optimiser | `us015-optimise/` (pycma CMA-ES over the US-013 parameter space against US-014 datasets; runs/ artefacts) |
| Fitness function | `us016-fitness/fitness.py` (transparent 4-family objective; anti-concealment severe penalty; per-component breakdown; used by the optimiser) |
| Sensitivity analysis | `us018-sensitivity/sensitivity.py` + `analysis/` (perturbation-based sensitivity per parameter/experiment/channel; effect-vector correlations flag non-identifiability; weak-influence vs non-identifiable distinction; observable-only disclaimer) |
| Calibration job manager | `us017-jobs/calmgr.py` + `jobs/` (user-controlled jobs: create/run/pause/resume/cancel, exclusive lock, checkpoints, CPU limits; jobs tagged calibration vs infrastructure-test) |
| Candidate management | `us020-candidates/candidates.py` + `runs/` + `exports/` (persistent runs/candidates; compare vs baseline; label/retain/discard/export; never auto-applied) |
| Independent validation | `us021-validate/validate.py` + `heldout.json` (held-out registry enforced in calmgr/optimise; candidate vs baseline on unseen experiments; validated only when complete) |
| Unified calibration workflow | `us023-workflow/workflow.py` (one manual chain: datasets -> params -> bounded start-test -> candidates compare -> held-out validate -> inert export; doctor reports limitations; nothing auto-applied) |
| Dashboard | `us010-dashboard/site/index.html` (Knowledge + Calibration views included) |
| Live control surface | `us024-control/control_server.py` + `README.md` (localhost web panel: run experiments, saved configs, game launch via Rust `--apply-config`, run compare, live fitness tuning, calibration job actions; dashboard LIVE mode; candidates never auto-applied) |

## Session continuity rule

Before re-investigating anything (a variable, a UI path, a bug), **check
`findings.json` first**. Confirmed findings are settled; do not redo them
unless new evidence contradicts them — in that case add a new finding and
mark the old one `superseded`, then `record_change.py record --kind finding`.