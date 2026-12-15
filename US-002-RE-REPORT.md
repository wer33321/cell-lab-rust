# US-002 — Reverse-Engineering Report: Original Cell Lab

Target: `cell_lab.apk` v103, `com.saterskog.cell_lab`
SHA-256 `b9ce93560704b0153d06637d5d2cb90dfbde3297652a1999798861cdd6db9853` (identical
copy in `Downloads\cell_lab_103.apk` and `.rea-tools\cell-lab\cell_lab.apk`).

Method: REA skill (reverse-engineer-anything) + REA CLI (`npx rea-agents@7.0.0`,
no MCP server registered in this session) with `REA_JADX_MCP_JAR` pointed at the
verified local jadx-headless MCP jar (SHA-256 `4b9a01c2…a2372` matches the
release the tool requires) and `REA_ADB_PATH` pointed at
`.rea-tools\platform-tools\adb.exe`. Static analysis: REA `inspect-android-package`
+ `inspect-android-class` (+ cross-checks against the existing full JADX dump in
`C:\Users\lenny\.rea-tools\cell-lab\decompiled\jadx-source` from US-001).
Dynamic analysis: WSA adb bridge (`adb connect 127.0.0.1:58526`), REA
`capture-adb-screen`, `inspect-adb-device`, `inspect-adb-package`.

Every finding below is tagged **CONFIRMED** (direct REA/decompiler evidence),
**HYPOTHESIS** (inferred from evidence, not directly observed), or **UNKNOWN**.

## 1. Package structure — CONFIRMED

REA `inspect_android_package` evidence (this session's run, saved as
`us002-evidence/us002-package.json`):

- Package `com.saterskog.cell_lab`, versionName/Code 103, minSdk 14, targetSdk 21.
- 282 classes, 642 resources.
- Activities: `MainMenuLab` (launcher), `PlayActivity` (the simulation screen).
- Provider `android.support.v4.content.FileProvider` (save/load genomes).
- Permissions: READ_EXTERNAL_STORAGE, ACCESS_NETWORK_STATE, INTERNET, BILLING.

Architecture classes (decompiled source cross-reference):

- `CellWorld` — the simulation state + update pipeline (114 fields, 52 methods).
- `Cell` — one organism cell (56 fields: `a`–`z` position/velocity doubles `b,c,d`
  pos-x, `e,f` vel-x, etc.; `q` damping state; `x,y,z` booleans incl. static flag;
  `H` = `Link[]` bonds; `I` = `Gene[]` (modes); `D` = active mode index).
- `Food` — float entity: fields `a,b` (pos), `c` (vel?), `d..f` — 6 floats total.
- `Environment` — substrate parameters: 15 double/float fields `a..z` plus flag
  arrays `t:boolean[]` (sliders), `u,v,w,x,y` booleans; serializable (format id 95).
- `Gene` — genome mode: floats a–h, ints i–k, mode type in `s:h`, daughters in
  `t:Gene$a[]`, gene params in float/int arrays `A,v,u,w,x,y,z`.
- `Link` — bond: `a` partner index, `b` active, `c/d` angular rest offsets
  (doubles), `e/f` free-anchor point, `g/h`,`i/j` membrane anchor offsets,
  `k` angular coupling, `l` adhesion length.
- Renderer: `d` (base GLSurfaceView wrapper), `q` (the microscope renderer,
  holds `r:CellWorld`, `s:Environment`).

## 2. Simulation update loop — CONFIRMED

From decompiled `CellWorld` (lines 686–896) and renderer `q` (lines 600–710):

- Per frame the renderer submits two tasks to an executor: `r.b(true, dt)`
  ("update1") then `r.a(dt)` ("update2") — guarded by a sequence counter `X`
  (throws if out of order: "Tried to run update1/update2 too early").
- Both halves scale the frame delta internally: `d2 = 0.02 * d`.
- The normal tick time `C` starts at **0.05** (renderer constructor), passed as
  `dt`; frozen/genome-editor mode (`z==1`) passes **1.0**; fast-forward
  (`z==3`) passes `0.02 * C`-scaled deltas and runs 15 sub-steps per 50 ms block.
- Frame pacing is a **nanoTime sleep to 16,666,666 ns (≈60 fps)** when the frame
  finishes early (`q` lines 701–709) — the sim is wall-clock paced but the
  physics dt is the constant tick-time constant `C`, i.e. quasi-fixed timestep.
- update1 (`b(boolean,double)`, CellWorld:686): advances sim clock
  `M += 0.02*dt`; light phase `O += e.e*0.02*dt` with `P=cos(O)`, `Q=sin(O)`
  (rotating light gradient); then sub-passes `i(d2)`, `k()`, `f(d2)`, `e(d2)`,
  … (grid rebuild `g()`, metabolism, bonds, integration `h()` = step-13 velocity
  integration, geometry `l()`).
- update2 (`a(double)`, CellWorld:887): `g(d2)` (food/environment pass) then
  `b(d2)` (interaction pass) and resets `X=0`.
- Spatial grid: `g()` bins cells into `bd`-wide cells across the dish
  (`(k + pos)/2k * bd + 1`), max 404 per bucket — the broadphase for
  collisions/sensing.

## 3. Simulation state representation — CONFIRMED

- Cells live in `CellWorld.x: Cell[]` with count `z`; food in `A: Food[]`.
- `CellWorld.D/E/K/aQ/au/…` int arrays back the grid; `ba:int[][]` (cell
  indices per bucket), `bb: short[][]` (bucket metadata), `ad..an: float[]` pooled
  scratch arrays.
