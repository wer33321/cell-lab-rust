# Brainstorming Sweep — What the Variable Catalog Missed (US-004)

Systematic re-sweep of every adjustable/observable surface in the original app
against the catalog, using the decompiled sources as the map. Findings are
tagged by what changes because of them.

## Missed surface 1: Simulation speed ("temperature") menu — REAL MISS, wired in

`temp_button_id` (microscope top bar) opens the speed dialog
(PlayActivity `a(int)` L679–706, temp handler L1170–1229): modes **low temp
(H=0) / normal (H=1) / high temp (H=2)**, plus **slow (H=3)** in the extended
mode (`x` flag). H persists via the `modeSpinner` bundle key and changes the
tick rate delivered to the renderer (`q`: `z==1 ? 1.0 : this.C` path).
This is THE control for experiment throughput — 3x+ faster runs than real
time. Runner support added: `--speed low|normal|high|slow`.

## Missed surface 2: Per-cell inspector (INFO tool) — REAL MISS for AC 4/7

Microscope + tool `info` + tap on a cell renders a **per-entity readout**
(p.txt `a(CellWorld, int)` L227–345):

- age (`cell.o`), mass (`cell.w*10`), diameter (`cell.d*1000`),
  nitrate (`cell.p*100`), toxins (`cell.X`), injury (`100*cell.Y`, only when ≠0),
  lift (`cell.q`, only when ≠0),
- **signal channels S1–S4** (`cell.U[i]`, clamped ±1, shown when advanced-info
  setting `j.a(act,2)` is on),
- production rates per channel (`cell.V[i]` /h),
- active mode (M# from `cell.D+1`, color from `cell.J[0..2]`), type name
  (`b().s`), mirrored flag (`cell.y`), user/challenge tag (`cell.E`).

This is the only **entity-level** structured read channel in the app. The
readout lands in TextViews `scope` overlay nodes → parseable from
uiautomator dumps. Runner support added: `inspect_cell X Y` command.

## Missed surface 3: Microscope entity tools — REAL MISS for AC 4

`tool_button_id` (L1236–1327) opens the tool dialog. Live-verified item
labels (dialog order = tool index): **Cell synthesizer** (cells the tool index
`cell` = 0 — spawns a NEW cell at the tapped spot on empty substrate, subject
to the plate budget), **Optical tweezers** (`move` = 1), **Cell boost**
(`add` = 2 — charges energy of an existing tapped cell, does NOT spawn),
**Cell removal** (`remove` = 3), **Cell diagnostics** (`info` = 4).
Runner support added: `--tool cell|move|add|remove|info` and deterministic
`--inspect X Y` (synthesizer placement → pixel relocation → diagnostics tap).
Note the naming trap discovered live: the "add" icon boosts, it never spawns —
spawn placement goes through the synthesizer tool.

## Missed surface 4: Rust-only variable with no original slider

`Max age (h)` (plate.rs, 1..48) has **no original counterpart** — the original
gates aging with the `cell_aging` checkbox only (hard-coded lifespan). Documented
as Rust-only; the runner cannot set it in the original and never pretends to.

## Missed surface 5: Genome-pool checkboxes on the substrate screen

`GenePoolView.d.a` checkboxes (o.txt L84–86) are wired to the same
onCheckedChanged handler — they toggle which organism modes are present in
the dish context (semantics partially traced; marked UNKNOWN for the exact
per-checkbox mapping, documented rather than guessed).

## Missed surface 6: Reset/sterilize flow

`reset_button_id` + `ask_sterilize_sample` pref re-seeds the plate in place
(PlayActivity L1064+). The runner's force-stop+relaunch covers reproducibility;
documented that in-place reset exists but is dialog-driven and less
deterministic than relaunch.

## Missed surface 7: App preferences (not writable without root)

`log_stats`, `ask_sterilize_sample`, `ask_discard_sample`, `music` — all
SharedPreferences; listed for completeness, all fall under the documented
"cannot write prefs" limitation.

## Confirmed-complete parts of the original catalog

- 17 sliders + 5 checkboxes: registration block (o.txt L48–74, L88–121) matches
  the catalog exactly; no extra SeekBars exist.
- Intent extras: `name`, `old`, `experimentOnChallenge`, `challenge`,
  `maxCells`, `maxFoods`, `radius`, `preloadedCW` — only the last three are
  sandbox parameters; `preloadedCW` requires a Parcelable extra (out of scope
  for `am start`, documented).
- PlayActivity speed H, tools, temp — covered above.

## Edge cases found while wiring the inspector in (live testing)

- **Hit radius is tiny.** Cell touch hit-test (CellWorld `a(double,double)`)
  accepts a touch only within the cell radius AND `< 0.009` world units²
  (~0.095 units). Blind taps near a drifting cell miss easily; inspect is
  therefore spawn-then-locate, not blind.
- **Gesture classification.** The info/diagnostics path only fires from
  `onSingleTapUp` (view `r`): the tap must be classified as a single tap, so
  down+up with no movement at one spot.
- **Drift between tool switches.** Tool dialogs take ~2 s; spawned cells swim
  away in that window at high sim speed. Runner inspects BEFORE applying
  `--speed`, and relocates the cell from a screenshot between steps.
- **Encoding.** adb output decoded with the Windows locale (cp1252) mojibakes
  the uiautomator XML (`…` → `â€¦`), which made the "Select cell…" placeholder
  look like new text. Bridge now forces UTF-8; placeholder is filtered.
- **WSA focus loss.** Long idle can background the app window (home app
  placeholder on top); `select_tool` now retries once with a back-key press,
  and the runner relaunches per experiment.

## Forward requirement (registered, NOT implemented): cell-variable write path

A future algorithm step must adjust **per-cell** variables automatically
(energy, genes, mode, signal channels). Current interface is read-only at
cell level: the diagnostics readout exposes ~12 fields, but there is no
targeted write path without root (WSA has no root here; contamination +
point mutations gives stochastic variation only). Candidate routes to
evaluate later: selection-based breeding loops (read → select → propagate),
entity tools for coarse manipulation (boost/removal), or root/Frida memory
writes. Deliberately out of scope for US-004 per the product owner.

## Action taken

- Runner gains `--speed` and `--tool` flags plus `inspect_cell` (below).
- Edge-case fix: checkboxes are applied BEFORE any scrolling in
  `apply_settings` (the vars-test run exposed mobile_food scrolling off-screen).
- This doc records what was missed and why each item matters; the catalog in
  VARIABLES.md now cross-references it.