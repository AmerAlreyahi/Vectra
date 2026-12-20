# Optional PawnIO Setup Guide (Windows)

Aether works out of the box on Windows using standard GPU APIs and Windows PDH for basic CPU telemetry.

If you want deeper CPU package temperatures, individual core sensors, or motherboard VRM readings without vulnerable legacy drivers, you may optionally install the signed [PawnIO](https://github.com/namazso/PawnIO) driver separately.

- Aether never bundles, embeds, or silently installs PawnIO.
- When PawnIO is detected, Aether communicates strictly via `DeviceIoControl` IOCTLs.
- When PawnIO is absent (including Microsoft Store MSIX builds), Aether falls back cleanly to Windows PDH with zero errors.
