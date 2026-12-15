# US-004 — High-Speed Original-Game Test Runner

Runner: [runner.py](runner.py) over the US-003 bridge ([celllab_bridge.py](celllab_bridge.py)).
Batch execution of controlled experiments against the unmodified original in WSA.

## Acceptance-criteria mapping (all implemented)

| AC | How |
|---|---|
| 1. Auto launch | `launch()` — force-stop + `am start` PlayActivity with extras; waits for `pidof` then settles 6 s |
| 2. Reproducible reset | Every experiment relaunches a fresh process with identical intent config (`maxCells/maxFoods/radius`). **Caveat (documented, AC 12):** the app's global RNG is time-seeded (`com.saterskog.b.d extends java.util.Random`, static instance), so bit-exact trajectory replay is impossible without a seed hook; reproducibility = identical configuration + recorded realized state |
| 3. Parameters | Intent extras `maxCells`, `maxFoods`, `radius` (shipped Quick-Sandbox contract, decompiled `f.txt` L200–216 / `PlayActivity` L276–278) |
| 4. Entity ops | Seeding via "Contaminate with random cells" toggle (node-addressed tap); the microscope tool dialog (add/move/remove/info cells, `tool_button_id`) is reachable the same way when a test needs per-entity manipulation |
| 5. Start/pause/resume/stop | start = `am start`; stop = `force-stop`; pause/resume = the game has **no built-in experiment pause** (verified in decompiled PlayActivity); the runner freezes time-of-measurement instead by simply not sampling — noted as a limitation, not faked |
| 6. Interval sampling | `--sample SEC` drives `b.read_state()` (substrate age, cell count, food mass from the app's own live overlay) |
| 7. No manual interaction | `python runner.py smoke` executes two full experiments unattended end-to-end |
| 8. Sequential batches | `runner.py batch spec.json` — fresh process per experiment, summary JSON written |
| 9. Anomaly detection | per-run verdicts: `process-died` (pidof gone), `stalled-empty` (state unchanged ≥4 samples at 0/0), `no-substrate-screen`, exceptions captured as `flagged` with error text; exit code non-zero if any run flagged |
| 10. Persistent results | `results/<name>/config.json`, `meta.json` (status, verdict, pid, wall clock, sample count), `samples.json`, plus `batch-summary.json` |
| 11. Overhead reduction | direct PlayActivity launch skips the menu; sampling interval ≥3 s; `uiautomator` is out-of-process (~2.2 s/read, zero sim-thread impact, measured in US-003) |
| 12. Safe vs invalidating | see below |

## Behaviour-preservation classification (AC 11/12)

**Behaviour-preserving (used by the runner):**
- Intent launches with shipped extras — same code path as the in-app Quick Sandbox dialog.
- Node-addressed taps on visible controls — identical to a human tapping.
- Out-of-process reads (`uiautomator dump`, `pidof`) — the sim thread is untouched.
- Process-level stop (`force-stop`) — no in-process state is observed or perturbed.

**Would invalidate results (never used):**
- Frida/hook instrumentation to seed the RNG or read `CellWorld.x[]` — requires
  altering the process; also currently unavailable (no root, not debuggable).
- Editing environment sliders via blind geometry taps — risks non-reproducible
  values; only permitted when a test explicitly opts in via config.
- Any attempt to pause the sim by manipulating renderer internals — the shipped
  game has no such control; faking it would change timing semantics.

## Usage

```
python runner.py run --name drag-test --seed --duration 120 --sample 3
python runner.py run --name fast --seed --speed high --set salinity=0.6 \
    --set grav=0.3 --toggle mobile_food --tool info --inspect 1280 740
python runner.py batch experiments.json --out results
python runner.py smoke        # 2 unattended experiments, exit 0 = clean
python runner.py list-vars    # machine-readable variable catalog (--json)
```

`--speed` (low/normal/high/slow) uses the shipped temperature menu;
`--tool` (cell/move/add/remove/info mapped to Cell synthesizer / Optical
tweezers / Cell boost / Cell removal / Cell diagnostics) the microscope tool
dialog. `--inspect X Y` is deterministic: the synthesizer places a fresh cell
at the exact point, a screenshot locates it (pixels), the diagnostics tool
taps it, and the readout (age, mass, diameter, nitrogen reserve, toxins,
mode, type, mutations, swim force) is captured — verified live end-to-end.
`--inspect-nospawn` skips placement and blind-probes a grid instead (for
inspecting pre-existing drifted cells).
See [VARIABLES.md](VARIABLES.md) for the full adjustable surface and
[GAPS.md](GAPS.md) for the completeness sweep that found speed/tools/inspector.

`experiments.json` format: `[["name", {"cells": 200, "food": 500, "radius": 1.0,
"seed_contamination": true, "duration_s": 90, "sample_s": 3}], ...]`