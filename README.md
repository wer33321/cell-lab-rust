# Cell Lab Rust

An **independent Rust desktop adaptation** inspired by
[Cell Lab](https://www.cell-lab.net/) by Petter Saterskog.
This is not an official port, a decompilation, or a drop-in binary/file replacement.
All source code, procedural graphics, UI wording, starter organisms,
and challenges in this repository are original. No Android code, assets, challenge
data, or verbatim text from the original APK are included or redistributed.

## Play on Windows

Download `cell-lab-rust-windows-x64.zip` from this repository's Releases, extract
it, and run `cell-lab-rust.exe`. No Android subsystem or Rust installation is
needed. The game opens without an extra console window. A graphics driver
supporting OpenGL is required.

To build from source, install stable Rust (1.88 or newer):

```powershell
cargo run --release
```

The native GUI uses eframe/egui. Linux builds require the normal development
libraries for X11/Wayland and OpenGL. Windows is the locally verified platform;
Linux and macOS are not yet verified.

## Gameplay & Features

- **Main Menu**:
  - **Challenges**: 3 guided tutorials + 8 original ecological/engineering challenges
    with progressive cell-type unlocks persisted in `%LOCALAPPDATA%\CellLabRust\profile.json`.
  - **Experiments**: Create standard or **Advanced Plates** (gravity, medium density,
    density gradient, nitrates cycle, light range and rotation, coated nutrients) and
    reopen saved plates from `%LOCALAPPDATA%\CellLabRust\plates\` with cell count and age.
    New plates start empty and frozen on the Substrate tab; Quick Sandbox keeps
    the ready-to-use sunlit, nutrient-rich setup.
    Advanced Plates include cell/food count limits and the petri dish diameter.
    A count limit of **0 means unlimited**. Lowering a limit keeps existing
    organisms/food, but blocks new additions until the count falls below it.
  - **Gene Bank**: Browse 12 built-in starter organisms and save/load your own genomes.
- **Plate Workspace (`SUBSTRATE` / `MICROSCOPE` / `GENOME`)**:
  - **Bright-field Optical Microscope**: 1,200 cells and 2,400 food particles by
    default, with configurable or unlimited counts, quick `Seed 8`, `+ Food`, and
    `Max Food` (fill to the plate's configured food limit on non-challenge plates)
    controls, dynamic illumination field
    tinting and curved, rotating light fields, coated nutrient drops, secretion plumes,
    hatched adhesin junctions, and distinct procedural organelles for all **17 cell types**:
    Phagocyte, Flagellocyte, Photocyte, Devorocyte, Lipocyte, Keratinocyte, Buoyocyte,
    Glueocyte, Virocyte, Nitrocyte, Myocyte, Neurocyte, Senseocyte, Stereocyte,
    Secrocyte, Stemocyte, and Ciliocyte.
  - **5 Interactive Tools**: Cell Synthesizer (`1`), Optical Tweezers drag (`2`),
    Cell Boost (`3`), Cell Removal (`4`), and Cell Diagnostics (`5`) with live signal
    readouts (`S1`–`S4`) and genome copying.
  - **5 Speed / Temperature Presets**: Freeze (with single-step), Slow observe (`0.45x`),
    Observe (`1x`), Incubate (`6x`), and Turbo (`14x`).
- **40-Mode Genome Editor with Live Development Preview**:
  - Deterministic split-screen organism preview styled after the original game's
    genome screen: flat `#202020` field, a solid dark-olive dish ring hugging the
    organism, cells drawn in their genome RGB colour with a half-brightness rim,
    and black nucleus dot, dashed split plane, and heading arrow marks on the
    cells of the currently edited mode only. Scrubbable timeline slider, pan/zoom,
    fit-to-organism control, and live cell/bond counters on the timeline bar.
    The preview starts at the first cell, faces right, and caches development
    checkpoints for responsive seeking. Click a preview cell to select its mode.
  - Per-mode controls: `Make adhesin`, `Prioritize` (starvation protection), `Initial`
    mode, Child 1 & Child 2 `Mode` / `Keep adhesin` / `Mirror` handedness, `Snap values`,
    `Split mass`, `Split ratio`, weighted `Nutrient priority`, `Split angle`, `Child 1/2 angles`,
    RGB membrane color, `Adhesin stiffness` (angular joint springs), `Cytoskeleton`,
    `Adhesin length`, `Max connections`, plus type-specific parameters (flagellum thrust,
    buoyancy density, signal channels `S1`–`S4`, sensory targets, secretions, neuro modes).
  - Click any green parameter label in **Genome** or **Substrate** for an instant
    explanation popup.
  - Angles are displayed counter-clockwise from 0 to 360 degrees; mirrored parents
    reverse their direction. Existing JSON angles keep their screen-coordinate
    convention, so older organisms do not need conversion.
  - Opening a settings panel never rounds, snaps, or clamps saved parameters.
    Display precision and edit snapping are separate from stored precision.
  - New genomes expose M1-M40. Old 20-mode genomes keep their size, valid mode
    references, and mutation targets. An explicit **Expand to 40 modes** button
    extends only the editor genome; existing cells are not rewritten.
- **Substrate Physics**:
  - Contamination, lethal dish edge, point-mutations-only toggle, cell aging, mobile
    food, nitrates cycle, radiation, viscosity, dynamic & static friction, nutrient
    rate / chunk size / lumpiness / lump size / coating, salinity, light amount &
    light range and rotation, gravity, density, and density gradient.
- **Live Simulation Controls**: In Microscope, click **Controls** to open the
  right-hand panel. Expand/collapse **Speed**, **Display and settings**,
  **Substrate**, **Advanced plate settings**, **Cell and division tuning**, and
  **Live actions**. Substrate
  subgroups separate dish rules, illumination, nutrients, and forces/fluid.
  Numeric controls are not capped at the old slider maxima; finite/representable
  physical values are required and normalized fractions still use 0-1.
  Resizing confines existing contents to the new rim without scaling cell sizes.
  Challenge-changing controls remain locked; speed and display controls remain available.
- **Cell and division tuning**: In Microscope **Controls**, expand this group
  for over 50 plate-wide multipliers organized into six collapsible subgroups:
  **Division & growth** (separation force, maturation time, division mass/nitrate
  cost, cytoskeleton upkeep penalty, max/Lipocyte energy storage, starvation
  threshold, thermal drift), **Energy upkeep by cell type** (global upkeep plus
  all 17 cell types individually), **Movement & buoyancy** (Flagellocyte thrust,
  signal steering, and swimming energy; Ciliocyte sweep force, reaction thrust,
  and reach; buoyancy force), **Energy, feeding & predation** (Photocyte energy
  and shading, Phagocyte food yield and reach, Devorocyte attack and absorption,
  Keratinocyte armor, Nitrocyte fixation), **Adhesin, muscles & glue**
  (spring stiffness, break stretch, nutrient sharing, Lipocyte sharing bonus,
  Myocyte contraction and rhythm speed, Glueocyte bond stiffness), and
  **Signals, virus & secretions** (Senseocyte/Stereocyte gain and range, signal
  decay and bond diffusion, Virocyte infection chance/cost/energy, Secrocyte
  toxin damage, lipase strength, secretion cost, plume radius/lifetime, and
  Stemocyte energy and timer).
  Values are multipliers (1x = unchanged, 0x = no effect), limited to 0-1000x
  for numerical safety. The upkeep multiplier covers basal and movement upkeep,
  not toxin damage or secretion costs. Food yield changes energy gained, not
  whether food is consumed; infection probability is capped at 100%.
  Changes apply immediately to all cells on the plate and are saved with it.
  **Reset cell settings to defaults** restores every multiplier to 1x.
  Challenge tuning is locked, and the genome development preview uses default tuning.
- **Custom Speed and Superspeed**: A custom positive multiplier can exceed the
  presets. **Superspeed** runs unthrottled on a background simulation thread,
  bounded by actual CPU/memory performance, not by a per-frame step cap. The
  worker runs at below-normal thread priority so the UI and renderer keep
  responsive frame times even while the simulation saturates a core.
  Simulation advances independently of the display FPS, including at **1 FPS**.
  Pausing, live edits, saving, resetting and challenge checks use the authoritative
  world; the worker stops on pause, leaving a plate, and closing the application.
  Elapsed-time and cell-age counters retain rounding corrections so
  long accelerated runs do not stall when a timestep becomes smaller than the
  clock's floating-point precision. These corrections survive save/load.
- **Settings**: The main-menu Settings button, Dish menu and live panel expose
  display FPS, UI scale, and default guides. They persist in
  `%LOCALAPPDATA%\CellLabRust\settings.json`. Input still redraws immediately,
  even at a low idle display FPS.
- **Gene Bank Management**: Both **Load Genome** and **Save Genome** dialogs expose
  confirmed deletion of your saved organisms. Save lets you choose a new name or
  explicitly replace an existing bank entry. Deleting a bank entry keeps living
  cells and the active editor genome. Built-in starter organisms are read-only.

| Control | Action |
| --- | --- |
| `1`–`5` | Switch tool (Add / Tweezers / Boost / Remove / Diagnostics) |
| Left click / drag | Use active tool in Microscope dish |
| Mouse wheel | Zoom about the pointer (Microscope & Genome Preview) |
| Right / Middle drag | Pan |
| Right double click in Microscope | Recenter without triggering the active tool |
| Double click in Genome Preview | Fit organism to the preview |
| `Space` | Freeze / restore the previous speed |
| `R` | Sterilize dish / Reset challenge |
| `H` | Open/close Field Guide |

Editor changes affect **newly synthesized seeds**; existing cells keep their own
genomes. Use **Cell Diagnostics** to inspect or copy a mutated genome back into
the editor. Android `.genome` / `.substrate` files are **not compatible**; this
project uses its own validated JSON format.

### Physics compatibility

Earlier versions of this project offered a **Legacy v0.3** physics model that
reproduced the then-published engine's trajectories. That model has been retired:
every plate now runs the single, original-inspired dynamics described below, so
the game stays as close to Cell Lab as the evidence allows.

Saving and loading remains compatible. Old saves (formats v1-v5) keep their
organisms, genomes and settings; the retired `physics_model` field and missing
light-state metadata are simply ignored, and the plate simulates with the current
rules. Format v5 saves also keep count limits, dish diameter and cell tuning.
Changing a tuning multiplier intentionally changes trajectories. Older versions
of this game cannot read v5 saves.

### Simulation refinements

- Nutrient chunk size changes particle frequency without changing the configured
  mass supply. Lumps persist across individual emission ticks and save/load.
- Coated nutrients require shell dissolution before ingestion.
- Unequal division preserves the parent's center of mass.
- Daughters begin close to the parent's position and receive opposing,
  mass-weighted separation impulses instead of appearing at their final spacing.
  Contact and bond corrections preserve their mass-weighted center.
- Cells must be older than 0.5 simulated seconds before dividing; each daughter
  starts that maturation period again.
- With Mobile food disabled, ambient gravity, drift and residual velocity do not
  move food; active Ciliocyte pushes still work.
- Nitrocytes only fix substrate nitrates. Like the original game, they gain no
  energy of their own and must be paired with feeders or bonded nutrient sharing.
- Food/cell neighbourhoods cover the full requested sensing or interaction radius,
  including across spatial-grid boundaries.
- Cilia impulses are applied before consumed particles are removed, so they cannot
  accidentally move the wrong particle.
- Light range uses a directional, curved field rather than a linear depth cutoff.
  At full range it is uniform; a zero range is dark. Light rotation advances only
  with simulation time, retains its angle when stopped, and survives save/load.
  Rendering and light-sensitive cells sample the same field.
- Chemical signals use four synchronous substeps per simulation step, with decay
  and bond-diffusion coefficients of 5 per simulated second. Lipocytes block signal
  transport while still sharing nutrients. Signals remain in [-1, 1]; branching
  networks no longer acquire a propagation bias from bond iteration order.
  Existing sensor/neural controls still specify concentration targets: their
  production rate balances the new decay, rather than overwriting concentrations.

Both models share the UI and performance improvements: holding Boost works without
dragging and uses elapsed time rather than rendered-frame count; flat spatial bins
replace per-bucket allocations; empty bond networks skip unnecessary maps; preview
seeking reuses deterministic checkpoints; frozen screens/menus avoid continuous
simulation repaints. Running plates use a background worker independently of UI
refresh rate, and challenge conditions are checked on every simulated step.

## Scope and provenance

The supplied Windows shortcut and installed Android package (`com.saterskog.cell_lab`)
were inspected using the Reverse Engineer Anything (REA 7.0.0) CLI and authorized
ADB runtime observation on Windows Subsystem for Android:

- Windows `.lnk` inspection:
  `ev_984e7cd5c7bc261fd26a0c4c1b7a03dc009558cb6b2e51274daf395fbbd85842`
- APK artifact graph & complete 643-entry container inventory:
  `ev_81fa97eca6e68f239a000dd1d10f2ec3531b2d3176fb356d69bc087a9e48aaf5`,
  `ev_bdebda383423a5fd58548c8f2882b1a1b8c4bff3161013a29175123ab8bf049e`
- Live runtime observation via ADB screenshots and UI tree inspection informed
  the functional specification (screen layout, genome and substrate parameter set,
  tool set, speed modes, and high-level cell-type roles).
- Follow-up REA editor observation:
  `ev_2f774764f61bcf0bad307050bd330a78ca4aa43b6b26c993d30f065a16f31372`.
  Original split-angle help:
  `ev_5870c8d2c82e199f0da521e5269e545e8687841489d6793636612a0a61a5f09d`.
  These establish right-facing initial cells, rear/front daughter ordering, and
  counter-clockwise positive editor angles (reversed when mirrored).
- A fresh mode-selector observation and REA screenshot
  `ev_e45a8fd9c9134af715e20ed3ed2b1ce1313569543498b54e9b8de2776d0a2d84`
  confirmed M21-M40 below the initially visible entries. Forty-mode editing,
  division, previews, and save/load are supported without silently expanding old genomes.
- Focused local JADX inspection identified the light amount/range/rotation mappings
  (`ev_5c09f452b3489df546d2fadeb088defd2f14a40d42192077d0bf687dcc97e4a2`),
  illumination field (`ev_6bcaf66017d1184d670c5f591610c8a180e05d702518103662aa18401ddc472d`),
  rotating source (`ev_f1856cc4da10b32c11e49dce87f7f8ca7415f6d05f7bad9a123ce6e3a1ab16b8`),
  and photosynthesis consumer (`ev_175fbdbdcf5920566c42113183e66caab681f9ce3bb7e086815292bb587a8d13`).
  A reference-sample test checks the independently implemented light field at 39
  combinations of position, range and intensity. These are static-derived numerical
  checks, not measurements of the Android simulation running.
- Original microscope capture
  `ev_fc44338feab2a1f7f3cf454345145a84b1f530ea109855bc4d9220de9a32f5d5`
  corroborated the curved illumination and lavender-to-white appearance. The
  microscope's unlit/outside color was sampled as RGB(217, 217, 255).
- Signal update inspection
  `ev_05bbed1e085eccadd85db58be43c942b9d56df6951ca4eacb6548ac7e9dea9b1`
  initially returned inconsistent decompiled control flow. A focused static
  bytecode read with the installed JADX library confirmed four substeps, signed
  concentration limits, decay/diffusion coefficients, and Lipocyte insulation.
  Closed-form tests check passive decay, two-cell diffusion, branching symmetry,
  finite generator response, and deterministic continuation after save/load.
- Division inspection
  `ev_1d2403b9e33c336847437c805d7a173498e03e950087c4602d96a23a71b8fe93`,
  corroborated by a focused static bytecode read, establishes the strict 0.5-second
  minimum age. Tests cover the boundary and daughter maturation.
- Nitrocyte inspection `ev_7a6583c4312737a1409f89f62fe71d9ad024e74dfa1dd15a45babaf46446194c`
  (`CellWorld.g(double)`) and the cell-type statics
  `ev_4c121e618ac72fa9e219c24b60b10c64ba243800ba169d72bc52ae64a2260696` show the
  original NITROCYTE case only tops up a nutrient value; Photocytes are the only
  type with a light-energy term. A closed-form test checks that a Nitrocyte loses
  exactly its upkeep and gains nothing from light.
- Genome-screen inspection `ev_ceb52bd480defd63460d2033cb908cac65d07770d9a6f893a1b4fe4c2a431103`
  (`n.a(float[])`, the genome preview GL renderer) shows the editor overlays marks only on
  cells whose mode equals the current edit mode (`cell.D == this.w`); pixel sampling of the
  shipped game fixes the preview palette at `#202020` background, `#4C3200` dish ring, and
  `#AA6A9F` default phagocyte fill with a half-brightness rim.

**Fidelity status:** The observed interaction conventions above are implemented and
regression-tested. Numerical equivalence of the original's growth rates, force laws,
programmable signal functions, remaining slider mappings, and temperature multipliers is not yet
established. Signal transport follows the static-derived kinetics, but the current
Steady/Oscillator/Amplifier/Inverter controls are not the original function editor.
The APK also declares a Gamete type, which this build does not yet
implement. The 11 challenges remain original content. No overall "95% accuracy"
claim is made; matching a feature list or passing this project's tests is not proof
of that level of equivalence to the Android game.

**Source boundary:** Local static inspection informed selected numerical
specifications; this is not a formally isolated clean-room process. No decompiled
source, APK assets, `.substrate` / `.genome` level files, graphics, or proprietary
challenge/tutorial text are included in this repository. The Rust implementation,
procedural rendering, documentation, presets, and challenges are independently written.

The original game and its name belong to their respective owner. This project
is unaffiliated. MIT applies only to this repository's original implementation.

## Development and verification

```powershell
cargo fmt --check
cargo test --release --locked
cargo clippy --release --locked --all-targets -- -D warnings
cargo build --release --locked
$p = Start-Process .\target\release\cell-lab-rust.exe -ArgumentList '--smoke-test' -Wait -PassThru -RedirectStandardOutput smoke-out.txt -RedirectStandardError smoke-err.txt
Get-Content smoke-out.txt, smoke-err.txt
if ($p.ExitCode -ne 0) { throw "Simulation smoke failed: $($p.ExitCode)" }
$p = Start-Process .\target\release\cell-lab-rust.exe -ArgumentList '--ui-smoke-test' -Wait -PassThru -RedirectStandardOutput ui-out.txt -RedirectStandardError ui-err.txt
Get-Content ui-out.txt, ui-err.txt
if ($p.ExitCode -ne 0) { throw "UI smoke failed: $($p.ExitCode)" }
cargo run --release --locked --example benchmark
```

The Windows executable uses the GUI subsystem, so PowerShell's `Start-Process
-Wait` is needed to wait for smoke-test exit. For an optional console-subsystem
developer build, use `cargo run --features console -- --smoke-test`; this is not
needed to play.

The simulation smoke test verifies growth to the default population cap after 60 simulated
seconds plus JSON save/load round-trip validation. The native UI smoke test opens a
real window, captures an egui framebuffer, checks dimensions, and exits cleanly.
Set `CELL_LAB_UI_DUMP` to a local output directory to additionally capture the
Microscope, Genome, Substrate, 960x640 editor displaying M40, 1,200-cell dish, rotating light field,
Field guide, menu, live controls with Superspeed at 1 FPS, Settings,
Save Genome, Load Genome, and Advanced Plate dialogs as thirteen PPM
images. Every requested capture must succeed, and write errors fail the check.

The 56 automated Windows tests cover mitosis and daughter modes, priority-weighted nutrient
equilibrium, mirrored handedness, Keratinocyte neighbor shielding, coated-food
lipase dissolution, Stereocyte directional gradients, Ciliocyte tangential sweeping,
Genome Preview development, population and dish-boundary invariants, deterministic
save/load (including legacy type-name aliases and the ignored retired physics key),
invalid save rejection, all 11
challenges within the 8-seed budget, disk save replacement, and sustained challenge
timing with gene unlocks, passive-editor precision, small-window slider bounds,
cursor-anchored zoom, pause/resume speed, frozen new plates, full-radius sensing,
particle identity during cilia impulses, unequal-division mass centering, nutrient
rate/cluster invariants, deterministic cached preview seeking, light-field
samples, rotation, and old saves without light metadata, M40 development/save-load,
and preservation of 20-mode genomes and their mutation bounds, signal kinetics,
Lipocyte insulation, and symmetric signal networks.
They also check per-type upkeep and cell abilities, the Nitrocyte no-energy rule,
adjustable division force/cost,
live-worker edits, tuning validation and save compatibility, and the tuning UI.
Additional regressions reproduce immobile-food gravity and missing split impulses,
exercise configurable/unlimited bounds and save/load after resizing, click deletion
and confirmation in both genome dialogs, verify persistence rollback on errors,
and check background progression, long-run clock/age continuation after save/load,
low-FPS pause/save/load, per-step challenge tracking, persistent display settings,
and Microscope
`Max Food` filling up to finite limits while guarding unlimited plates and challenges.
Earlier releases locked published v0.3 trajectories with byte-level fingerprints;
that Legacy model was retired in v0.6.2 in favor of the single original-inspired
physics, so those fingerprints no longer apply.
The benchmark reports seven-run median step time for sparse, dense, and mixed
populations, plus direct and cached timeline sweeps. Run it without concurrent
builds or GUI tests; timings are machine-dependent and do not measure GPU frame rate.
The Windows release build statically links the C runtime.

## Testing program & persistent knowledge

The original-game-vs-Rust testing system (experiment runner, comparison
tooling, correctness dashboard) lives in `us004-runner/`, `us006-framework/`,
`us007-catalog/`, `us008-registry/`, `us009-compare/`, and `us010-dashboard/`,
with the one-command end-to-end workflow in `us012-e2e/`
(`python us012-e2e/pipeline.py run <experiment-id>` — see
[us012-e2e/WORKFLOW.md](us012-e2e/WORKFLOW.md)).
All reverse-engineering findings, change history, and per-run provenance
(git commit, binary hash, versions) persist in the project knowledge store
`knowledge/` — see [knowledge/INDEX.md](knowledge/INDEX.md) and
[knowledge/DATA-FORMATS.md](knowledge/DATA-FORMATS.md) for the full data
layout, durability guarantees, and session-continuity rules.

