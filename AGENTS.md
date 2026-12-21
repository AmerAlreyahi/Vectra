# AGENTS.md — Engineering Constitution & Agent Operating Manual for Aether

This document is the single source of truth for all AI coding agents (Antigravity, Claude Code, Codex, and subagents) and human contributors working on **Aether**. **Read this entire file before creating, modifying, or deleting any file in the repository.**

---

## 1. Project Identity & Non-Negotiable Boundaries

* **Product Name:** **Aether** — an open-source (`MIT OR Apache-2.0`), single-binary, cross-platform (**Windows 11 + Linux**) GPU tuning, curve editor, hardware telemetry, and game-only HUD overlay utility built in **Rust + Iced**.
* **Zero External Tray Apps:** Never bundle, require, or automate RTSS, MSI Afterburner, HWiNFO, or any external background GUI process.
* **Zero Windows DLL Injection:** Never write or propose DirectX/Vulkan hooking DLLs on Windows. Windows frametime/FPS telemetry MUST use ETW (`aether-telemetry-etw` / Intel PresentMon), overlays MUST use a click-through DirectComposition window (`aether-overlay-win`), and FPS capping MUST use native GPU driver APIs (NVAPI DRS / AMD ADLX).
* **Zero Vulnerable Kernel Drivers:** Never bundle, reference, or load `WinRing0`, `RTCore64.sys`, or arbitrary physical-memory/I/O-port drivers. On Windows, CPU/motherboard sensors communicate strictly via `DeviceIoControl` IOCTLs to an externally installed, signed `PawnIO.sys` driver (never statically link GPL code), with graceful fallback to Windows PDH when absent. On Linux, use `sysfs`/`hwmon` and dynamically loaded `libnvidia-ml.so`.
* **License Hygiene:** Keep all direct Cargo dependencies compatible with `MIT OR Apache-2.0`. Never copy code from GPL or AGPL repositories into any crate in this workspace. Preserve upstream MIT notices (LACT, PresentMon, ADLX) in `THIRD_PARTY_NOTICES.md`.

---

## 2. Mandatory Agent Skills, Tooling & Cost-Optimization Protocol

Before writing production code in a fresh clone or new session, the orchestrator agent MUST verify and install the following developer skills and token-efficiency tools.

### 2.1 Required Agent Skills
1. **Graphify (`Graphify-Labs/graphify`, Apache-2.0)** — Local deterministic tree-sitter AST + docs knowledge graph.
   * **Install:** `pip install graphify` (or `uv tool install graphify`) then run `graphify antigravity install` (or `graphify install --project` for project-scoped config).
   * **Mandatory Usage Rule:** Before running broad `grep` or reading multiple files to understand architecture, callers, or impact, run/query Graphify (`query_graph`, `affected`, `shortest_path`, `get_node`, `god_nodes`) against `graphify-out/graph.json`. Refresh the graph after major structural refactors. Never commit `graphify-out/` to Git.
2. **Ponytail (`DietrichGebert/ponytail`, MIT)** — Senior-engineer code-discipline skill focused on the *smallest complete change* (cuts boilerplate and token waste).
   * **Install:** Install the Ponytail skill into the agent's skill directory from `https://github.com/DietrichGebert/ponytail`.
   * **Mandatory Usage Rules:**
     * Check existing workspace crates, `aether-ui-kit`, and Rust `std` before introducing new helpers or dependencies.
     * Map all callers, tests, and config consumers (using Graphify first) before editing any public trait or struct.
     * Run `/ponytail-review` before concluding non-trivial PRs.
     * **Hard Guardrails:** NEVER write `// ponytail:` comments in source code, and NEVER sacrifice strict crate boundaries, `#![forbid(unsafe_code)]`, or hardware safety invariants in the name of brevity.
