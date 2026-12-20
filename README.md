# Aether

Open-source (`MIT OR Apache-2.0`), single-binary GPU tuning, curve editing, hardware telemetry, and game-only HUD overlay utility for **Windows 11** and **Linux**, written in **Rust + Iced**.

## Capabilities

- **Zero DLL injection & anti-cheat friendly:** Frametime/FPS telemetry uses Windows ETW (`aether-telemetry-etw`) on Windows and a minimal Vulkan implicit layer (`aether-telemetry-linux-vk`) on Linux. Overlays render through click-through native surfaces (`DirectComposition` / `wlr-layer-shell` + X11).
- **Single-process architecture:** Zero bundled external tray apps (no RTSS, Afterburner, or HWiNFO). Optional CPU/motherboard sensors talk to an externally installed signed `PawnIO.sys` via IOCTL, with graceful Windows PDH fallback.
- **Hardware safety by construction:** Type-level clamped tuning values, two-phase `pending_oc.lock` overclock watchdog, guaranteed `restore_auto_fans()` on exit/signals/panic, read-only NVAPI V-F curve probe guardrails, and fan hysteresis + slew-rate limiting.
- **Allowlist-first Smart App Filter:** Suppresses browsers, Electron/WebView2 apps, IDEs, Discord, and media players by default while discovering Steam, Epic, GOG, Xbox, Lutris, and Heroic game libraries.
- **Domain-agnostic `aether-ui-kit`:** Six solid matte themes, seamless collapsible shell, custom rounded controls, modal dialogs, and pointer-based drag-and-drop row reordering.
- **Headless CLI (`aether-cli`):** Hardware inspection, telemetry sampling, clamped tuning apply, fan restoration, and watchdog soak testing.

## Quick Verification

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -p aether-cli -- info --mock
cargo run -p aether-cli -- soak --mock
```

## Documentation

- User guides: [`docs/user/`](docs/user/)
- Architecture & constitution: [`AGENTS.md`](AGENTS.md) and [`PLAN.md`](PLAN.md)
- Internal engineering notes: `docs/internal/`

## License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
