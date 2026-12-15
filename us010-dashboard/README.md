# US-010 — Aggregate Correctness & Coverage Dashboard

A self-contained, dependency-free web dashboard for exploring experiments,
simulation variables, mechanics, and the correctness of the Rust
implementation relative to the original Cell Lab game. Central focus:
correctness per variable / mechanic, not just pass/fail.

## Build & view

```powershell
cd us010-dashboard
python build_dashboard.py        # regenerates site/ from all project data
# then open site/index.html in any browser (file:// works — no server needed)
```

`build_dashboard.py` is a pure collector: it reads the existing artifacts
and writes `site/data.js` (a single `window.DATA = {...}` payload) plus
`site/index.html` (built from `index.template.html`). It never modifies
experiment definitions or results.

## Data sources (read-only)

| Source | Used for |
|---|---|
| `us006-framework/experiments/**/*.json`, `us007-catalog/experiments/*.json` | experiment definitions (id, objective, category, manipulated/measured variables, backends) |
| `results/**` + `us004-runner/results/**` + `us009-compare/results/**` + `us007-catalog/results/**` | run metadata + time-series samples (status, finished, samples) |
| `report/comparison-report.json` | cross-backend pairs: statuses, realized-variable deltas, trajectory metrics, discrete outcomes, event timing, rankings |
| `us008-registry/registry.json`, `us008-registry/mechanics.json` | variable registry (55 vars) + mechanics registry (25 mechanics) |

## Views (acceptance criteria map)

- **Overview** — AC 1 (totals: definitions / executed / ok runs / failed /
  awaiting / pairs compared), AC 12 (largest discrepancies + insufficient
  evidence tables), AC 10 (recent execution history).
- **Variables** — AC 2/3/4/5 (per-variable correctness rows: status
  confirmed/inferred/unknown, original vs rust access, experiments
  manipulating & measuring it, mean/max relative error from comparisons,
  evidence class), AC 11 (filter by id/name, status, evidence; sortable
  columns).
- **Mechanics** — AC 3 (per-mechanic correctness roll-up: linked
  variables, experiment count, worst variable relative error), with a
  detail modal showing associated variables and supporting experiments.
- **Experiments** — AC 6 (every definition inspectable: objective,
  category, tags, per-backend run history), AC 7 (SVG original-vs-rust
  time-series charts inside the experiment modal), AC 8 (realized initial
  conditions, trajectory MAE/RMSE/max/rel-error detail, discrete outcome
  and event-timing tables), AC 11 (filter + sort by category/status/tags).
- **Comparison** — AC 9/10 (pair table with statuses + caveats, variable
  discrepancy ranking, mechanic contribution ranking; measured correctness
  clearly separated from `unavailable` / `unverified` / `coverage-only` /
  `no-experiment-evidence` statuses).

## Design notes

- Single HTML file + one data script; no CDN/framework dependencies, so
  the page works offline from `file://`.
- `sortedTable()` returns an HTML **string** (safe inside view templates);
  click/sort behaviour is attached afterwards via `bindTables(container)`
  using event delegation, so re-sorts and redraws rebind cleanly.
- Uncertainty is never hidden: registry `status` and `evidence` fields
  drive badge colors (green = compared/confirmed, yellow = inferred /
  caveated / degraded, grey = unavailable/coverage-only, red =
  failed/incompatible), and the frozen-sandbox caveat from the
  comparison report is surfaced verbatim in pair notes.
- Rebuild is cheap and idempotent; run it any time experiments or
  comparisons change.
## Calibration view (US-019)

The dashboard integrates the calibration workflow as a read-only scientific
interface: tunable-parameter table with selection and generated calmgr
commands, reference datasets, job monitor (recorded progress, evaluation
counts, fitness-history charts, copyable start/pause/resume/cancel commands),
candidate inspection (per-measurement error breakdowns, validation status,
baseline comparisons, inert export commands), exported-config registry, and
sensitivity/identifiability results with the observable-only disclaimer.

The view never launches jobs and never applies candidates to the Rust game
(AC 4/10/11); every number shown is an actual recorded value (AC 12). Actions
happen through the documented CLIs (us017-jobs/calmgr.py, us020-candidates,
us023-workflow/workflow.py).