3. **Rust & Iced Ecosystem Skills (Recommended):**
   * Install/enable Rust diagnostics (`rust-analyzer` MCP or `cargo check --message-format=short`), `cargo-nextest` (faster parallel test runs), `cargo-deny` (automated license & advisory checks), and `sccache` + `lld` (Windows) / `mold` (Linux) to cut incremental compile times and agent wait costs.

### 2.2 Pro Prompt-Engineering & Token-Efficiency Discipline
* **Plan Before Edit:** For any change touching `>= 2` files or any hardware/UI state boundary, write a concise 3–6 step plan in `docs/internal/active-plan.md` (or task checklist) before modifying code.
* **Targeted Reads Only:** Never dump entire 800-line files into context when a Graphify query or a 60-line slice suffices. Never re-read unchanged files in the same session.
* **Fast Inner Loop:** Run `cargo check -p <target-crate> --tests` during iterative edits; reserve full `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace` for the final verification gate.
* **Zero Hallucinated APIs:** Never guess `iced`, `windows-rs`, `nvapi-sys`, or `amd-adlx` method signatures or feature flags. Inspect `Cargo.lock`, crate docs, or installed source before coding.
* **Parallel Read-Only Subagents:** Delegate independent multi-crate research, HAL vendor spec checks, or test-failure triage to parallel read-only subagents; keep all file writes and final integration serialized in the orchestrator.
* **Fail-Fast & Root-Cause Fix:** Never paper over compiler or clippy errors with `#[allow(...)]`, `.unwrap()`, or dummy stubs unless explicitly scoped to a `MockGpuBackend` test fixture.

---

## 3. Repository Layout & `docs/internal/` Policy

Maintain a strict separation between public user documentation and internal engineering data:

```text
aether/
├── AGENTS.md                        # This constitution (keep updated as architecture evolves)
├── PLAN.md                          # Phased roadmap, architecture, and packaging spec
├── Cargo.toml                       # Workspace manifest + strict workspace clippy lints
├── .gitignore                       # Rust, Graphify, IDE, OS, signing keys, local telemetry logs
├── LICENSE-MIT
├── LICENSE-APACHE
├── THIRD_PARTY_NOTICES.md           # Upstream MIT/Apache attributions (LACT, PresentMon, ADLX)
├── .github/
│   └── workflows/
│       ├── ci.yml                   # fmt, clippy, cargo-deny, unit tests (Windows + Linux)
│       └── release.yml              # Signed Windows (.exe, .msi, .zip, WinGet), Linux (.deb, .rpm, .AppImage), latest.json, optional MSIX
├── docs/
│   ├── user/                        # Public end-user guides, safety FAQ, PawnIO install guide
│   └── internal/                    # INTERNAL ENGINEERING DATA ONLY
│       ├── adr/                     # Architecture Decision Records (0001-*.md)
│       ├── ui-prototype/            # Locked v9 HTML reference (gpu-commander-ui-prototype.html)
│       ├── hardware/                # NVAPI query-interface IDs, ADLX tables, PawnIO IOCTL specs, Linux sysfs maps
│       ├── benchmarks/              # Overhead measurements (CPU %, RAM MB, frametime jitter)
│       └── scratch/                 # Agent working plans & diagnostics (gitignored except README)
├── packaging/
│   ├── windows/                     # NSIS (.exe), WiX (.msi), WinGet manifest template, optional MSIX AppxManifest
│   └── linux/                       # .desktop, metainfo.xml, systemd unit, AppImage/deb/rpm/AUR PKGBUILD configs
├── crates/
│   ├── aether-core/                 # Pure domain types, clamped newtypes, TOML schema, errors (NO unsafe)
│   ├── aether-hal-trait/            # Safe traits: GpuBackend, SensorBackend, FpsLimiterBackend, MockGpuBackend (NO unsafe)
│   ├── aether-hal-win-nvidia/       # Windows: nvapi-sys + V-F curve probe + NVAPI DRS FPS cap
│   ├── aether-hal-win-amd/          # Windows: amd-adlx FFI + FRTC / Radeon Chill
│   ├── aether-hal-win-intel/        # Windows: Intel IGCL + Level Zero Sysman fallback
│   ├── aether-hal-win-sensors/      # Windows: PawnIO direct IOCTLs + Windows PDH fallback
│   ├── aether-hal-linux/            # Linux: sysfs/hwmon (AMD/Intel/CPU) + nvml-wrapper (NVIDIA)
│   ├── aether-telemetry-etw/        # Windows: In-process PresentMon ETW frametime ring buffer
│   ├── aether-telemetry-linux-vk/   # Linux: Minimal cdylib Vulkan implicit layer + shm writer
│   ├── aether-engine/               # Core: polling, fan hysteresis, OC watchdog, smart app filter, profiles, updater (NO unsafe)
│   ├── aether-overlay-win/          # Windows: DirectComposition + Direct2D click-through HUD
│   ├── aether-overlay-linux/        # Linux: wlr-layer-shell (Wayland) + X11 click-through HUD
│   └── aether-ui-kit/               # Reusable matte Iced design system & widgets (NO unsafe; zero Aether domain logic)
└── apps/
    ├── aether-cli/                  # Headless CLI for hardware verification, diagnostics & soak testing
    └── aether-desktop/              # Iced GUI + system tray + `--daemon` mode (NO unsafe)
```

