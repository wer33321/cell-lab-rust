# US-024 — Live control surface

A local web control panel that connects the dashboard to the running system.
It serves the dashboard **and** a JSON API so you can run experiments,
launch the game with saved configurations, compare runs, tune the fitness
function, and drive calibration jobs — all from the browser.

## Start it

```powershell
python us024-control/control_server.py            # http://127.0.0.1:8765/
python us024-control/control_server.py --port 9000
```

The dashboard builds itself only statically — run
`python us010-dashboard/build_dashboard.py` once after template changes;
everything else is live via the API. The header shows a green **LIVE**
indicator when the control server is reachable; opened from plain
`site/index.html` (file://) the dashboard stays fully functional in
read-only mode (no live actions).

## What the UI adds (LIVE mode)

The home view is **🧪 Lab** — one screen, three cards: *Run a test*
(search + checkboxes + one big RUN button), *Tests* (every run with a live
progress bar, PASS/FAIL/CANCEL stamps, per-row and global STOP buttons, and
a details modal with the live log plus cells/food graphs from stored
samples), and *Play with the game* (registry-bounded sliders → save as a
config → START GAME / STOP GAME). The older research views live under the
**Advanced ▾** toggle.

| View | Live capability |
|---|---|
| **Lab (home)** | search-first experiment picker, one-click RUN, live progress bars, stop buttons everywhere, per-run log + graph modal, slider panel that launches the game with a saved config |
| **Run (full)** | select experiments (filters, category, backend, reps), start batches through the experiment framework, poll run history, open a live-logging modal per run, compare two stored run pairs |
| **Configs** | create/edit/delete parameter configs (registry-bounded sliders), diff two configs, snapshot a saved game plate into a config, launch the game with `--apply-config <config>`, stop the game, launch default |
| **Fitness** | tune the four US-016 family weights + severe penalty live, save to `fitness-weights.json`, preview the score of any stored run pair with the current settings |
| **Calibration** | run/pause/resume/cancel buttons on every job row (same calmgr semantics as the CLI) |

Notes: toast notifications confirm actions; failed runs (e.g. original-game
backend while WSA is off) are stored and shown honestly, never hidden.

## API (127.0.0.1 only, stdlib http.server)

```
GET  /api/health                       server + game state
GET  /api/experiments                  validated experiment catalogue
GET  /api/runs                         run history incl. live progress {done,total}
POST /api/runs            {ids, backend, reps?}
POST /api/runs/<id>/stop               kill a running batch (own PIDs only)
GET  /api/runs/<id>/log?tail=N
GET  /api/runs/<id>/series             stored samples per experiment/backend/rep
GET|POST /api/configs                  list / save {name, parameters}
DELETE /api/configs/<name>
GET  /api/configs/<name>/diff?with=<other>
POST /api/configs/<name>/launch        spawns the game with --apply-config
GET  /api/game                         {pid, config, alive}
POST /api/game/stop                    only stops the server's own child
GET  /api/plates | POST /api/plates/<plate>/snapshot  {name}
GET|POST /api/fitness                  current/saved US-016 weights
POST /api/fitness/preview  {experiment_a, backend_a, experiment_b, backend_b}
POST /api/compare          same fields; returns channels + aligned series
GET  /api/jobs             | POST /api/jobs {id, ...calmgr cfg}
POST /api/jobs/<id>/{run,pause,resume,cancel}
```

## Rust side

`cargo run -- --apply-config us024-control/configs/my.json` applies a flat
`{"viscosity": 0.8, ...}` or `{"substrate": {...}}` JSON file at startup
(sliders, toggles, dish diameter, limits, nitrate reserve, plate name).
Invalid files are rejected with an on-screen status message and defaults
are kept. This is the only mechanism — the game never reads calibration
state on its own.

## Files

- `control_server.py` — the server (stdlib only, no deps)
- `configs/*.json` — saved configurations (manual, deliberate artifacts)
- `runs-history.json` — run records ingested across server restarts
- `logs/`, `results/` — per-run logs and framework output
- `fitness-weights.json` — fitness settings shared with US-016/US-015 jobs

Candidates produced by calibration stay in `us020-candidates` and are never
auto-applied; applying a candidate to a running game is always a manual
export → config → launch step.