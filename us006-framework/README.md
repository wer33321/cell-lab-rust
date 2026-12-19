# Unified Experiment Framework (US-006)

One neutral experiment definition, executed against **either** implementation:
the original game (instrumented over ADB/WSA via `us004-runner/`) or the Rust
simulation (in-process via `--test-cli`, US-005).

## Files

| File | Role |
|------|------|
| `schema.py` | Neutral experiment format (AC 1, 2): parse, validate, hash, discover |
| `naming.py` | Canonical ⇄ original / Rust vocabulary bridge incl. unit conversions (AC 3) |
| `backends.py` | Backend abstraction + registry; normalized result shape (AC 3, 10) |
| `rust_backend.py` | Rust backend: translate → `cell-lab-rust --test-cli run --spec` |
| `original_backend.py` | Original backend: live ADB orchestration of the us004-runner stack |
| `runner.py` | Executor CLI: list / validate / run / new (AC 4–9) |
| `experiments/*.json` | Drop-in experiment definitions (AC 10: no core edits needed) |

## Quick start

```powershell
cd us006-framework
python runner.py list                     # discover experiments + backends
python runner.py validate                 # schema-validate everything
python runner.py new my-test              # scaffold a new definition
python runner.py run flagellocyte-roam    # run one definition
python runner.py run --all --out results  # everything, all listed backends
python runner.py run salinity-stress --backend rust --reps 3
```

## Experiment format (schema 1)

```jsonc
{
  "schema": 1,
  "id": "kebab-case-unique-name",
  "name": "Human title",
  "description": "...",
  "backends": ["rust", "original"],   // which implementations to run
  "repetitions": 2,                    // AC 4
  "duration_s": 45,                   // AC 2
  "measure_every_s": 3,               // AC 2/6 sampling interval
  "speed": "high",                    // original-only sim speed
  "parameters": { "salinity": 0.9 },  // canonical slider names (AC 2)
  "checkboxes": { "cell_aging": true },
  "entities": [                       // AC 2/3: dish-normalized positions
    { "kind": "phagocyte", "position": [0.0, 0.0], "count": 3 }
  ],
  "feed": 10,                         // rust-only discrete food seeding
  "plate": { "dish_diameter": 520 },  // rust plate extras (AC 2)
  "measure_final": true               // AC 6: final-state + per-cell readout
}
```

Canonical names are the **Rust field names**; `naming.py` translates them per
backend (original uses `fricd`/`grad`/`dens`, plus scale conversions:
lumpiness ×100, gradient sign-flip ×2, lump-size linear map — see
`naming.py` and [`../DIFFERENCES.md`](../DIFFERENCES.md)).

## How an experiment runs

1. `runner.py` discovers definitions in `experiments/` (and any `--dirs`).
2. For each selected experiment × backend × repetition, the backend
   translates the neutral definition into native calls and executes.
3. Results are written **separately from the definition** (AC 9):
   `results/<experiment-id>/<backend>/rep-N/{meta.json, samples.json,
   final.json, readouts.json}`; `meta.json` references the definition by id +
   sha256 hash, never copies it. `summary.json` aggregates the repetition.
   Since US-011 all writes are atomic (tmp + replace), every `meta.json`
   carries a `provenance` block (git commit/dirty, rust binary sha256,
   Python version; APK version for original runs) from
   `../knowledge/provenance.py`, and the original backend flushes
   `samples.partial.json` checkpoints during sampling — a crashed executor
   salvages those samples into its failure meta instead of losing them.
4. Every repetition ends with an explicit status (AC 7):
   - `ok` — completed with samples
   - `failed` — backend error (e.g. WSA unreachable), message recorded
   - `incomplete` — timeout / no samples (stalls detected)

## Reproducibility (AC 8)

