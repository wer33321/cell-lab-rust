# US-014 — Reference Calibration Datasets

`dataset.py` collects measurements produced by the US-006 framework (from
either implementation) into **immutable, versioned** reference datasets
that optimisation reads but never modifies.

```powershell
python dataset.py build calibration-ref --include salt-050-mid-salinity ...
python dataset.py build everything --all-ok          # deliberate bulk build
python dataset.py list
python dataset.py inspect calibration-ref [--backend original|rust]
python dataset.py verify calibration-ref             # integrity check
python dataset.py load calibration-ref               # path for optimisation
```

## Storage contract (AC 5, 8)

```
datasets/<name>/vN/dataset.json     append-only versioned snapshot
datasets/<name>/current.lock.json   version + sha256 of the head version
```

- Builds **always create vN+1** and refuse to overwrite an existing
  version. `verify` recomputes the content sha256 (payload minus the
  `sha256` field, canonical JSON) and compares against both the payload
  and the lock — any modification is reported `MODIFIED` with exit code
  1. Verified live: tampering one sample value flips the check; restoring
  the file restores `OK`.
- Optimisation consumes datasets **read-only** via `load`; the hash makes
  silent mutation impossible to miss.

## Entry contents (AC 1–4)

Each included run becomes one entry:

| Group | Fields |
|---|---|
| Identity / provenance | `source_implementation` (`original` = Android game via WSA, `rust`), `experiment_id`, `definition_hash`, `run_rep` |
| Definition & conditions | full `definition` JSON (parameters, checkboxes, entities, plate, duration, interval), `initial_conditions` |
| Measurement | `interval_s`, `duration_s`, `n_samples`, `time_series` (samples.json), `final_state` (final.json), `final_readouts` (readouts.json) |
| Timestamps | started/finished ISO + wall duration |
| Environment | `provenance` (git commit/dirty, rust binary sha256, python, APK version where captured), `native` backend specifics |
| Evidence | `meta_sha256` of the source run, `result_dir` pointer |

Both backends are stored as separate entries — correspondence is kept via
`experiment_id` + `definition_hash`, and `backends_present` summarises the
mix.

## Validity rules (AC 6)

Only `status == "ok"` repetitions can enter a dataset. `failed` /
`incomplete` runs matching the selection are **logged** in
`dataset.exclusions` with their status and never silently included.
Verified live against fabricated failed + incomplete runs: both were
excluded and the build refused to create an empty dataset.

## Selection (AC 7)

`build` requires a deliberate selection: `--include <ids>`, `--all-ok`,
or explicit `--roots`; `--exclude` prunes. The selection, roots, counts,
and full exclusion log are stored in the dataset's `selection` block and
audited by `inspect`.

## Current reference dataset

`calibration-ref` v1 — 8 entries (4 experiments × both backends):
`salinity-stress`, `salt-050-mid-salinity`, `ref-phagocyte-baseline`,
`nutri-rate-025` (all dual-backend, all ok). sha `bb224fe12eda`.