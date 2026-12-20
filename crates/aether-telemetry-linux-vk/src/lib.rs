//! Linux minimal Vulkan implicit layer and shared-memory frametime writer.

use std::ffi::{c_char, c_void};

use aether_core::FrameTelemetry;
use rtrb::RingBuffer;

/// Fixed-layout shared memory header written by the Vulkan implicit layer (`cdylib`).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VkShmHeader {
    pub magic: u32,
    pub version: u32,
    pub write_seq: u64,
    pub frame_count: u64,
    pub last_frametime_us: u32,
    pub pid: u32,
}

impl VkShmHeader {
    pub const MAGIC: u32 = 0x4145_5448; // "AETH"
    pub const VERSION: u32 = 1;

    pub const fn new(pid: u32) -> Self {
        Self {
            magic: Self::MAGIC,
            version: Self::VERSION,
            write_seq: 0,
            frame_count: 0,
            last_frametime_us: 0,
            pid,
        }
    }

    pub fn is_valid(&self) -> bool {
        self.magic == Self::MAGIC && self.version == Self::VERSION
    }
}

/// Subset of Vulkan's `VkNegotiateLayerInterface` matching loader interface v2.
#[repr(C)]
pub struct VkNegotiateLayerInterface {
    pub s_type: i32,
    pub p_next: *const c_void,
    pub loader_layer_interface_version: u32,
    pub pfn_get_instance_proc_addr:
        Option<unsafe extern "C" fn(*mut c_void, *const c_char) -> *const c_void>,
    pub pfn_get_device_proc_addr:
        Option<unsafe extern "C" fn(*mut c_void, *const c_char) -> *const c_void>,
    pub pfn_get_physical_device_proc_addr: *const c_void,
}

/// Vulkan loader negotiation entry point for the implicit frametime layer.
///
/// # Safety
/// `iface` must either be null or point to a valid writable `VkNegotiateLayerInterface`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vkNegotiateLoaderLayerInterfaceVersion(
    iface: *mut VkNegotiateLayerInterface,
) -> i32 {
    if iface.is_null() {
        return -3; // VK_ERROR_INITIALIZATION_FAILED
    }
    // SAFETY: Caller (Vulkan loader) guarantees `iface` is valid and aligned for write.
    unsafe {
        (*iface).loader_layer_interface_version = (*iface).loader_layer_interface_version.min(2);
        (*iface).pfn_get_instance_proc_addr = Some(vk_get_instance_proc_addr);
        (*iface).pfn_get_device_proc_addr = Some(vk_get_device_proc_addr);
    }
    0 // VK_SUCCESS
}

/// Minimal exported instance proc lookup (returns null for pass-through functions).
///
/// # Safety
/// Conforms to Vulkan's `PFN_vkGetInstanceProcAddr` ABI; never dereferences invalid pointers.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vk_get_instance_proc_addr(
    _instance: *mut c_void,
    _name: *const c_char,
) -> *const c_void {
    std::ptr::null()
}

/// Minimal exported device proc lookup (returns null for pass-through functions).
///
/// # Safety
/// Conforms to Vulkan's `PFN_vkGetDeviceProcAddr` ABI; never dereferences invalid pointers.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vk_get_device_proc_addr(
    _device: *mut c_void,
    _name: *const c_char,
) -> *const c_void {
    std::ptr::null()
}

/// Convert a microsecond frametime sample into an instantaneous `FrameTelemetry`.
pub fn sample_to_telemetry(frametime_us: u32) -> FrameTelemetry {
    if frametime_us == 0 {
        return FrameTelemetry::default();
    }
    let ms = (frametime_us as f32) / 1000.0;
    let fps = 1000.0 / ms;
    FrameTelemetry {
        fps,
        frametime_ms: ms,
        p1_low_fps: fps,
        p01_low_fps: fps,
        gpu_busy_ms: None,
        pc_latency_ms: None,
    }
}

/// Create a lock-free `rtrb` channel sized for high-refresh Vulkan frame pacing.
pub fn new_frametime_channel() -> (rtrb::Producer<u32>, rtrb::Consumer<u32>) {
    RingBuffer::new(1024)
}

/// Tracks monotonic frame deltas and updates `VkShmHeader` with zero heap allocation.
pub struct FrametimePacer {
    header: VkShmHeader,
    last_ts_ns: Option<u64>,
}