---

## 4. Strict Workspace Dependency DAG

Never violate dependency directions. Circular dependencies or leaking OS/FFI types into `aether-core`, `aether-engine`, `aether-ui-kit`, or `aether-desktop` are hard build failures.

| Crate | `unsafe` Allowed? | Allowed Dependencies | Responsibility |
| :--- | :--- | :--- | :--- |
| `aether-core` | **FORBIDDEN** (`#![forbid(unsafe_code)]`) | `serde`, `thiserror` only | Pure domain types, clamped newtypes, TOML profile/OSD schema, error enums. Zero OS imports. |
| `aether-hal-trait` | **FORBIDDEN** | `aether-core` | Safe hardware traits (`GpuBackend`, `SensorBackend`, `FpsLimiterBackend`) + `MockGpuBackend`. |
| `aether-hal-*` | Yes (isolated) | `aether-core`, `aether-hal-trait`, vendor FFI | Safe wrappers over NVAPI, ADLX, IGCL, NVML, `sysfs`, PawnIO IOCTLs. |
| `aether-telemetry-*` | Yes (isolated) | `aether-core`, `rtrb`, OS APIs | Lock-free frametime/FPS capture into SPSC ring buffers. |
| `aether-engine` | **FORBIDDEN** | `aether-core`, `aether-hal-trait`, `crossbeam-channel`, `arc-swap`, `rtrb`, `toml` | Hardware polling thread, fan PID/hysteresis, OC crash watchdog, smart app filter, profiles, auto-updater client. |
| `aether-overlay-*` | Yes (isolated) | `aether-core`, `arc-swap`, `rtrb`, OS graphics | Lightweight click-through HUD thread, decoupled from Iced. |
| `aether-ui-kit` | **FORBIDDEN** | `iced` only | Reusable design tokens (6 matte themes), seamless shell, rounded cards, custom dropdowns, rounded switches, rounded color pills, KPI cards, modal overlay, drag-reorderable list/chip container. Zero Aether business logic so it can be shared across sibling Iced apps. |
| `aether-desktop` | **FORBIDDEN** | `aether-core`, `aether-engine`, `aether-ui-kit`, `iced` | Pure Elm-architecture UI + system tray + `--daemon` IPC client. Never imports `aether-hal-*` or raw `windows`/`nix` hardware APIs. |

---

## 5. Six Mandatory Hardware Safety Invariants

