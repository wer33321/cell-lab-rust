# US-012 — Reliable End-to-End Testing Workflow

One command runs an experiment against **both** implementations and makes
the results inspectable in the dashboard:

```powershell
cd us012-e2e
python pipeline.py list                      # 105 dual-backend experiments
python pipeline.py run salt-050-mid-salinity # full workflow
```

Live-verified 2026-12-15: `salt-050-mid-salinity` passed every stage
(preflight → rust-validate → rust → original → compare → dashboard),
19 original samples, provenance recorded (git `ca767b46`, APK 103),
comparison `complete`, dashboard rebuilt with the fresh pair.

## Stage overview (AC 1, 2, 3, 4, 5, 6)

| Stage | What it does | Component |
|---|---|---|
| `preflight` | ADB device reachable + rust binary present; fails early with a clear message | `adb devices`, binary check |
| `rust-validate` | definition schema validation | `us006-framework/runner.py validate` |
| `rust` | executes on the Rust implementation (~1 min) | `runner.py run <id> --backend rust` |
| `original` | executes on the original game via WSA (~3-4 min: launch → substrate settings → sampling → microscope spawns → readouts → stop) | `runner.py run <id>` |
| `compare` | pairs both backends by `definition_hash`, computes trajectory/variable/outcome metrics | `us009-compare/compare.py` |
| `dashboard` | regenerates the offline dashboard payload | `us010-dashboard/build_dashboard.py` |

Results persist under `us009-compare/results-e2e/<id>/<backend>/rep-N/`
(definition-independent; `meta.json` + `samples.json` + `final.json` +
`readouts.json` + `spec.json`, plus `summary.json` per backend and
`pipeline-report.json` per run — see `knowledge/DATA-FORMATS.md`).

The compare stage scans **all** default result roots, with `results-e2e`
scanned last: a fresh pipeline run of an experiment supersedes older
copies of the same experiment in every downstream view.

## Diagnostics when a stage fails (AC 7)

- Every stage logs start time, command, exit code, elapsed seconds, and
  an output tail to the console **and** to
  `results-e2e/<id>/pipeline-report.json` (atomic write).
- `workflow` records where it stopped: `failed-at-preflight`,
  `failed-at-rust`, `failed-at-original`, `failed-at-compare`,
  `failed-at-dashboard`, or `pass`.
- The pipeline stops at the first failing stage; earlier stages' results
  are kept (never reverted). Known failure modes and recovery:
  - **preflight / adb**: start WSA (`wsacli`/Settings) then retry.
  - **original**: screen-sleep drops inputs are auto-handled (US-006
    wake-screen); a modal in the game needs a manual dismiss — check
    `knowledge/findings.json` first.
  - **rust**: check the printed output tail; result dir contains
    `spec.json` for exact reproduction.
- Stage timeouts are capped (1 h) and recorded as `timeout`.

## Reruns without reconstruction (AC 8)

Configuration lives only in the definition file
(`us007-catalog/experiments/<id>.json`). Rerunning is just
`python pipeline.py run <id>` — optionally with `--reps` semantics via
the underlying runner, `--only rust|original`, `--skip compare,dashboard`,
or `--out <dir>` for a private result root. The framework records
`definition_hash` in every `meta.json`, so reruns of a changed
definition are detectable (the compare stage reports hash mismatch
loudly instead of silently mixing definitions).

## Verified before catalogue expansion (AC 9)

Only `salt-050-mid-salinity` was executed through this workflow so far.
Before running catalogue-wide batches, keep using the pipeline on a few
experiments per category and fix root causes first (each finding is
recorded in `knowledge/findings.json`).

## Adding a new experiment (AC 10)

1. Scaffold: `python ..\us006-framework\runner.py new my-experiment`
   (writes `us006-framework/experiments/my-experiment.json`), or copy an
   existing catalog file and adjust.
2. Set `backends: ["rust", "original"]` for dual runs (the pipeline
   `list` only shows dual experiments), parameters/checkboxes/entities,
   `duration_s`, `measure_every_s`.
3. `python ..\us006-framework\runner.py validate my-experiment`.
4. Run: `python pipeline.py run my-experiment`.
5. Optional science metadata (`objective`, `category`, `manipulates`,
   `measures`, `tags`) — supported by the schema since US-007 and shown
   in the dashboard; regenerate the registry/catalog coverage when adding
   many at once (`us007-catalog/build_catalog.py`,
   `us008-registry/build_registry.py`).
6. Record the addition: `python ..\knowledge\record_change.py record
   --kind definition --target <path> --note "<why>"`.

## Requirements

- WSA running with `com.saterskog.cell_lab` installed (original stage).
- `cargo build` debug binary at `target/debug/cell-lab-rust.exe`
  (rust stage).
- Python 3.11+ with the stdlib only; no third-party packages.