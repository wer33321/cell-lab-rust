# US-017 — Robust calibration job manager

`calmgr.py` is user-controlled job infrastructure on top of the US-015
optimiser. **Nothing here launches optimisation automatically (AC 10):**
a job is only ever executed by an explicit `run <id>`, and the selftest
uses small bounded jobs explicitly tagged `infrastructure-test` (AC 11).

## Layout

```
us017-jobs/
  calmgr.py            the manager CLI
  jobs/<job-id>/
    job.json           configuration (immutable after create)
    state.json         live state (atomic writes; never corrupted)
    control/           pause / resume / cancel control files
    lock               OS-level exclusive runner lock
    optimise-run/      optimiser artefacts: checkpoint.json,
                       history.json, result.json, console.log
```

## Commands (AC 1/2)

| Command | Purpose |
|---|---|
| `create <id> ...` | configure a job: dataset+experiment, `--include` parameters, popsize, generations, sigma, seed, tolfun/stagnation stopping criteria, weights file, severe thresholds, baseline flag, CPU priority, thread cap |
| `run <id>` | **manually** start the job (foreground, blocking) |
| `status <id>` / `list` | observe progress, best candidate, fitness history, pending control signals |
| `pause <id>` | request pause — the runner checkpoints then waits between generations |
| `resume <id>` | wake an in-process pause, or restart from checkpoint if the runner died |
| `cancel <id> [--force]` | request cancellation at the next generation boundary (checkpoint retained) |
| `selftest` | bounded infrastructure tests (tagged `infrastructure-test`) |

## Acceptance criteria mapping

* **AC 1/2 (configure + manual start)** — `create` validates every knob
  (popsize ≥ 4, generations ≥ 1, dataset existence, priority vocabulary)
  and nothing runs until the user types `run <id>`.
* **AC 3 (observability)** — a monitor thread copies the optimiser's
  per-generation history into `state.json` every 3 s: current generation,
  generations done, evaluations total, invalid-evaluation count, best
  fitness, and the full fitness history. `result.json` adds the best
  parameter set. The optimiser console log is captured on disk.
* **AC 4 (checkpointing/recovery)** — every control transition (pause,
  cancel) persists the CMA-ES checkpoint first. `resume` on a dead
  runner restarts the optimiser with `--resume` and the **remaining**
  generation budget (US-015 addition), so interruption never re-runs
  completed work nor resets the iteration limit.
* **AC 5 (pause/resume/cancel)** — cooperative control files are checked
  by the optimiser between generations; state moves through
  created → running → (paused ⇄ running) → completed/cancelled/failed.
* **AC 6 (failed evaluations)** — the optimiser records per-candidate
  errors and penalties without corrupting job state; process-level
  failures mark the job `failed` with a log tail. State is written
  atomically (tmp + replace), so a crash mid-write leaves valid state.
* **AC 7 (exclusivity)** — `JobLock` takes an OS-level exclusive lock
  (`msvcrt.locking`) on the job directory; a second runner is refused
  while one holds it, and the lock is released automatically if the
  owning process dies (no stale-lock wedges).
* **AC 8 (CPU control)** — `--priority` sets the Windows process priority
  class (idle/below_normal/normal/high) and `--threads` caps BLAS/OpenMP
  threads in the child environment.
* **AC 9 (no Android game needed)** — dataset jobs evaluate purely
  against the stored US-014 reference dataset through the Rust
  `--test-cli`; the original game is never touched during a job. (The
  selftest proves this with a real dataset job.)
* **AC 10 (no automatic substantial runs)** — no scheduler, no retry
  loop, no auto-start; `run` is explicit and blocking.
* **AC 11 (infrastructure vs calibration)** — every job carries
  `kind: calibration` (user-created) or `infrastructure-test` (selftest);
  the distinction appears in `list`, `status`, and the selftest asserts
  tagging.

## Interaction with earlier stories

* Uses the US-013 parameter registry (via `--include` → optimise space).
* Uses US-014 datasets directly; never modifies them.
* Uses the US-015 optimiser as the child process; added
  `--control-dir` / `--priority` / remaining-budget resume to it, and
  made stopping criteria explicit (`tolfun` is now off unless set —
  pycma's default silently ended runs when the objective was flat).
* Fitness evaluation of each candidate goes through US-016.