1. **Type-Level Clamping:** Never pass raw `i32`/`u32` clock, voltage, power, or fan values into a HAL backend. Validate and clamp against driver-reported hardware limits inside `aether-core` constructors.
2. **Two-Phase Overclock Watchdog:**
   * Before invoking `GpuBackend::apply_tuning()` or `apply_vf_curve()`, `aether-engine` MUST write `pending_oc.lock` and call `File::sync_all()`.
   * Clear `pending_oc.lock` only after **10 consecutive seconds** of healthy telemetry polling without a GPU TDR reset.
   * On startup, if `pending_oc.lock` exists, **never auto-apply saved overclocks** — emit `EngineEvent::WatchdogTripped`, stay at stock settings, and alert the user.
3. **Guaranteed Auto-Fan Restoration:**
   * Every `GpuBackend` MUST implement `restore_auto_fans()`.
   * `aether-engine` MUST call `restore_auto_fans()` in `Drop` AND register OS exit/crash hooks (`SetConsoleCtrlHandler`, `WM_QUERYENDSESSION`, `SIGTERM`, and `std::panic::set_hook`).
4. **Undocumented NVAPI V-F Curve Guardrails:**
   * Probe V-F curve reads read-only at startup. Verify `NvAPI_Status == NVAPI_OK` and physical sanity bounds (`500_000..=1_400_000` uV, `100_000..=4_500_000` kHz) before enabling V-F writes. On any mismatch, disable only V-F curve editing and fall back cleanly to public clock offsets.
5. **Fan Curve Hysteresis & Slew Limiting:**
   * Apply configurable temperature deadband (default `±2.5 °C`) and slew-rate limit (default `5%/s`) in `aether-engine` so fans never oscillate audibly.
6. **Zero Panics Across FFI:**
   * Every `unsafe` FFI wrapper MUST translate errors to `Result<T, HalError>` and include a `// SAFETY:` comment explaining exact pointer, alignment, and lifetime invariants.

---

## 6. Concurrency & Hot-Path Performance Rules

* **Dedicated OS Threads for Hardware, ETW & Overlay:** Never invoke NVAPI, ADLX, NVML, DirectComposition, or ETW `ProcessTrace` from Tokio tasks or Iced `Task` futures. Pin hardware polling, ETW consumption, and overlay rendering to dedicated `std::thread::Builder` OS threads.
* **Lock-Free Telemetry Bus:** Publish snapshots via `arc_swap::ArcSwap<TelemetrySnapshot>` and frametime intervals via `rtrb`. Never share a `Mutex` between the hardware/ETW hot path and the Iced UI thread.
* **Zero-Allocation Hot Path:** Do not allocate `String` or `Vec` per frame inside `aether-telemetry-*` or `aether-overlay-*` render loops; reuse pre-allocated scratch buffers.
* **Tray-First Lifecycle:** Closing the Iced window tears down the Iced GPU surface while keeping `aether-engine` and `aether-overlay-*` running in the system tray at `< 0.5%` CPU.

---

## 7. Smart App Filter Rules (`aether-engine::app_filter`)

* **Allowlist-First Default:** The overlay MUST remain hidden on non-game GPU-accelerated apps (browsers, Electron, WebView2, IDEs, Discord, media players).
* **Mandatory Built-In Denylist:** Always suppress `chrome.exe`, `msedge.exe`, `firefox.exe`, `brave.exe`, `code.exe`, `discord.exe`, `spotify.exe`, `vlc.exe`, `obs64.exe`, `explorer.exe`, and Electron/WebView2 child processes unless explicitly overridden by the user.
* **Auto-Discovered Game Libraries:** Scan Steam (`libraryfolders.vdf`), Epic manifests, GOG, Xbox, and Linux Lutris/Heroic paths on startup to seed the game allowlist.
* **Per-App Rules:** Each program entry stores executable icon/name, category, `OverlayState` (`Active` / `Excluded` / custom preset), optional `GpuProfileId`, and optional driver FPS cap.

---

## 8. Locked v9 Iced UI/UX Specification (`aether-desktop` + `aether-ui-kit`)

The reference design is locked in `docs/internal/ui-prototype/gpu-commander-ui-prototype.html` (v9). Implement it faithfully without inventing unrequested chrome:

