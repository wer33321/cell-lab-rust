# US-020 — Calibration history & candidate management

`candidates.py` gives **persistent, user-decided** management of
calibration runs and their candidate configurations, on top of the
US-015 optimiser runs and US-017 jobs.

**Safety rule (AC 5/8):** candidates live in this store only. Nothing is
ever promoted or applied automatically. `export` merely WRITES a file;
the exported config is inert until the user deliberately applies it by
hand after review.

## Store layout (append-only, atomic writes)

```
us020-candidates/
  runs/<run-id>/
    run.json          provenance: dataset, seed, optimiser settings,
                      parameter bounds, software version, reproduce hint
    candidates.json   candidate registry (best + per-generation bests)
  exports/<name>.json user-exported candidate configs (inert)
```

`run-id` = source run name with `:` → `_`, so re-importing a source is
idempotent (no duplicate registration).

## Commands

| Command | Purpose | AC |
|---|---|---|
| `import <run-dir> [--job <id>]` | ingest finished run artefacts (result.json + optional history.json), register best + generation-best candidates, snapshot job state | 1, 2, 6 |
| `list [run-id]` | runs and their candidates with label/retained/discarded flags | — |
| `show <run-id> <cand>` | full candidate JSON incl. fitness breakdown | 2 |
| `compare <run-id> [c1 c2 ...]` | candidates vs each other AND against baseline; per-component normalised errors; worst component per candidate | 3 |
| `label <run-id> <cand> <text>` | label a candidate | 4 |
| `retain <run-id> <cand> [--note]` | mark promising (records decision) | 4 |
| `discard <run-id> <cand>` | mark discarded (record kept for traceability) | 4 |
| `export <run-id> <cand> <name>` | write `exports/<name>.json` with params + provenance + inert apply_note | 7, 8 |
| `selftest` | known-input tests over a synthetic fixture (no sim, no Android game) | — |

## Candidate record (AC 2)

`best`: fitness, normalized point, physical parameters, full
`fitness_breakdown` (US-016 components + contributions), baseline
comparison deltas, `improved_over_baseline`.
`genN`: origin generation, best fitness, top evaluation params, its
fitness components, `severe_hits`, `n_invalid` (failed evaluations
accounted without corrupting other records).

## Reproducibility (AC 6)

`run.json` records seed, parameter bounds, optimiser exclusions, fitness
config, source directory and a `reproduce_hint` command line, plus the
software version (git + rust binary hash) via `knowledge/provenance.py`,
so a previous run can be reconstructed or investigated.

## Acceptance criteria

* **AC 1** — unique `run-id`; dataset, optimiser settings, bounds, seed,
  and software version recorded at import.
* **AC 2** — candidate configs + fitness breakdowns stored persistently
  (candidates.json).
* **AC 3** — `compare` shows each candidate vs the others, vs baseline,
  per-component errors, and the largest discrepancy.
* **AC 4** — `label` / `retain` / `discard` are explicit decisions.
* **AC 5** — candidates are separate from the active game config (this
  store never writes into `src/sim` or any game config).
* **AC 6** — enough provenance retained to reproduce/investigate.
* **AC 7** — `export` writes a reusable, self-describing config file.
* **AC 8** — nothing is auto-promoted; export prints the manual apply
  reminder.

## Tests

`python us020-candidates/candidates.py selftest` runs 24 known-input
checks over a synthetic fixture and passes (import, bounds/version
recording, candidate storage, failed-eval accounting, compare, lifecycle,
export inertness, idempotent re-import, unknown-run handling).