impl FrametimePacer {
    pub const fn new(pid: u32) -> Self {
        Self {
            header: VkShmHeader::new(pid),
            last_ts_ns: None,
        }
    }

    pub fn header(&self) -> &VkShmHeader {
        &self.header
    }

    /// Record a present timestamp in nanoseconds and return the delta in microseconds.
    pub fn record_present_ns(&mut self, ts_ns: u64) -> Option<u32> {
        let delta_us = self
            .last_ts_ns
            .map(|prev| (ts_ns.saturating_sub(prev) / 1000) as u32);
        self.last_ts_ns = Some(ts_ns);
        if let Some(us) = delta_us {
            self.header.last_frametime_us = us;
            self.header.frame_count = self.header.frame_count.wrapping_add(1);
            self.header.write_seq = self.header.write_seq.wrapping_add(1);
        }
        delta_us
    }
}

/// Default Linux shared-memory path exchanging Vulkan layer frametimes with `aether-engine`.
pub const DEFAULT_SHM_PATH: &str = "/dev/shm/aether-vk-frametimes.bin";

/// Atomically persist a `VkShmHeader` to a shared-memory file (safe little-endian encoding).
pub fn write_shm_file(path: &std::path::Path, hdr: &VkShmHeader) -> std::io::Result<()> {
    let mut bytes = [0u8; 32];
    bytes[0..4].copy_from_slice(&hdr.magic.to_le_bytes());
    bytes[4..8].copy_from_slice(&hdr.version.to_le_bytes());
    bytes[8..16].copy_from_slice(&hdr.write_seq.to_le_bytes());
    bytes[16..24].copy_from_slice(&hdr.frame_count.to_le_bytes());
    bytes[24..28].copy_from_slice(&hdr.last_frametime_us.to_le_bytes());
    bytes[28..32].copy_from_slice(&hdr.pid.to_le_bytes());
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path)
}

/// Read and validate a `VkShmHeader` written by the Vulkan implicit layer.
pub fn read_shm_file(path: &std::path::Path) -> Option<VkShmHeader> {
    let bytes = std::fs::read(path).ok()?;
    if bytes.len() < 32 {
        return None;
    }
    let hdr = VkShmHeader {
        magic: u32::from_le_bytes(bytes[0..4].try_into().ok()?),
        version: u32::from_le_bytes(bytes[4..8].try_into().ok()?),
        write_seq: u64::from_le_bytes(bytes[8..16].try_into().ok()?),
        frame_count: u64::from_le_bytes(bytes[16..24].try_into().ok()?),
        last_frametime_us: u32::from_le_bytes(bytes[24..28].try_into().ok()?),
        pid: u32::from_le_bytes(bytes[28..32].try_into().ok()?),
    };
    hdr.is_valid().then_some(hdr)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shm_header_channel_pacer_and_vk_negotiation_work() {
        let hdr = VkShmHeader::new(42);
        assert!(hdr.is_valid());
        let (mut p, mut c) = new_frametime_channel();
        p.push(16_667).unwrap();
        let tel = sample_to_telemetry(c.pop().unwrap());
        assert!((tel.fps - 60.0).abs() < 0.2);

        let mut pacer = FrametimePacer::new(42);
        assert_eq!(pacer.record_present_ns(1_000_000), None);
        assert_eq!(pacer.record_present_ns(17_667_000), Some(16_667));
        assert_eq!(pacer.header().frame_count, 1);
        assert_eq!(pacer.header().write_seq, 1);

        let tmp =
            std::env::temp_dir().join(format!("aether-vk-shm-test-{}.bin", std::process::id()));
        write_shm_file(&tmp, pacer.header()).unwrap();
        let decoded = read_shm_file(&tmp).unwrap();
        assert_eq!(decoded, *pacer.header());
        let _ = std::fs::remove_file(&tmp);

        let mut iface = VkNegotiateLayerInterface {
            s_type: 0,
            p_next: std::ptr::null(),
            loader_layer_interface_version: 2,
            pfn_get_instance_proc_addr: None,
            pfn_get_device_proc_addr: None,
            pfn_get_physical_device_proc_addr: std::ptr::null(),
        };
        // SAFETY: `iface` is a valid stack-allocated struct.
        let rc = unsafe { vkNegotiateLoaderLayerInterfaceVersion(&mut iface) };
        assert_eq!(rc, 0);
        assert!(iface.pfn_get_instance_proc_addr.is_some());
        assert!(iface.pfn_get_device_proc_addr.is_some());
    }
}
