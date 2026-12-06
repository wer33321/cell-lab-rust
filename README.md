# Cell Lab Rust

An **independent, playable Rust desktop adaptation** inspired by
[Cell Lab](https://www.cell-lab.net/) by Petter Saterskog.
This is not an official port, a decompilation, or a feature-complete replacement.
All implementation and graphics in this repository are original.
No Android code, assets, challenge text, or save files are redistributed.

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

## Gameplay

- Animated circular petri dish with up to 1,000 cells, collision resolution,
  food particles, cell division, energy consumption, starvation, and aging.
- Genome editor with **20 modes** and all **16 cell types** named on the
  original game's public page: Photocyte, Phagocyte, Flagellocyte, Devorocyte,
  Keratinocyte, Lipocyte, Buoyocyte, Glueocyte, Virocyte, Nitrocyte,
  Stereocyte, Senseocyte, Myocyte, Neurocyte, Secrocyte, and Stemocyte. Each
  type's behavior is this project's own simplified interpretation; the in-game
  guide explains each one.
- Program two daughter modes, split angles, movement, division energy, and
  adhesion. Bonded cells share energy and influence one another's movement.
- Eight starter genomes and eight original challenges (sunlight, darkness,
  swimming partnership, food chain, glue, contagion, specialists, night farm).
  Challenges fix the environment, allow eight starting seeds, and require
  targets to be sustained for ten simulated seconds. The food-chain and
  contagion challenges start with resident populations.
- Sandbox environment editor: light, nutrients, viscosity, and mutation.
- Pause, single-step, 1x–16x speed, zoom, pan, cell inspection, genome copying,
  removal, and JSON save/load.

Choose the **Sun** preset, seed a few cells, and watch them multiply.
Choose **Swim** to build a bonded colony of photocytes and flagellocytes.
Open **How to play** for the complete guide.

| Control | Action |
| --- | --- |
| Left click | Seed, inspect, or remove using the selected tool |
| Mouse wheel | Zoom |
| Right drag | Pan |
| Space | Pause/resume |
| R | Reset the current dish/challenge |
| H | Open/close the guide |

Editor changes affect **new seeds only**; existing cells retain their own
genomes. Use the inspector to copy an existing genome, including mutations.
Challenges can be retried with Reset. Saving stores the editor genome and full
simulation state, not challenge progress. Loading returns to sandbox and pauses.
The default Windows save location is
`%LOCALAPPDATA%\CellLabRust\sandbox.experiment.json`; the save panel accepts an
absolute path. Invalid files are rejected before replacing the current dish.

## Scope and provenance

The supplied Windows shortcut was inspected with the Reverse Engineer Anything
skill's REA 7.0.0 CLI (evidence ID
`ev_984e7cd5c7bc261fd26a0c4c1b7a03dc009558cb6b2e51274daf395fbbd85842`).
It identifies WSA's launcher for
`com.saterskog.cell_lab`. The Android application launched, but ADB inspection
was blocked by device authorization and interactive Computer Use was
unavailable in the unattended session. **No gameplay runtime capture or APK
decompilation is claimed.**

Gameplay inspiration comes from the author's public description at
https://www.cell-lab.net/. That description lists 16 cell types, 45 challenges,
and considerably more parameters than this independent adaptation implements.
The physics, parameters, cell-type behaviors, challenges, UI, and JSON format
here are original design choices, not recovered algorithms. Only the publicly
listed cell-type names are shared with the original; its 45 challenges and
exact mechanics are not reproduced. Android `.genome` /
`.substrate` files are **not compatible**.

The original game and its name belong to their respective owner. This project
is unaffiliated. MIT applies only to this repository's original implementation.

## Development and verification

```powershell
cargo fmt --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo build --release --locked
.\target\release\cell-lab-rust.exe --smoke-test
.\target\release\cell-lab-rust.exe --ui-smoke-test
```

The simulation smoke test checks growth after 60 simulated seconds and JSON
save/load. The native UI smoke test opens a real window, requests an egui
framebuffer capture, checks its dimensions, reports the rendered frame, and
exits. It requires a desktop session; it is not a full manual gameplay test.

The eleven automated tests cover cell division and daughter modes, starvation,
feeding, devorocyte resistance, glueocyte/virocyte/stemocyte/buoyocyte/
stereocyte/nitrocyte/secrocyte behavior, population/boundary limits,
deterministic save/load (including legacy type names), invalid saves,
completion of all eight challenges with the actual eight-seed limit, disk save
replacement, and sustained challenge timing.
The Windows build statically links the C runtime.

