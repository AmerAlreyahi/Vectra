# PLAN.md — Aether Master Architecture, UI, Packaging & Build Roadmap

## 1. Product Vision & Hard Constraints

**Aether** is an open-source (`MIT OR Apache-2.0`), single-binary replacement for **MSI Afterburner + RivaTuner Statistics Server (RTSS)** built in **Rust + Iced**, targeting **Windows 11** first and **Linux** second.

### Non-Negotiable Constraints
- **Strictly 1 running application:** Zero bundled external tray apps (no RTSS, no Afterburner, no HWiNFO). On Windows, CPU/motherboard sensors optionally talk to an externally installed, signed `PawnIO.sys` driver via IOCTL (falling back to Windows PDH when absent); on Linux, `sysfs`/`hwmon` requires zero extra drivers.
- **Anti-cheat safe by design:** Zero DLL injection into Windows game processes. In-game frametimes use Windows ETW (Intel PresentMon), overlays render via a click-through DirectComposition window, and FPS capping uses native GPU driver APIs (NVAPI DRS / AMD ADLX).
- **Zero hardware-acceleration overlay spam:** Default **allowlist-first** game detection with auto-discovered game libraries (Steam, Epic, GOG, Xbox, Lutris/Heroic) and a built-in denylist for browsers, Electron/WebView2 apps, IDEs, Discord, and media players.
- **Permissive open-source release:** Dual-licensed `MIT OR Apache-2.0` with zero GPL/AGPL code linked into the binary.

---

## 2. Proven Open-Source Building Blocks & License Matrix

