# NVAPI Query-Interface IDs & V-F Safety Bounds

Reference table for `crates/aether-hal-win-nvidia/src/nvapi_ids.rs`.

## Public NVAPI Functions

| Symbol | Interface ID | Purpose |
| :--- | :--- | :--- |
| `NvAPI_Initialize` | `0x0150_E828` | Initialize NVAPI runtime session |
| `NvAPI_Unload` | `0xD22B_DD7E` | Tear down NVAPI runtime session |
| `NvAPI_EnumPhysicalGPUs` | `0xE5AC_921F` | Enumerate physical NVIDIA GPUs |
| `NvAPI_GPU_GetFullName` | `0xCEEE_8E9F` | Human-readable GPU model name |
| `NvAPI_SYS_GetDriverAndBranchVersion` | `0x2926_AAAD` | Driver version & branch string |
| `NvAPI_GPU_GetThermalSettings` | `0xE364_0A56` | Core / board thermal sensors |
| `NvAPI_GPU_GetDynamicPstatesInfoEx` | `0x60DE_D2ED` | GPU / memory / bus utilization |
| `NvAPI_GPU_GetAllClockFrequencies` | `0xDCB6_16C3` | Current graphics & memory clocks |
| `NvAPI_GPU_GetCoolerSettings` | `0xDA14_1340` | Fan speed & control policy |
| `NvAPI_GPU_SetCoolerLevels` | `0x891F_A0AE` | Set manual fan duty or restore auto |
| `NvAPI_GPU_RestoreCoolerSettings` | `0x8F6E_D0FB` | Guaranteed auto-fan restoration |
| `NvAPI_DRS_CreateSession` | `0x0694_D52E` | Driver settings session for FPS cap |
| `NvAPI_DRS_DestroySession` | `0xDAD9_CFF8` | Close DRS session |

## Undocumented V-F Curve Guardrails (Invariant #4)

| Symbol | Interface ID | Safety Requirement |
| :--- | :--- | :--- |
| `NvAPI_GPU_ClockClientClkVfPointsGetStatus` | `0x23F1_B133` | Read-only probe at startup; verify `status == 0` |
| `NvAPI_GPU_ClockClientClkVfPointsSetControl` | `0x073C_EBA2` | Enabled only after read-only probe passes physical bounds |

Physical sanity bounds enforced before enabling V-F writes:
- Voltage: `500_000..=1_400_000` uV (`500 mV` to `1400 mV`)
- Frequency: `100_000..=4_500_000` kHz (`100 MHz` to `4500 MHz`)
