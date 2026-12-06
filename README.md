# Cell Lab Rust

An **independent, clean-room Rust desktop adaptation** inspired by
[Cell Lab](https://www.cell-lab.net/) by Petter Saterskog.
This is not an official port, a decompilation, or a drop-in binary/file replacement.
All source code, procedural graphics, physics math, UI wording, starter organisms,
and challenges in this repository are original. No Android code, assets, challenge
data, or verbatim text from the original APK are included or redistributed.

## Play on Windows

Download `cell-lab-rust-windows-x64.zip` from this repository's Releases, extract
it, and run `cell-lab-rust.exe`. No Android subsystem or Rust installation is
needed. A graphics driver supporting OpenGL is required.

To build from source, install stable Rust (1.88 or newer):

```powershell
cargo run --release
```

The native GUI uses eframe/egui. Linux builds require the normal development
libraries for X11/Wayland and OpenGL. Windows is the locally verified platform;
Linux and macOS are not yet verified.

## Gameplay & Features (v0.3.0)

- **Main Menu**:
  - **Challenges**: 3 guided tutorials + 9 original ecological/engineering challenges
    with progressive cell-type unlocks persisted in `%LOCALAPPDATA%\CellLabRust\profile.json`.
  - **Experiments**: Create standard or **Advanced Plates** (gravity, medium density,
    density gradient, nitrates cycle, light penetration range, coated nutrients) and
    reopen saved plates from `%LOCALAPPDATA%\CellLabRust\plates\` with cell count and age.
  - **Gene Bank**: Browse 12 built-in starter organisms and save/load your own genomes.
- **Plate Workspace (`SUBSTRATE` / `MICROSCOPE` / `GENOME`)**:
  - **Bright-field Optical Microscope**: Up to 1,200 cells, dynamic illumination field
    tinting and light-range depth falloff, coated nutrient drops, secretion plumes,
    hatched adhesin junctions, and distinct procedural organelles for all **17 cell types**:
    Phagocyte, Flagellocyte, Photocyte, Devorocyte, Lipocyte, Keratinocyte, Buoyocyte,
    Glueocyte, Virocyte, Nitrocyte, Myocyte, Neurocyte, Senseocyte, Stereocyte,
    Secrocyte, Stemocyte, and Ciliocyte.
  - **5 Interactive Tools**: Cell Synthesizer (`1`), Optical Tweezers drag (`2`),
    Cell Boost (`3`), Cell Removal (`4`), and Cell Diagnostics (`5`) with live signal
    readouts (`S1`–`S4`) and genome copying.
  - **5 Speed / Temperature Presets**: Freeze (with single-step), Slow observe (`0.45x`),
    Observe (`1x`), Incubate (`6x`), and Turbo (`14x`).
- **Full 20-Mode Genome Editor with Live Development Preview**:
  - Deterministic split-screen organism preview with a scrubbable timeline slider,
    split-mass ring, dashed split plane, heading arrows, and pan/zoom.
  - Per-mode controls: `Make adhesin`, `Prioritize` (starvation protection), `Initial`
    mode, Child 1 & Child 2 `Mode` / `Keep adhesin` / `Mirror` handedness, `Snap values`,
    `Split mass`, `Split ratio`, weighted `Nutrient priority`, `Split angle`, `Child 1/2 angles`,
    RGB membrane color, `Adhesin stiffness` (angular joint springs), `Cytoskeleton`,
    `Adhesin length`, `Max connections`, plus type-specific parameters (flagellum thrust,
    buoyancy density, signal channels `S1`–`S4`, sensory targets, secretions, neuro modes).
  - Click any green parameter label in **Genome** or **Substrate** for an instant
    explanation popup.
- **Full Substrate Physics**:
  - Contamination, lethal dish edge, point-mutations-only toggle, cell aging, mobile
    food, nitrates cycle, radiation, viscosity, dynamic & static friction, nutrient
    rate / chunk size / lumpiness / lump size / coating, salinity, light amount &
    light range, gravity, density, and density gradient.

| Control | Action |
| --- | --- |
| `1`–`5` | Switch tool (Add / Tweezers / Boost / Remove / Diagnostics) |
| Left click / drag | Use active tool in Microscope dish |
| Mouse wheel | Zoom (Microscope & Genome Preview) |
| Right / Middle drag | Pan |
| Double click | Recenter view |
| `Space` | Freeze / Observe |
| `R` | Sterilize dish / Reset challenge |
| `H` | Open/close Field Guide |

Editor changes affect **newly synthesized seeds**; existing cells keep their own
genomes. Use **Cell Diagnostics** to inspect or copy a mutated genome back into
the editor. Android `.genome` / `.substrate` files are **not compatible**; this
project uses its own validated JSON format.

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

**Clean-room boundary:** No Java/DEX bytecode was decompiled into this repository,
and no APK assets, `.substrate` / `.genome` level files, graphics, or proprietary
challenge/tutorial text were copied. All physics equations, procedural rendering,
UI implementation, documentation text, presets, and challenges are original work.

The original game and its name belong to their respective owner. This project
is unaffiliated. MIT applies only to this repository's original implementation.

## Development and verification

```powershell
cargo fmt --check
cargo test --release --locked
cargo clippy --release --locked --all-targets -- -D warnings
cargo build --release --locked
.\target\release\cell-lab-rust.exe --smoke-test
.\target\release\cell-lab-rust.exe --ui-smoke-test
```

The simulation smoke test verifies growth to the population cap after 60 simulated
seconds plus JSON save/load round-trip validation. The native UI smoke test opens a
real window, captures an egui framebuffer, checks dimensions, and exits cleanly.

The 15 automated tests cover mitosis and daughter modes, priority-weighted nutrient
equilibrium, mirrored handedness, Keratinocyte neighbor shielding, coated-food
lipase dissolution, Stereocyte directional gradients, Ciliocyte tangential sweeping,
Genome Preview development, population and dish-boundary invariants, deterministic
save/load (including legacy type-name aliases), invalid save rejection, all 12
challenges within the 8-seed budget, disk save replacement, and sustained challenge
timing with gene unlocks.
The Windows release build statically links the C runtime.

