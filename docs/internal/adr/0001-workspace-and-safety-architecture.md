# ADR 0001 — Workspace DAG & Hardware Safety Architecture

- **Status:** Accepted
- **Date:** 2026-12-21

## Context

Aether replaces MSI Afterburner + RTSS with a single open-source (`MIT OR Apache-2.0`) Rust + Iced binary across Windows 11 and Linux, without DLL injection or vulnerable kernel drivers.

## Decision

1. **Strict Workspace DAG:**
   - `aether-core` (`#![forbid(unsafe_code)]`, `serde` + `thiserror` only)
   - `aether-hal-trait` (`#![forbid(unsafe_code)]`, `aether-core` only)
   - `aether-hal-*` (isolated `unsafe` vendor FFI)
   - `aether-telemetry-*` (isolated `unsafe` OS frametime capture into `rtrb`)
   - `aether-engine` (`#![forbid(unsafe_code)]`, polling thread, watchdog, fan controller, app filter, profiles, updater)
   - `aether-overlay-*` (isolated `unsafe` native click-through HUD threads)
   - `aether-ui-kit` (`#![forbid(unsafe_code)]`, `iced` only, zero Aether domain logic)
   - `apps/aether-cli` and `apps/aether-desktop` (`#![forbid(unsafe_code)]`)

2. **Six Hardware Safety Invariants:** Enforced via clamped newtypes, two-phase `pending_oc.lock` with `sync_all()`, guaranteed `restore_auto_fans()` on `Drop`/signals/panic, read-only NVAPI V-F probe bounds, fan hysteresis + slew limiting, and zero panics across FFI.

3. **Zero GPL/AGPL Taint:** Enforced via `deny.toml` license allowlist. PawnIO is treated strictly as an optional external device accessed over IOCTL.
