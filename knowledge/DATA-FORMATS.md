# US-011 — Persistent Data Formats & Project Knowledge Structure

This directory is the project's **persistent knowledge store**. Everything
the testing system discovers is written to disk in the formats below, so
knowledge survives sessions, tool crashes, and rebuilds, and is never
re-derived by hand.

## Directory layout

```
knowledge/
  provenance.py      software-version capture (git/rust-binary/python/apk)
  record_change.py   changelog + integrity snapshot CLI (AC 7)
  findings.json      reverse-engineering findings index (AC 3)
  changelog.jsonl    append-only change history (AC 7)
  INDEX.md           this store's contents at a glance
  DATA-FORMATS.md    this document (AC 10)
```

## Persistent artifacts across the workspace

| Artifact | Location | Format | AC |
|---|---|---|---|
| Experiment definitions (neutral) | `us006-framework/experiments/*.json`, `us007-catalog/experiments/*.json` | JSON, schema 1 (schema.py) | 1 |
| Coverage map | `us007-catalog/coverage.json`, `COVERAGE.md` | JSON + Markdown | 5 |
| Variable registry | `us008-registry/registry.json` | JSON (55 variables) | 4 |
| Mechanics registry | `us008-registry/mechanics.json` | JSON (25 mechanics) | 4 |
| Cross-backend comparison | `us009-compare/report/comparison-report.json`, `COMPARISON.md` | JSON + Markdown | 2, 9 |
| RE evidence (decompiled classes) | `us002-evidence/*.json`, `US-002-RE-REPORT.md` | JSON + Markdown | 3 |
| Original-game variable docs | `us004-runner/VARIABLES.md`, `GAPS.md` | Markdown | 3 |
| Interface differences | `DIFFERENCES.md` | Markdown | 3 |
| Findings index | `knowledge/findings.json` | JSON | 3 |
| Change history | `knowledge/changelog.jsonl` | JSONL (append-only) | 7 |
| Dashboard payload | `us010-dashboard/site/data.js` + `index.html` | generated JS/HTML | 8 |

## Execution results layout

Results live **separately from definitions** and are referenced by id +
`definition_hash` — the same experiment always maps to both backends:

```
<results-root>/<experiment-id>/<backend>/rep-N/
  meta.json            run metadata + provenance (see below)
  samples.json         time series (original: t_wall/age_hours/cells/
                       food_mass; rust adds sim_seconds/food_particles/
                       bonds/nitrates/births/deaths)
  samples.partial.json incremental checkpoint written during the run;
                       deleted after successful completion
  final.json           final-state measurement
  readouts.json        per-cell inspector readouts
<results-root>/<experiment-id>/<backend>/summary.json
                       per-backend repetition summary
```

Result roots: `us006-framework/results/`, `us006-framework/results-verify/`,
`us007-catalog/results-sample/`, `us009-compare/results/`.
Original and rust measurements are stored in separate `<backend>/`
directories; correspondence is maintained through
`experiment_id` + `definition_hash` (the pairing key used by
`us009-compare/compare.py` and the dashboard).

### meta.json fields

| Field | Meaning |
|---|---|
| `backend`, `experiment_id`, `definition_hash`, `repetition` | identity |
| `status` | `ok` / `failed` / `incomplete` |
| `error` | explicit failure reason (never silent) |
| `started_iso`, `finished_iso`, `started_wall`, `ended_wall`, `duration_wall` | timestamps (AC 6) |
| `initial_conditions` | intended + realized configuration |
| `samples`, `final`, `readouts`, `native` | measurements + backend specifics |
| `provenance` | **new in US-011**: `{git: {commit, dirty}, rust_binary: {path, sha256}, python, apk?: {version_name}}` |

Provenance is captured by `knowledge/provenance.py`. Missing tools degrade
to `"unknown"` — provenance capture never fails a run. Runs predating
US-011 have no `provenance` field; that is expected and the dashboard
labels them "not recorded".

## Durability guarantees (AC 9)

- All framework writes are **atomic** (`*.json.tmp` + `os.replace`) in
  `us006-framework/runner.py::_write` — a crash mid-write can never leave
  a half-written file.
- `original_backend` flushes `samples.partial.json` (atomic) after every
  sample; if the executor dies, `runner.py` salvages those samples into
  the failure `meta.json` instead of losing them, and notes it in `error`.
- The rust backend emits its samples as one JSON document at the end of
  the subprocess run; its crash-risk window is a single short-lived
  process, and the final write is atomic.
- Git provides a second durable layer for everything under version
  control; `changelog.jsonl` snapshots give file-level drift detection
  independent of git.

## knowledge/findings.json format

```json
{ "id": "fnd.<slug>", "title": "...", "status": "confirmed|resolved|
  documented-difference|superseded|inferred", "discovered": "US-0XX (date)",
  "summary": "...", "surfaces": ["path (context)"], "variables": ["var.*"] }
```

Append-only in spirit: old findings stay; superseded ones are marked
`superseded` rather than deleted. Each finding points at the evidence
files that support it.

## knowledge/changelog.jsonl format

One JSON object per line:

- `{"ts", "kind": "definition|finding|registry|coverage|results|doc",
   "target", "sha256", "note", "actor"}` — single-change record
- `{"ts", "kind": "snapshot", "note", "actor", "digests": {"<surface>":
   {"<relpath>": "<sha256>"}}}` — full integrity snapshot of all tracked
   surfaces

CLI (`knowledge/record_change.py`):

```powershell
python record_change.py record --kind finding --target knowledge/findings.json --note "added X"
python record_change.py snapshot            # hash all 7 tracked surfaces
python record_change.py verify              # drift vs last snapshot
python record_change.py tail --n 20         # recent history
```

## Dashboard access (AC 8)

`us010-dashboard/build_dashboard.py` reads every artifact above
definitions (both roots), runs (all four result roots, incl. provenance),
comparisons, registries, coverage, and this directory (`findings.json`,
`changelog.jsonl`) and emits the single `site/data.js` payload. The
dashboard's **Knowledge** view renders findings, change history, and
per-run provenance. Build with `python build_dashboard.py`; the page is
fully offline (`file://`).