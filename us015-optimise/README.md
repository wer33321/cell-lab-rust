# US-015 — Numerical Parameter Optimiser (CMA-ES)

`optimise.py` searches Rust substrate parameter configurations that
minimise discrepancy against the US-014 reference dataset (or a
synthetic verifiable objective), using **CMA-ES via pycma** (the
reputable Hansen-formulation implementation, pinned in use as cma 4.x).

```powershell
python optimise.py run --dataset calibration-ref --experiment salt-050-mid-salinity
python optimise.py run --synthetic quadratic --include viscosity,salinity --baseline
python optimise.py run ... --resume runs/<name> --generations 30
```

## AC mapping

| AC | Where |
|---|---|
| 1. Evaluates via the existing Rust testing interface | every candidate = one `cell-lab-rust --test-cli run --spec` invocation (headless, absolute paths, timeout); samples parsed from its JSON output |
| 2. Reputable CMA-ES integration | `cmaes.py` wraps `pip install cma` (pycma, Hansen formulation); ask/tell driver leaves room for other algorithms (an evaluator only needs `evaluate(x) -> (fit, info)`) |
| 3. Scaling, bounds, invalid handling | registry bounds → normalized [0,1] space (`bounds` option), decode clamps; invalid/failed/timeout candidates get a recorded `PENALTY=1e6` and `error` in history — never a crash |
| 4. Non-continuous parameters | booleans and integer/quantized sliders are excluded **with logged reasons** at startup; `cell_tuning` multipliers are excluded because they have no `--test-cli` spec surface (documented per parameter id) |
| 5. Configurable | `--popsize`, `--generations`, `--tolfun`, `--stagnation`, `--sigma`, `--eval-timeout`; stopping honours CMA-ES criteria (`es.stop()`) |
| 6. Records | `runs/<name>/history.json`: per generation the candidates (normalized + physical params), fitness values, errors, best/mean, sigma, invalid count; `result.json`: final best + baseline comparison |
| 7. Seeds | `--seed` (default recorded); **cross-process bit-identical reproducibility verified** (two separate processes, same seed → identical best fitness and parameters). Note: pycma's own `seed` option was unreliable in this build; determinism comes from seeding the global numpy RNG before each `ask()` (documented in cmaes.py) |
| 8. Checkpoint/resume | `checkpoint.json` per generation (mean, sigma, covariance, evolution path, generation counter, config); `--resume runs/<name>` injects state and continues — verified: resumed run improved fitness ~30× further |
| 9. Controlled improvement test | `--synthetic quadratic` with a known optimum: verified live, baseline 0.22 → 0.0148 over 10 generations (and 0.00014 with resume); `result.json` carries `improved_over_baseline` |
| 10. No active-configuration changes | the optimiser only reads definitions/dataset and writes exclusively under `us015-optimise/runs/`; `git status` over definitions/dataset/src shows no optimiser-induced changes |

## Dataset mode caveat

The reference entries can come from either backend (`--target
original|rust`). When targeting `original`, the frozen-sandbox caveat
(`knowledge/findings.json`: `fnd.frozen-sandbox-start`) may dominate the
loss — the optimiser prints this in the run config note, and the
dataset's sha256 + version are recorded in every `result.json` so a
fitness value is always interpretable against an exact reference
snapshot.

## Live evidence (2026-12-15)

- `runs/ds-live`: salt-050-mid-salinity vs original reference, 2
  generations × 4 population, 8 real sim evaluations — baseline 1.2879 →
  1.1471 (improved), 0 invalid candidates.
- `runs/synth-final`: synthetic convergence + cross-process
  reproducibility (identical to 15+ digits).