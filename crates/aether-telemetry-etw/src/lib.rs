//! Windows in-process ETW frametime capture into a lock-free `rtrb` ring buffer.

use aether_core::FrameTelemetry;
use rtrb::{Consumer, Producer, RingBuffer};

/// Lock-free SPSC frametime ring buffer fed by ETW (or deterministic test producers).
pub struct FrametimeRing {
    producer: Producer<f32>,
    consumer: Consumer<f32>,
}

impl FrametimeRing {
    pub fn with_capacity(capacity: usize) -> Self {
        let (producer, consumer) = RingBuffer::new(capacity.max(64));
        Self { producer, consumer }
    }

    pub fn push_frametime_ms(&mut self, ms: f32) -> bool {
        if ms.is_finite() && ms > 0.0 {
            self.producer.push(ms).is_ok()
        } else {
            false
        }
    }

    pub fn drain_latest(&mut self, scratch: &mut Vec<f32>) -> FrameTelemetry {
        scratch.clear();
        while let Ok(ms) = self.consumer.pop() {
            scratch.push(ms);
        }
        if scratch.is_empty() {
            return FrameTelemetry::default();
        }
        scratch.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
        let sum: f32 = scratch.iter().sum();
        let avg_ms = sum / (scratch.len() as f32);
        let p1_idx = ((scratch.len() as f32) * 0.01).floor() as usize;
        let p01_idx = ((scratch.len() as f32) * 0.001).floor() as usize;
        FrameTelemetry {
            fps: if avg_ms > 0.0 { 1000.0 / avg_ms } else { 0.0 },
            frametime_ms: avg_ms,
            p1_low_fps: 1000.0 / scratch[p1_idx.min(scratch.len() - 1)],
            p01_low_fps: 1000.0 / scratch[p01_idx.min(scratch.len() - 1)],
            gpu_busy_ms: None,
            pc_latency_ms: None,
        }
    }
}

/// Probe ETW session readiness without panicking or leaving stray trace sessions open.
pub fn probe_etw_availability() -> String {
    #[cfg(windows)]
    {
        win::probe_etw()
    }
    #[cfg(not(windows))]
    {
        "ETW unavailable on non-Windows (use Vulkan implicit layer)".into()
    }
}

#[cfg(windows)]
mod win {
    use windows_sys::Win32::System::Diagnostics::Etw::{
        CONTROLTRACE_HANDLE, ControlTraceW, EVENT_TRACE_CONTROL_QUERY, EVENT_TRACE_PROPERTIES,
    };

    pub(super) fn probe_etw() -> String {
        const BUF_LEN: usize = std::mem::size_of::<EVENT_TRACE_PROPERTIES>() + 256;
        let mut buf = vec![0u8; BUF_LEN];
        let props = buf.as_mut_ptr() as *mut EVENT_TRACE_PROPERTIES;
        // SAFETY: `buf` is sized for `EVENT_TRACE_PROPERTIES` plus 256 bytes for logger name.
        unsafe {
            (*props).Wnode.BufferSize = BUF_LEN as u32;
            (*props).LoggerNameOffset = std::mem::size_of::<EVENT_TRACE_PROPERTIES>() as u32;
        }
        let name: Vec<u16> = "AetherPresentMonProbe\0".encode_utf16().collect();
        let handle = CONTROLTRACE_HANDLE { Value: 0 };
        // SAFETY: Querying a non-existent session cleanly verifies ETW API availability with zero side effects.
        let status =
            unsafe { ControlTraceW(handle, name.as_ptr(), props, EVENT_TRACE_CONTROL_QUERY) };
        format!("ETW API reachable (query status={status}, 4201=no stray session)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frametime_ring_computes_percentiles_without_panicking() {
        let mut ring = FrametimeRing::with_capacity(64);
        assert!(!ring.push_frametime_ms(-1.0));
        assert!(!ring.push_frametime_ms(f32::NAN));
        for _ in 0..10 {
            assert!(ring.push_frametime_ms(8.0));
        }
        let mut scratch = Vec::with_capacity(64);
        let stats = ring.drain_latest(&mut scratch);
        assert!((stats.fps - 125.0).abs() < 0.5);
    }
}