| Subsystem | Open-Source Reference / Dependency | License | Integration Strategy |
| :--- | :--- | :--- | :--- |
| **Linux GPU Tuning & NVIDIA V-F Reference** | [LACT (`ilya-zlobintsev/LACT`)](https://github.com/ilya-zlobintsev/LACT) | MIT | Reuse architecture patterns and MIT-compatible Rust logic for Linux AMD/Intel `sysfs` control, NVIDIA tuning, and V-F curve undervolting (with attribution in `THIRD_PARTY_NOTICES.md`). |
| **Windows Frametimes, 1% Lows & Latency** | [Intel PresentMon (`GameTechDev/PresentMon`)](https://github.com/gametechdev/presentmon) | MIT | Embed the MIT-licensed `PresentData` ETW consumer via a thin `cxx` bridge (zero external service) or dynamically load `PresentMonAPI2.dll`. |
| **Windows AMD GPU Control & FPS Cap** | [AMD ADLX (`GPUOpen-LibrariesAndSDKs/ADLX`)](https://github.com/GPUOpen-LibrariesAndSDKs/ADLX) (`amd-adlx`) | MIT | Direct Rust FFI binding to ADLX C vtables for clocks, power, fans, telemetry, and FRTC/Radeon Chill. |
| **Windows NVIDIA GPU Control & FPS Cap** | `nvapi-sys` (`arcnmx/nvapi-rs`) + dynamic `nvapi_QueryInterface` | MIT | Public NVAPI for clocks/power/fans/DRS Max Frame Rate; driver-version-guarded undocumented calls for V-F curve editing. |
| **Linux NVIDIA GPU Control** | `nvml-wrapper` / `nvml-wrapper-sys` | MIT / Apache-2.0 | Runtime dynamic loading of `libnvidia-ml.so` so binaries run cleanly on non-NVIDIA Linux machines. |
| **Windows CPU & Motherboard Sensors** | [PawnIO (`namazso/PawnIO`)](https://github.com/namazso/PawnIO) | GPL-2.0 (driver) / LGPL-2.1 (modules) | **Never statically link.** Communicate strictly via Windows `DeviceIoControl` IOCTLs to an installed `PawnIO.sys` device, with graceful Windows PDH fallback. |
| **Desktop GUI & Shared Design System** | `iced` (Rust) + `aether-ui-kit` | MIT | Pure Elm-architecture UI crate with zero `unsafe` code and zero direct hardware imports. |
| **Windows Overlay & OS APIs** | `windows` (`windows-rs`) | MIT / Apache-2.0 | DirectComposition + Direct2D transparent click-through overlay + Win32 process/tray hooks. |
| **Linux Overlay & Vulkan Frametimes** | `smithay-client-toolkit` (`wlr-layer-shell`) + tiny Rust Vulkan implicit layer (`.so`) | MIT / Apache-2.0 | `wlr-layer-shell` overlay on KDE/Hyprland/Sway (X11 `XShape` fallback); minimal Rust Vulkan layer for Proton/DXVK/Vulkan frametimes & FPS cap. |

---

## 3. Repository Architecture & Shared `aether-ui-kit` Strategy

### 3.1 Workspace & `docs/internal/` Layout
- **`docs/user/`**: Public guides, safety FAQ, PawnIO optional install guide, troubleshooting.
- **`docs/internal/`**: All non-public engineering records — ADRs (`docs/internal/adr/`), locked v9 HTML prototype (`docs/internal/ui-prototype/gpu-commander-ui-prototype.html`), vendor hardware tables (`docs/internal/hardware/`), performance overhead benchmarks (`docs/internal/benchmarks/`), and gitignored agent working scratchpads (`docs/internal/scratch/`).
- **`crates/`**: Strictly layered DAG (`aether-core` → `aether-hal-trait` → `aether-hal-*` / `aether-telemetry-*` / `aether-overlay-*` → `aether-engine` → `aether-ui-kit` → `apps/aether-desktop`).

### 3.2 Extracting Shared Iced Components (`aether-ui-kit`)
Because the visual shell and matte component language match your other Rust desktop apps (such as **CA Catalog Orchestrator** and future Iced builds for **OpenCircle** / **Lucidra**), keep **`crates/aether-ui-kit`** 100% free of GPU or Aether domain types:
- **What goes in `aether-ui-kit`:** Theme token palette (6 matte themes: Obsidian Dark, Graphite, Midnight Blue, Nord Slate, Paper Light, Warm Stone), seamless collapsible sidebar + rounded inset canvas shell, custom rounded dropdown (`PickList` replacement with rounded menu surface), rounded toggle switch, rounded color swatch pill, equal-height KPI card, grouped Settings sub-nav layout, modal dialog wrapper (used by Report Issue, Add Sensors, and confirmations), and the custom pointer-based drag-and-drop reorder container.
- **How to share it cleanly:** Start as a workspace member (`crates/aether-ui-kit`) during M1–M3 so iteration is instant. Once its public API stabilizes after M3, extract it to a dedicated Git repo (e.g., `amer-iced-kit`) pinned by Git tag in `Cargo.toml` across Aether and your other Iced apps. Never copy-paste widget files across repos once extracted.

---

## 4. Backend Engine, Threading & Safety Model

Run **five isolated OS threads** communicating via lock-free channels and atomic snapshots:
1. **Hardware Control & Sensor Thread (`std::thread`)**: Exclusively owns `GpuBackend` and `SensorBackend` handles, polls at configurable interval (default `500 ms`), runs fan-curve hysteresis (`±2.5 °C`) & slew limiter (`5%/s`), and publishes immutable `Arc<TelemetrySnapshot>` into `arc_swap::ArcSwap`.
2. **Frametime Capture Thread (`std::thread`, elevated priority)**: Consumes PresentMon ETW events (Windows) or Vulkan layer shared memory (Linux) into a zero-alloc `rtrb` SPSC ring buffer.
3. **Foreground Process & Smart App Filter Thread**: Tracks foreground executables (`SetWinEventHook` on Windows; Wayland/X11/procfs on Linux) and applies Allowlist-First + Non-Game Denylist rules to switch per-game OC profiles, FPS caps, and OSD visibility.
4. **Overlay Renderer Thread (`aether-overlay-win` / `aether-overlay-linux`)**: Renders the click-through HUD from `ArcSwap<TelemetrySnapshot>` + `rtrb` at 2–30 Hz, completely decoupled from Iced.
5. **Main UI Thread (`apps/aether-desktop`)**: Renders the Iced window only when opened from the system tray; dispatches `EngineCmd` over a bounded `crossbeam_channel`.

All six hardware safety invariants defined in `AGENTS.md` §5 (type-level clamping, two-phase `pending_oc.lock` watchdog, guaranteed `restore_auto_fans()` on `Drop`/signals/panic, read-only NVAPI V-F probe guard, fan hysteresis/slew limiting, and zero panics across FFI) are mandatory.

---

## 5. Locked v9 UI/UX Implementation Plan (Iced)

The finalized v9 prototype (`docs/internal/ui-prototype/gpu-commander-ui-prototype.html`) defines every view, spacing rule, and interaction:
- **Shell:** Seamless matte topbar + collapsible sidebar (no hard border lines), soft rounded inset canvas, single detected GPU chip (multi-GPU selector hidden unless `gpus.len() > 1`), clean search bar (no `Ctrl K`), `OSD active` pill, Theme toggle, `Report issue` modal button.
- **Tune:** 4 equal-height live KPI cards, equal-height `User Profiles` (Slots 1–5, Lock, `2D/3D Auto-switch`) paired with unified tuning console (`Clocks & Voltage`, `Power & Thermal Limits` with rounded `Link limits` + `Prioritize Power/Temp`, `Fan & Framerate Limit` + startup apply).
- **Curves:** Custom `iced::widget::canvas::Program` supporting V/F and Fan curves, 3 edit modes (`Undervolt Assist`, `Freehand Draw`, `Node Drag`), curated presets, and the shortcut tips bar (`Drag`, `Shift + Drag`, `Ctrl + Drag`, `Scroll`, `Double-click`).
- **OSD & Sensors (Unified):**
  - Clean `Dark Scene` / `Bright Scene` live preview + `Pos` custom dropdown + drag placement + 1-click **OSD Theme** pill strip (`Aether`, `Classic RTSS`, `Monochrome`, `Tactical`, `Amber Pro`).
  - Collapsible **Hardware Sensors by Device** tree (`GPU 0`, `VRAM`, `CPU`, `Performance`, `System`) with master category toggles + `+ Add sensors` modal for 14+ extended sensors.
  - 3-tab right inspector (`Sensor`, `OSD Rows`, `Overlay Style`). For **drag-and-drop in `OSD Rows`**, implement a focused custom Iced `Widget` in `aether-ui-kit` using `mouse::Event::ButtonPressed` / `CursorMoved` / `ButtonReleased` with a ghost overlay and insertion-slot highlight, plus keyboard/arrow reorder support for accessibility.
- **Programs:** Icon-first list with `−` exclusion badges, filter tabs (`All GPU apps`, `OSD active`, `Excluded`), category dropdown, `Auto-exclude non-games`, `+ Add executable`.
- **Settings:** Grouped left sub-nav (`System`, `Hardware`, `Overlay & Capture`, `Console`, `Application`), 6 console themes, **Updates** tab (live new-release widget + auto-update preferences, gated by `#[cfg(not(feature = "ms_store"))]`), pro toggles (`Close to tray`, `DirectComposition`, `Auto-hide OSD in screenshots`, `Diagnostic log level`, `Factory Reset`), and redesigned **About Aether** page.

---

## 6. Packaging, Distribution & Smooth Auto-Update Strategy

### 6.1 Recommended Distribution Matrix
| Platform | Format | Tier | Rationale |
| :--- | :--- | :--- | :--- |
| **Windows** | **NSIS `.exe`** | **v1 Primary** | Standard consumer installer; supports silent updates (`/S`), Task Scheduler auto-start, and optional PawnIO prompt. |
| **Windows** | **WiX `.msi`** | **v1 Primary** | Enterprise / clean uninstall / GPO-friendly installer. |
| **Windows** | **Portable `.zip`** | **v1 Primary** | Zero-install single-folder drop for power users and testers. |
| **Windows** | **`WinGet` manifest** | **v1 Primary** | Automated PR on every GitHub tag via `winget-releaser` (`winget install Aether`). |
| **Linux** | **`.deb`** (`cargo-deb`) | **v1 Primary** | Native Debian/Ubuntu/Pop!_OS package with `systemd` daemon unit & `.desktop` file. |
| **Linux** | **`.rpm`** (`cargo-generate-rpm`) | **v1 Primary** | Native Fedora/Bazzite/RHEL package. |
| **Linux** | **`.AppImage`** | **v1 Primary** | Universal single-file portable Linux binary (replaces raw `.img`, which is for disk flashing). |
| **Linux** | **AUR `PKGBUILD`** | **v1 Primary** | Essential for Arch / CachyOS / SteamOS Linux gamers. |
| **Windows** | **MSIX (Microsoft Store)** | **Phase 2 (`ms_store` feature)** | Requires `runFullTrust`, compiling out the self-updater (`#[cfg(not(feature = "ms_store"))]`), and decoupling kernel driver installs (PawnIO must be installed separately). Keeping it Phase 2 prevents Store policy friction from blocking v1. |

### 6.2 Smooth Auto-Update Flow (GitHub Actions + Releases)
1. Tag push (`vX.Y.Z`) triggers `.github/workflows/release.yml` on `windows-latest` and `ubuntu-24.04`.
2. Builds release binaries with LTO + strip, packages `.exe`, `.msi`, `.zip`, `.deb`, `.rpm`, `.AppImage`, computes SHA-256 checksums, signs Windows binaries (when signing cert secrets are present), and generates a signed `latest.json` manifest attached to the GitHub Release.
3. `aether-engine::updater` checks `latest.json` on startup (and on-demand in `Settings > Updates`), verifies SHA-256 + Ed25519 signature, streams progress to the Updates widget, and either executes a silent update (Windows `.exe`/`.msi`, Linux `.AppImage`) or shows the exact package-manager upgrade command (`.deb`/`.rpm`/AUR/WinGet).

---

## 7. Phased Build Roadmap

| Milestone | Scope | Verification Gate |
| :--- | :--- | :--- |
| **M0 · Bootstrap, Tooling & CI/CD** | Initialize Cargo workspace, `docs/internal/`, `.gitignore`, `LICENSE-*`, `THIRD_PARTY_NOTICES.md`, install `graphify` + `ponytail`, create `ci.yml` + `release.yml` skeletons, copy v9 prototype into `docs/internal/ui-prototype/`. | `cargo check --workspace` passes on Windows & Linux CI; Graphify graph builds cleanly. |
| **M1 · Core Model, Traits & Primary GPU HAL** | `aether-core` (clamped types, TOML profiles, OSD schema), `aether-hal-trait` + `MockGpuBackend`, Windows NVIDIA HAL (`aether-hal-win-nvidia`), `aether-cli`. | Live sensor read, clock/power/fan apply, verified `restore_auto_fans()` on `Ctrl+C` and simulated panic. |
| **M2 · Engine, Watchdog & Smart App Filter** | Dedicated hardware thread, `ArcSwap` telemetry bus, fan hysteresis/slew controller, two-phase `pending_oc.lock` watchdog, Steam/Epic/GOG scanner + non-game denylist. | Deterministic unit test suite against `MockGpuBackend`; simulated crash trips safe boot rollback. |
| **M3 · `aether-ui-kit` + Locked v9 Iced UI + Windows MVP** | Build `aether-ui-kit` (6 themes, seamless shell, custom dropdowns/switches/pills, drag-reorder widget), wire all 5 views + Report Issue modal + tray lifecycle, integrate `aether-telemetry-etw` + `aether-overlay-win` + NVAPI DRS FPS cap. | Daily-driver replacement on Windows 11 across DX12/Vulkan & anti-cheat games with zero Chrome/Discord/VS Code overlay spam. |
| **M4 · V-F Curve, PawnIO & Multi-Vendor Windows** | Undocumented NVAPI V-F curve probe & editor, AMD ADLX + Intel IGCL HALs, PawnIO IOCTL CPU/mobo sensors with PDH fallback. | Verified stable undervolt curve on NVIDIA + multi-vendor sensor readback with zero Defender warnings. |
| **M5 · Linux Port, Auto-Updater & Public v1.0 Release** | `aether-hal-linux` (`sysfs`/`hwmon` + `nvml-wrapper`), `--daemon` Unix socket mode, `aether-overlay-linux` (`wlr-layer-shell`/X11), `aether-telemetry-linux-vk`, `aether-engine::updater` (`latest.json`), full `.exe`/`.msi`/`.zip`/WinGet + `.deb`/`.rpm`/`.AppImage`/AUR release pipeline. | Green CI/CD release tag publishing all verified v1 packages + working end-to-end auto-update test. |
| **M6 · Optional Microsoft Store MSIX Edition** | Add `--features ms_store` build target (`#[cfg(not(feature = "ms_store"))]`), `AppxManifest.xml` (`runFullTrust`), Store-compliant PawnIO-absent monitoring fallback, and MS Store submission pipeline. | Passes Windows App Certification Kit (WACK) without Store policy rejections. |
