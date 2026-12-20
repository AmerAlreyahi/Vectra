# Aether Safety FAQ

## Does Aether inject DLLs into games?
No. On Windows, frametimes and FPS are collected via Windows Event Tracing (ETW) and overlays render through a click-through DirectComposition window. FPS limits use native GPU driver APIs (NVAPI DRS / AMD ADLX).

## Does Aether install vulnerable kernel drivers like WinRing0?
No. Aether never bundles or loads `WinRing0` or `RTCore64.sys`. On Windows, optional CPU/motherboard telemetry communicates with an externally installed signed `PawnIO.sys` driver via IOCTLs and falls back gracefully to Windows PDH when absent.

## What happens if an overclock crashes my GPU?
Before applying any clock, power, or V-F curve change, Aether flushes `pending_oc.lock` to disk. It is cleared only after 10 consecutive seconds of healthy telemetry with no TDR reset. If Aether restarts and finds `pending_oc.lock`, it stays at stock clocks and alerts you instead of re-applying the unstable profile.

## Are fans guaranteed to return to automatic control?
Yes. Exiting Aether, pressing `Ctrl+C`, receiving `SIGTERM`, or even an unexpected panic triggers `restore_auto_fans()`.
