# Environment Discovery (US-001)

Snapshot of the development environment for the Cell Lab testing system, discovered
2026-12-14. Nothing here was modified; all findings are read-only probes.

## 1. Original game (Cell Lab, Android)

| Item | Path | Notes |
|---|---|---|
| Original APK (user copy) | `C:\Users\lenny\Downloads\cell_lab_103.apk` | 8,471,369 bytes, version 103 |
| APK working copy | `C:\Users\lenny\.rea-tools\cell-lab\cell_lab.apk` | Byte-identical (SHA256 `b9ce9356…d6DB9853` lower) |
| Package identifier | `com.saterskog.cell_lab` | Main activity `com.saterskog.cell_lab/.MainMenuLab` |
| Launch shortcut | `…\Start Menu\Programs\Cell Lab.lnk` | `WsaClient.exe /launch wsa://com.saterskog.cell_lab` |

## 2. Android runtime — WSA (NOT an emulator)

The original runs under **Windows Subsystem for Android**, installed from a
nightly side-load (with Magisk):

- Package: `MicrosoftCorporationII.WindowsSubsystemForAndroid` 2407.40000.4.0
  (MSIX from `C:\Users\lenny\Downloads\WSA_2407.40000.4.0_x64_Release-Nightly-with-magisk-…-NoGApps-NoAmazon\…`)
- Live processes: `vmmemWSA`, `WsaClient`, `WsaService`, `WSACrashUploader`.
- The game is **already installed inside WSA** at
  `/data/app/~~…/com.saterskog.cell_lab-…/base.apk` (confirmed via `pm list packages`).
- ADB connects to WSA over TCP: `adb connect 127.0.0.1:58526` — works, shows
  `device` (use this for screenshot/harness automation of the original).
- Alternative Android runtime present but idle: an **LDPlayer** directory exists at
  `C:\LDPlayer` (empty of exes at top level). Not the active runtime.

## 3. Existing Rust recreation

- Workspace: `c:\Users\lenny\Desktop\Cell lab rust` (git repo, remote
  `wer33321/cell-lab-rust`, main branch, HEAD `ca767b4` = v0.7.2 spin/bond fix).
- `Cargo.toml`: `cell-lab-rust` v0.7.2, edition 2024, rust-version 1.88. 18 Rust
  source files under `src/`. Toolchain: rustc/cargo + fmt/clippy/miri in
  `~\.cargo\bin`.
- Harness entry points already in repo: `--physics-test` (telemetry + PNG),
  `--ui-smoke-test`, `spec_ref.py` parity checker.
- Note: root `progress.txt` is currently deleted in the working tree (not by this
  story); `.ralph/task-US-001-status` exists for the RALPH signal.

## 4. Reverse-engineering tooling

| Tool | Status | Location / Notes |
|---|---|---|
| JADX | Usable | `C:\Users\lenny\.rea-tools\jadx-headless-mcp-0.8.0-all.jar` (run via Java) |
| Decompiled source | Done | `C:\Users\lenny\.rea-tools\cell-lab\decompiled\jadx-source\java\…` (CellWorld.txt etc.) |
| ADB | Usable (not on PATH) | `~\.rea-tools\platform-tools\adb.exe` (used for WSA), also `~\AppData\Local\Android\Sdk\platform-tools\adb.exe` (v1.0.41) |
| Java | Usable | Temurin JDK 25 (`C:\Program Files\Eclipse Adoptium\jdk-25.0.5.10002-hotspot`) |
| Cheat Engine | Usable | `C:\Program Files\Cheat Engine\Cheat Engine.exe` (+ x86_64/SSE4-AVX2 variants) |
| Android SDK | Present | `~\AppData\Local\Android\Sdk` (build-tools, platform-tools, emulator, system-images) |
| Frida | **Not installed** | no frida/frida-server on PATH or pip/npm; WSA has Magisk, so frida-server *could* be sideloaded |
| Ghidra | **Not installed** (only `%LocalAppData%\ghidra` cache dir) | needs install if native analysis wanted |
| Apktool | **Not installed** | smali evidence already extracted manually into `.rea-tools` |
| dnSpy / ILSpy / mono | **Not installed** | N/A — target is Android/Java, not .NET |
| radare2 / x64dbg | **Not installed** | N/A |

## 5. Other assets in `.rea-tools\cell-lab`

Extensive prior RE evidence already gathered: `fidelity-*.evidence.json`,
`fidelity-*.smali/.xml`, `apk-inventory.evidence.json`, class dumps
(`cw-*.json`, `cls-*.json`, `gpv-*.json`), `decompile_all.py`,
`mcp_client.py`, fidelity screenshot campaigns (`fidelity-*/`, `shots/`),
and Rust view captures (`rust-views*/`, `rust-genome.png` …).

## Limitations

- Frida/Ghidra/Apktool absent — use JADX (already yields Java) + smali evidence
  + the WSA adb bridge; install Frida only if runtime hooking is required.
- WSA adb requires `adb connect 127.0.0.1:58526` before every session (port is
  re-assigned per WSA boot).
- PowerShell 5.1 session: no `&&` chaining; cargo stderr surfaces as
  NativeCommandError noise (verify by content, not exit code).