- **Rust backend**: deterministic for a fixed substrate + entity list +
  spawn order (the sim's RNG is seeded and sequential). Repetitions replay
  identically unless the definition changes.
- **Original backend**: entity spawn positions are exact (synthesizer taps),
  but contamination and nutrient spawning are stochastic in the app; the
  result metadata states this explicitly rather than claiming determinism.

## Device lanes (original backend)

The original backend force-stops and relaunches the game per experiment, so
two concurrent callers on the SAME device would destroy each other's runs.
It therefore runs on **device lanes**: WSA is always lane 0, and any extra
reachable Android device declared in `devices.json` becomes an additional
lane. Multiple original experiments run in parallel — one per lane — while
the same device is never double-booked.

- Each experiment claims its device for the whole run via a per-device lock
  (`.locks/original-<serial>.lock`, holds the owning PID). A second caller
  for that device waits for another free device rather than racing.
- Locks whose owner process is gone (or leaked by this same process) are
  reclaimed automatically; an inconclusive liveness check never steals a
  device. A legacy single lock (`.original_backend.lock`) from an old-code
  runner is honoured as "WSA busy" so a new run can never interrupt it.
- A `try/finally` in `execute()` guarantees the lock and lane slot are
  released on every exit path (including mid-run crashes), so a failed
  experiment can never wedge its lane.
- Adding a lane: put one entry per extra device in `devices.json`
  (`{"serial": ..., "name": ...}`). A device only becomes a lane once it
  answers adb; an unreachable entry degrades to fewer lanes, never fails
  runs. With no extra devices this behaves exactly like the old single-device
  serial path. **Verify touch input registers on any added device before
  trusting it** — a device whose injected taps are dropped cannot run the
  original backend (an API-30 AVD on this host exhibited exactly that).
- Each worker thread binds itself to its device (`celllab_bridge.set_device`),
  so every adb call and UI-dump cache a lane touches targets only that
  device; lanes never read each other's screen.

## Tier 1 harness speedups (behaviour-preserving)

The original-side UI automation was sped up without changing what is
measured (identical injected input events, identical UI dumps):

- `uiautomator dump` + `cat` merged into one adb launch, with a sub-second
  cache that every input event invalidates.
- Fixed settle sleeps replaced by readiness polling; worst-case budgets
  unchanged.
- The microscope tool dialog runs once per experiment instead of per spawn;
  a pixel soundness check re-opens the dialog if a selection was lost.
- Experiments with no microscope work (no entities, no speed change) skip
  the scope transition entirely.

Regression tests: `us004-runner/tests/test_tier1_speedups.py` (offline,
device mocked).

## Extending (AC 10)

- **New experiment**: drop a JSON file into `experiments/` — discovered
  automatically, no code changes.
- **New backend**: subclass `backends.Backend`, implement `execute()`,
  decorate with `@register_backend`. Nothing in `schema.py` or `runner.py`
  changes.

## Backend asymmetries (documented, not hidden)

| Feature | Rust | Original |
|---------|------|----------|
| Parameter/checkbox setting | exact (library) | via UI sliders/checkboxes (two-stage drag) |
| Entity spawn | exact world position + kind, live during the run | synthesizer tap; **after** the sampling window (the substrate screen cannot host scope entities, and scope→substrate switching with living cells is flaky — the app's Discard-dialog policy; one-way substrate→microscope is reliable) |
| Discrete `feed` | yes | no (nutrient-rate slider governs spawning) |
| Sim speed | n/a (headless, as fast as CPU) | temperature menu low/normal/high/slow |
| Per-cell final readout | full (all cells, genes) | info-tool overlay (one cell) |
| Determinism | full | positions exact; contamination/nutrient spawns stochastic |

Original-backend execution order: launch → substrate settings (+ optional
contamination seed) → time-series sampling on the substrate screen →
microscope phase (speed, entity spawns, final readout) → stop.

### Original-backend reliability notes (root-caused live)

- **Screen sleep drops all input.** The WSA device ships with
  `screen_off_timeout=15000` and no stay-on: after 15 s without touch the
  screen goes black (`mCurrentFocus=null`) and *every* injected tap is
  silently dropped — this was the real cause of "microscope tab stops
  responding after sampling". Fix: `launch()` sets
  `stay_on_while_plugged_in=7`, and every screen transition sends
  `KEYCODE_WAKEUP (224)` first (`runner.wake_screen()`, a no-op on an
  awake screen). Verified: 45 s touchless sampling window, then
  microscope switch + 3/3 spawns + final readout all succeed.
- **Transition retries carry a 2.5 s cooldown** (`open_microscope`,
  `open_substrate_screen`) plus a 12 s backend-level retry, to ride out
  any residual WSA input stalls without invalidating results.
- The microscope phase remains *best-effort by design* (the original's
  Discard-dialog policy makes scope→substrate return unreliable); when it
  fails, `meta.json` records the warning explicitly instead of silently
  degrading.