* **Visual Language:** Solid matte surfaces (**zero glassmorphism**), seamless topbar + collapsible left sidebar with **no harsh divider lines**, soft rounded inset main canvas (`14px` top-left corner curve), harmonic equal-height card grids, tabular monospace numerals for all live telemetry, **always rounded corners** on swatches/pills/switches/dropdowns (never square native widgets).
* **Topbar:** App mark + `Aether` + version badge + single detected GPU chip (never show a multi-GPU switcher unless `gpus.len() > 1`), and live `OSD active` status pill on the left; native frameless caption controls (Minimize, Maximize/Restore, Close) on the right. *(Owner decisions 2026-12-21: removed the topbar search bar and topbar theme toggle — use Settings › Themes & Appearance instead; keep `Report issue` solely in the sidebar footer to avoid duplicate chrome.)*
* **Sidebar (5 Primary Views + Bottom Utility):**
  1. **Tune:** 4 equal-height live KPI cards (Core Clock, Memory Clock, Voltage, Temperature + Board Power/Fan) + equal-height `User Profiles` card (Slots 1–5, Lock toggle, `2D/3D Auto-switch`) + unified tuning console (`Clocks & Voltage`, `Power & Thermal Limits` with rounded `Link limits` switch and `Prioritize Power/Temp`, `Fan & Framerate Limit` + `Apply active profile at startup`).
  2. **Curves:** `V/F Curve` and `Fan Curve` tabs, 3 interaction modes (`Undervolt Assist`, `Freehand Draw`, `Node Drag`), curated recommended presets, and an interactive shortcut tips bar (`Drag`, `Shift + Drag`, `Ctrl + Drag`, `Scroll`, `Double-click`).
  3. **OSD & Sensors (Unified Page):**
     * Clean atmospheric `Dark Scene` / `Bright Scene` Live Preview (**no Split view, no corner squares**), custom `Pos` dropdown + drag positioning, and a 1-click **OSD Theme** pill strip (`Aether`, `Classic RTSS`, `Monochrome`, `Tactical`, `Amber Pro`) directly below the preview.
     * Categorized collapsible **Hardware Sensors by Device** tree (`GPU 0`, `VRAM`, `CPU`, `Performance`, `System`) with master category toggles and `+ Add sensors` modal exposing the extended hardware sensor library (14+ deep NVAPI/PresentMon/PawnIO/OS metrics).
     * 3-tab right inspector: `Sensor` (custom rounded dropdowns, rounded color pills, graph/bar/text mode, tray & alert thresholds), `OSD Rows` (**true drag-and-drop** reordering for both group cards and metric chips via custom Iced pointer-drag widget in `aether-ui-kit`, with keyboard/arrow accessibility fallback), and `Overlay Style` (typography, scale, opacity, background, alignment).
  4. **Programs:** Icon-first list with exclusion `−` badges, filter tabs (`All GPU apps`, `OSD active`, `Excluded`), custom category dropdown, `Auto-exclude non-games` toggle, and `+ Add executable`.
  5. **Settings:** Grouped left sub-nav (`System`, `Hardware`, `Overlay & Capture`, `Console`, `Application`) covering pro settings (`Close to tray`, `DirectComposition`, `Auto-hide OSD in screenshots`, `Diagnostic log level`, `Factory Reset`), **6 curated console themes**, **Updates** tab (live new-release card with download progress + Auto-Update preferences, gated behind `#[cfg(not(feature = "ms_store"))]`), and a redesigned **About Aether** page.
  * **Bottom Sidebar:** `Report issue` (modal trigger — no `Help and guides` clutter) + `Collapse`.

---

## 9. `.gitignore`, Auto-Updates & GitHub Actions CI/CD Rules

