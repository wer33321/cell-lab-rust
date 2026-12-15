# US-008 — Variable & Mechanics Registry

The central, continuously-updated registry of every discovered simulation
variable and mechanic, connecting reverse-engineering findings, the
experiment catalogue, measurements, and comparison results.

| file | what |
|---|---|
| `registry.json` | every discovered variable: unique id, name, description, dtype, units, accessible values, status (`confirmed`/`inferred`/`unknown`), discovery provenance (how/where), per-backend access (original/rust × read/write + notes), experiment links (`manipulated_by` / `measured_by`), relationships, uncertainty notes |
| `mechanics.json` | separate mechanics registry: id, description, evidence (PHYSICS_SPEC sections / live findings), associated variable ids (validated), experiment links |
| `REGISTRY.md` | human synthesis: variable/mechanic tables + the visible-gaps section |
| `build_registry.py` | regenerates everything and validates cross-references |

## How it stays connected

- Experiment links are resolved live against `us007-catalog/experiments/`
  (manipulation via each definition's `manipulates`; measurement via its
  `measures`) — adding catalogue experiments automatically appears in the
  next rebuild.
- Sources of truth for entries: `PHYSICS_SPEC.md` (decompiled laws),
  `US-002-RE-REPORT.md` / `us002-evidence/`, `us004-runner/VARIABLES.md`
  and `GAPS.md` (static + live variable catalog), `src/sim/testing.rs`
  (rust interface fields), and the US-006/US-007 measurement results.

## Extending (AC 9)

Add an entry to the `SLIDERS` / `CHECKBOXES` / `AGGREGATES` / `CELL_VARS`
tables (or a direct `V(...)` / `M(...)` call), then rerun
`python build_registry.py`. Validation fails the build on: duplicate ids,
mechanics referencing unknown variables, or experiment links that do not
exist in the catalogue — missing information surfaces instead of being
hidden (AC 10).

## Current state

55 variables, 24 mechanics, ~8100 experiment links, validation clean.
Known unknowns are recorded as `unknown`/`inferred` entries (e.g. the
original's nitrates slider semantics, the nitrogen ledger's cross-backend
equivalence) and repeated in the REGISTRY.md gaps section.