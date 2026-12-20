//! Linux minimal Vulkan implicit layer and shared-memory frametime writer.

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shm_header_and_channel_work() {
        let hdr = VkShmHeader::new(42);
        assert!(hdr.is_valid());
        let (mut p, mut c) = new_frametime_channel();
        p.push(16_667).unwrap();
        let tel = sample_to_telemetry(c.pop().unwrap());
        assert!((tel.fps - 60.0).abs() < 0.2);
    }
}