* **`.gitignore` Mandatory Entries:** `/target/`, `**/*.rs.bk`, `graphify-out/`, `docs/internal/scratch/*` (except `!README.md`), `*.pdb`, `*.pfx`, `*.cer`, `*.key`, `.env*`, `pending_oc.lock`, `*.log`, `.DS_Store`, `Thumbs.db`.
* **Auto-Updater Architecture (`aether-engine::updater`):**
  * Poll GitHub Releases `latest.json` (containing semantic version, release notes, per-target download URLs, and SHA-256 checksums + Ed25519 signature).
  * Verify SHA-256 and signature before launching the silent installer (`.exe` `/S` or `.msi` `/passive`) or notifying the user on Linux package-managed installs (`.deb`/`.rpm`/AUR show package-manager update command instead of overwriting system files; `.AppImage` supports in-place swap).
  * **Microsoft Store Gate:** Compile out all self-update UI and network download code when `--features ms_store` is enabled (`#[cfg(not(feature = "ms_store"))]`).
* **Packaging Matrix (`.github/workflows/release.yml`):**
  * **Windows (v1 Primary):** Signed NSIS `.exe` installer, WiX `.msi` installer (enterprise/GPO), Portable `.zip`, and automated `WinGet` PR via `vedantmgoyal9/winget-releaser`.
  * **Linux (v1 Primary):** `.deb` (`cargo-deb`), `.rpm` (`cargo-generate-rpm`), `.AppImage` (universal portable), and `.tar.gz` + AUR `PKGBUILD` update. (Do NOT ship Flatpak/Snap as primary due to `/sys/class/drm` and daemon IPC sandbox friction.)
  * **Windows MSIX (Phase 2 Optional):** Separate `ms_store` feature-flagged job producing `.msix` with `runFullTrust`, self-updater disabled, and graceful PawnIO-absent monitoring fallback.

---

## 10. Mandatory Verification Gate Before Completing Any Task

Before marking any milestone, task, or PR complete, agents MUST run and pass all checks without silencing warnings:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Final PR self-audit checklist:
- [ ] Zero `unsafe` introduced in `aether-core`, `aether-hal-trait`, `aether-engine`, `aether-ui-kit`, or `aether-desktop`.
- [ ] Every new `unsafe` block in `aether-hal-*`, `aether-telemetry-*`, or `aether-overlay-*` has a concrete `// SAFETY:` comment.
- [ ] New engine logic (watchdog, fan hysteresis, app filter, profile serialization, updater manifest parsing) has deterministic unit tests against `MockGpuBackend`.
- [ ] Zero `// ponytail:` comments or dead debug `println!` statements remain in source files.
- [ ] No hardcoded Windows-only paths or `#[cfg]` leaks inside cross-platform crates.
- [ ] `docs/internal/` updated if any ADR, hardware probe ID, or UI token changed.

### Mandatory Post-Change VM Stress Test & Adversarial Critic Gate *(Owner decision 2026-12-21)*
- [ ] **Windows VM Stress Test:** After UI or engine changes, deploy the release binary to the Windows VM (`test@192.168.197.141`, never touching the main host `C:\`), run CLI smoke checks, render and capture all 5 views (`tune`, `curves`, `osd`, `programs`, `settings`), and run a **>= 15-second live soak** recording CPU %, Working Set RAM (MB), Handle count, and GDI/USER object count (zero crashes, zero leaks, release `C:\oc\LOCK\owner.txt`).
- [ ] **Adversarial Critic Gate:** Before declaring any milestone or UI overhaul complete, invoke `sdlc-breaker` on the fresh VM screenshots, stress-test metrics, and git diff. Report its blunt score and remaining defects without sugarcoating.
- [ ] **Auto-Fix Discovered Defects Without Waiting *(Owner decision 2026-12-21)*:** Whenever an audit, critic (`sdlc-breaker`, `sdlc-designer`, `sdlc-reviewer`), or VM stress test surfaces concrete defects, fix them immediately in the same work cycle rather than stopping to ask the owner whether to fix them. Pause only for irreversible or outward-facing actions (publishing releases, breaking frozen contracts, or touching production/host).