- Environment (`e:Environment`) holds the substrate sliders: verified mappings
  from US-001 fidelity evidence (`fidelity-environment-defaults.evidence.json`),
  incl. `m` = dynamic friction (0 default, serialized only for format ≥ 9),
  `l` = static friction, `k` = dish radius scale in grid math (`e.k`).
- Serialization: `writeToParcel` + `ObjectOutputStream` with a magic int **95**,
  used for save/load (renderer `q` line 331 writes 95 into the stream).

## 4. Simulation time — CONFIRMED

- Sim time = `CellWorld.M` (double), incremented `0.02 * tickTime` per update1.
- Tick rate is effectively once per rendered frame, sleep-paced to 60 fps.
- Light field rotates with `O` (double angle), consumed as `P/Q` cos/sin cache.

## 5. Observability & mutability during execution — CONFIRMED + HYPOTHESES

Ways to observe/modify state (ordered by practicality here):

1. **ADB screenshots of the running WSA instance** — CONFIRMED working via REA
   `capture_adb_screen` (`us002-evidence/shots/screen.png`, evidence id
   `ev_895269766de8b2e9…`; device identity evidence `ev_e43d0992…`,
   `ev_17daba92…`). The game renders the challenge list; PlayActivity enters the
   microscope view where the sim runs.
2. **Saved-experiment serialization** — CONFIRMED: ObjectStream format id 95
   (cells/food/environment/genes as Java-serialized blobs); files reachable via
   FileProvider + READ_EXTERNAL_STORAGE. Decoding those blobs yields full
   simulation state snapshots — the cleanest state-inspection channel without
   root.
3. **Frida (Magisk present in this WSA build)** — HYPOTHESIS: the WSA package is
   a Magisk-nightly side-load, so a frida-server module could attach and read
   `CellWorld.x/z/M` directly. Not installed; requires sideloading.
4. **run-as / root dumpsys** — UNKNOWN: `ro.debuggable=0` on this image
   (CONFIRMED via inspect-adb-device), so `run-as` is likely unavailable for a
   release-signed package.

Field-level dynamic reads (exact value dumps of `x[]`, `A[]`, `e.*` from a live
instance) remain UNKNOWN with current tooling — that would need Frida (route 3).

### 3a. Energy and chemical concentrations — CONFIRMED (static)

- **Mass/energy** per cell is the double `Cell.w`; the moment of inertia is
  `d5 = 0.7 * w * d * d` and metabolic upkeep runs against `w` directly
  (observed throughout the step-13/integration code in `CellWorld.h`).
- **Chemical signaling** is stored as per-cell float arrays: `Cell.J` (primary
  signal buffer, indexed by the mode's channel), plus `U/V/W` float[] and
  `A: u[]` (per-mode sensed-value arrays — the `u` class holds one sensed
  float per channel). The S1–S4 channel semantics used by the Rust port derive
  from these arrays plus the transporter code in `CellWorld` (see US-004
  fidelity evidence `neural-integration`/`transport` files in `.rea-tools`).
- **Nutrient concentration** in the dish is the `Food[]` pool (`CellWorld.A`,
  count `z`); there is no separate diffusing chemical field — sensing reads
  nearby food directly (CONFIRMED by the grid broadphase in `g()` and the
  sensing loops in step `c(double)`).

## 6. Evidence ledger

| Finding | Evidence | Confidence |
|---|---|---|
| Package/manifest/classes | REA `inspect_android_package` (`us002-package.json`, this session) | observed |
| Cell/CellWorld/Link/Food/Environment/Gene field inventories | REA `inspect_android_class` (`us002-cell-class.json`, `us002-Environment-class.json`, `us002-Food-class.json`, `us002-Gene-class.json`, `us002-Link-class.json`, CellWorld cached evidence `ev_28fbd48202f4…`/summary `ev_032cf457873e…`) | observed |
| Update loop order + guards | decompiled `CellWorld.b(boolean,double)` L686–745, `a(double)` L887–896; renderer `q` L600–655 | observed (static) |
| 60 fps pacing | decompiled `q` L701–709 (`16666666` ns nanoTime sleep) | observed (static) |
| Tick time 0.05 / editor 1.0 | `q` L97 (`C=0.05f`), L626 (`z==1 ? 1.0 : C`) | observed (static) |
| Light rotation `O/P/Q` | `CellWorld.b` L692–695 | observed (static) |
| Save format id 95 | `q` L331 + Environment serialization code | observed (static) |
| Game live in WSA, Android 13 / SDK 33 build TQ3A.230901.001 | REA capture/package/device evidence ids above; screenshot shows Challenge list UI | observed (runtime) |
| Frida attachability | Magisk in WSA image name | hypothesis |
| run-as availability | `ro.debuggable=0` | hypothesis (probably unavailable) |

## 7. Artifacts produced this session (us002-evidence/)

- `us002-package.json` — REA package declaration evidence.
- `us002-cell-class.json`, `us002-Environment-class.json`, `us002-Food-class.json`,
  `us002-Gene-class.json`, `us002-Link-class.json` — REA class inventories.
- `us002-cellworld-class.txt` — CellWorld inventory delivery + retained evidence IDs.
- `us002-entity-summary.txt` — flattened entity field/method lists.
- `shots/screen.png` — live WSA frame captured by REA (evidence `ev_895269766de8…`).