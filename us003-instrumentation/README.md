# US-003 — Instrumentation Interface for the Original Cell Lab

Interface: [celllab_bridge.py](celllab_bridge.py) (Python, stdlib-only) driving
the original game running in WSA over adb. All channel claims are CONFIRMED
against the decompiled APK (US-002 evidence) or verified live this session.

## 1. Launch & connect (repeatable)

```
python celllab_bridge.py connect                                  # adb connect 127.0.0.1:58526
python celllab_bridge.py start --cells 200 --food 500 --radius 1.0
```

`start` launches the shipped Quick-Sandbox contract (decompiled `f.txt`
L200–L216 → `PlayActivity` reads `maxCells:int`, `maxFoods:int`,
`radius:double` extras — CONFIRMED at PlayActivity L276–278). This is a
product feature, not an injection: no behaviour beyond the UI's own options.

## 2. Structured state (direct, no screenshots)

`uiautomator dump` exposes the game's **live sample-info text**, which the
app itself refreshes every tick through its CellWorld callback
(PlayActivity `a(CellWorld)`, ~L925–955):

```
python celllab_bridge.py state
# {'age_h': 0.0, 'cells': 20, 'food_mass': 0.0}
python celllab_bridge.py observe --interval 3 --count 60 --csv series.json
```

Fields readable today: substrate age (h), cell count, food mass. Live
verification: seeding 20 cells moved `cells` 0 → 20 and stayed consistent
over 6 samples (`observe-loop.json`).

The app's **built-in CSV telemetry** (decompiled PlayActivity L145–169 and
`a(CellWorld)`) writes `<external files>/statsN.csv` with header
`time, food mass, number of cell splits, number of cell deaths, r0g0b0 … r2g2b2`
(27 generation×colour buckets) when the shipped `log_stats` setting is enabled
in Settings. It lives in app-private external storage which this WSA image
does not expose to the host (see §5), so reading it requires on-device means;
it remains the intended high-rate channel if storage access is ever enabled.

## 3. Control / progression

- `python celllab_bridge.py tap X Y` — coordinates come from the structured
  dump itself ([ui_nodes.py](ui_nodes.py) lists every labelled node's centre),
  so controls are addressable by semantics, not pixel guessing. Verified:
  toggling "Contaminate with random cells" seeded the dish.
- `python celllab_bridge.py key KEYCODE` — back/pause navigation.
- `python celllab_bridge.py stop` — force-stop the app.
- The substrate screen's sliders (viscosity, friction, nutrient rate,
  salinity, light amount/range — all visible in the dump as labelled nodes)
  are settable through `tap` on their track positions.

## 4. Time-series collection

`observe` appends `{t_wall, age_h, cells, food_mass}` samples to JSON —
repeatedly over time, aligned to wall clock (AC 5). Entity consistency (AC 7):
the UI channels expose aggregates only; per-cell identity is not externally
visible (§5). The CSV logger's `r<g>b<gen>` columns give stable per-generation
counters as the finer-grained identity channel, if readable.

## 5. Inaccessible variables — reasons (AC 8)

| Variable / capability | Status | Reason |
|---|---|---|
| Per-cell pos/vel/mass/signals (`Cell.x[]` internals) | not accessible | no runtime injection path: `su` absent (Magisk not active in this image, verified by probing `/system/bin`, `/system/xbin`, `/sbin`), `ro.debuggable=0`, `run-as` refused ("package not debuggable"), Frida not installed |
| `/data/data/...` internal files (substrate `.substrate` saves, prefs incl. `log_stats`) | not readable/writable | shell user denied; `adb backup` requires an interactive on-device confirmation dialog |
| App-external `statsN.csv` | not host-readable | WSA exposes no SMB/file share for this image's Android data layout; external-files dir invisible from `/storage/emulated/0` |
| `adb backup` full state extraction | blocked in automation | confirmation happens graphically inside WSA; possible via UI taps but fragile |
| Memory reads / live value dumps | unknown future | would need Frida server sideloaded through Magisk (hypothesis from image name; unverified) |

## 6. Non-interference & overhead (AC 9, 10)

- The bridge uses only shipped interfaces: adb, `am start` extras, `input`,
  `uiautomator dump`, `screencap`. It patches nothing and injects no code;
  simulation behaviour is unchanged except where a human-equivalent UI action
  is performed on purpose (taps on visible controls).
- Measured overhead: `uiautomator dump` round trip **≈2.19 s** per read
  (measured, 10 samples), which pauses nothing in the app (it runs in a
  separate instrumentation process; the dump reads the view hierarchy, not
  the sim thread). Sampling interval ≥ 3 s is recommended; for high-rate
  needs the built-in CSV logger is the zero-host-overhead path.
- Screenshot fallback (`poll`) costs ≈2 s/frame and is explicitly the
  *indirect* channel — kept only as a UI-verification aid.

## Verification log (this session)

1. `connect` → OK; `devices` lists `127.0.0.1:58526`.
2. `start --cells 200 --food 500 --radius 1.0` → PlayActivity resumed
   (dumpsys `topResumedActivity` confirmed earlier via adb).
3. Substrate screen dump parsed; live aggregates extracted.
4. `tap` on "Contaminate with random cells" → `cells: 0 → 20`, stable over
   6 consecutive samples (`observe-loop.json`).
```