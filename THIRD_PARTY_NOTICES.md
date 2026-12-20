# Third-Party Notices

Aether is dual-licensed under `MIT OR Apache-2.0`. This file records upstream open-source references and design/protocol attributions. No GPL or AGPL code is linked into any crate in this workspace.

## Referenced Upstream Projects (Permissive Licenses)

| Project | License | Role in Aether |
| :--- | :--- | :--- |
| [LACT](https://github.com/ilya-zlobintsev/LACT) | MIT | Architecture reference for Linux `sysfs`/`hwmon` GPU tuning, NVIDIA control, and V-F curve handling. |
| [Intel PresentMon](https://github.com/GameTechDev/PresentMon) | MIT | Reference for Windows ETW frametime/FPS telemetry without DLL injection. |
| [AMD ADLX](https://github.com/GPUOpen-LibrariesAndSDKs/ADLX) | MIT | Reference for Windows AMD GPU control, telemetry, and driver FPS limiting (FRTC / Radeon Chill). |
| [OpenCircle](https://github.com/AmerAlreyahi/OpenCircle) | MIT (`LICENSES/MIT-OpenCircle.txt`) | Matte Iced design token and reusable UI primitive conventions in `aether-ui-kit`. |

## Optional External System Interfaces (Not Linked or Bundled)

| Component | License | Interaction Boundary |
| :--- | :--- | :--- |
| [PawnIO](https://github.com/namazso/PawnIO) | GPL-2.0 (driver) / LGPL-2.1 (modules) | Optional externally installed signed driver; Aether communicates strictly via Windows `DeviceIoControl` IOCTLs and falls back to Windows PDH when absent. Never bundled or statically linked. |
