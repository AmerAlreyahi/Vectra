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

/// Real-time DXGI ETW frametime capture session running on a dedicated OS thread.
/// Stops the trace cleanly on `Drop` so no stray kernel trace session leaks.
pub struct EtwSessionWorker {
    #[cfg(windows)]
    join: Option<std::thread::JoinHandle<()>>,
    #[cfg(windows)]
    session_name: String,
    #[cfg(not(windows))]
    _private: (),
}

impl EtwSessionWorker {
    /// Attempt to start a live real-time DXGI ETW session.
    /// Returns `Err` cleanly if run without trace privileges or on non-Windows.
    pub fn spawn(tx: Producer<f32>) -> Result<Self, String> {
        #[cfg(windows)]
        {
            win::spawn_etw_session(tx)
        }
        #[cfg(not(windows))]
        {
            let _ = tx;
            Err("ETW capture is only available on Windows".into())
        }
    }
}

#[cfg(windows)]
impl Drop for EtwSessionWorker {
    fn drop(&mut self) {
        win::stop_trace_by_name(&self.session_name);
        if let Some(h) = self.join.take() {
            let _ = h.join();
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
    use std::cell::RefCell;
    use std::thread;

    use rtrb::Producer;
    use windows_sys::Win32::Foundation::ERROR_ALREADY_EXISTS;
    use windows_sys::Win32::System::Diagnostics::Etw::{
        CONTROLTRACE_HANDLE, ControlTraceW, EVENT_CONTROL_CODE_ENABLE_PROVIDER, EVENT_RECORD,
        EVENT_TRACE_CONTROL_QUERY, EVENT_TRACE_CONTROL_STOP, EVENT_TRACE_LOGFILEW,
        EVENT_TRACE_PROPERTIES, EVENT_TRACE_REAL_TIME_MODE, EnableTraceEx2, OpenTraceW,
        PROCESS_TRACE_MODE_EVENT_RECORD, PROCESS_TRACE_MODE_REAL_TIME, ProcessTrace, StartTraceW,
        WNODE_FLAG_TRACED_GUID,
    };
    use windows_sys::core::GUID;

    use super::EtwSessionWorker;

    // Microsoft-Windows-DXGI provider GUID: {CA11C036-0102-4A2D-A6AD-F03CFED5D3C9}
    const DXGI_PROVIDER_GUID: GUID = GUID {
        data1: 0xCA11_C036,
        data2: 0x0102,
        data3: 0x4A2D,
        data4: [0xA6, 0xAD, 0xF0, 0x3C, 0xFE, 0xD5, 0xD3, 0xC9],
    };

    const TRACE_LEVEL_INFORMATION: u8 = 4;
    const SESSION_NAME: &str = "AetherDxgiFrametime";
    const INVALID_TRACE_HANDLE: u64 = u64::MAX;

    thread_local! {
        static TX_SLOT: RefCell<Option<(Producer<f32>, Option<i64>)>> = const { RefCell::new(None) };
    }

    unsafe extern "system" fn event_record_callback(record: *mut EVENT_RECORD) {
        if record.is_null() {
            return;
        }
        // SAFETY: ETW guarantees `record` is valid for the duration of this callback.
        let (ts, event_id) = unsafe {
            let hdr = &(*record).EventHeader;
            (hdr.TimeStamp, hdr.EventDescriptor.Id)
        };
        // DXGI Present::Start / Present::Stop event IDs (42 / 43) emit per-present timestamps.
        if event_id != 42 && event_id != 43 {
            return;
        }
        TX_SLOT.with(|slot| {
            if let Ok(mut guard) = slot.try_borrow_mut()
                && let Some((tx, last_ts)) = guard.as_mut()
            {
                if let Some(prev) = *last_ts {
                    let delta_100ns = ts.saturating_sub(prev);
                    if delta_100ns > 0 {
                        let ms = (delta_100ns as f32) / 10_000.0;
                        if ms.is_finite() && (0.5..=1000.0).contains(&ms) {
                            let _ = tx.push(ms);
                        }
                    }
                }
                *last_ts = Some(ts);
            }
        });
    }

    pub(super) fn stop_trace_by_name(name_utf8: &str) {
        const BUF_LEN: usize = std::mem::size_of::<EVENT_TRACE_PROPERTIES>() + 256;
        let mut buf = vec![0u8; BUF_LEN];
        let props = buf.as_mut_ptr() as *mut EVENT_TRACE_PROPERTIES;
        // SAFETY: `buf` is sized for `EVENT_TRACE_PROPERTIES` plus 256 bytes for logger name.
        unsafe {
            (*props).Wnode.BufferSize = BUF_LEN as u32;
            (*props).LoggerNameOffset = std::mem::size_of::<EVENT_TRACE_PROPERTIES>() as u32;
        }
        let mut name: Vec<u16> = name_utf8.encode_utf16().collect();
        name.push(0);
        // SAFETY: Stops the named ETW session if running; errors are ignored during cleanup.
        unsafe {
            let _ = ControlTraceW(
                CONTROLTRACE_HANDLE { Value: 0 },
                name.as_ptr(),
                props,
                EVENT_TRACE_CONTROL_STOP,
            );
        }
    }

    pub(super) fn spawn_etw_session(tx: Producer<f32>) -> Result<EtwSessionWorker, String> {
        const BUF_LEN: usize = std::mem::size_of::<EVENT_TRACE_PROPERTIES>() + 256;
        let mut buf = vec![0u8; BUF_LEN];
        let props = buf.as_mut_ptr() as *mut EVENT_TRACE_PROPERTIES;
        // SAFETY: `buf` is sized for `EVENT_TRACE_PROPERTIES` plus 256 bytes for logger name.
        unsafe {
            (*props).Wnode.BufferSize = BUF_LEN as u32;
            (*props).Wnode.Flags = WNODE_FLAG_TRACED_GUID;
            (*props).Wnode.ClientContext = 1; // QPC clock resolution
            (*props).LogFileMode = EVENT_TRACE_REAL_TIME_MODE;
            (*props).LoggerNameOffset = std::mem::size_of::<EVENT_TRACE_PROPERTIES>() as u32;
        }
        let mut name_w: Vec<u16> = SESSION_NAME.encode_utf16().collect();
        name_w.push(0);

        let mut session_handle = CONTROLTRACE_HANDLE { Value: 0 };
        // SAFETY: `name_w` is NUL-terminated UTF-16 and `props` points to valid sized storage.
        let mut status = unsafe { StartTraceW(&mut session_handle, name_w.as_ptr(), props) };
        if status == ERROR_ALREADY_EXISTS {
            stop_trace_by_name(SESSION_NAME);
            // SAFETY: Retry once after cleaning up any stale session with the same name.
            status = unsafe { StartTraceW(&mut session_handle, name_w.as_ptr(), props) };
        }
        if status != 0 {
            return Err(format!(
                "ETW StartTraceW denied/unavailable (status={status})"
            ));
        }

        // SAFETY: `session_handle` is active and `DXGI_PROVIDER_GUID` is a valid provider GUID.
        let enable_status = unsafe {
            EnableTraceEx2(
                session_handle,
                &DXGI_PROVIDER_GUID,
                EVENT_CONTROL_CODE_ENABLE_PROVIDER,
                TRACE_LEVEL_INFORMATION,
                0,
                0,
                0,
                std::ptr::null(),
            )
        };
        if enable_status != 0 {
            stop_trace_by_name(SESSION_NAME);
            return Err(format!(
                "ETW EnableTraceEx2 failed (status={enable_status})"
            ));
        }

        let session_name = SESSION_NAME.to_string();
        let thread_name = session_name.clone();
        let join = thread::Builder::new()
            .name("aether-etw-trace".into())
            .spawn(move || {
                TX_SLOT.with(|slot| {
                    *slot.borrow_mut() = Some((tx, None));
                });
                let mut logger_w: Vec<u16> = thread_name.encode_utf16().collect();
                logger_w.push(0);
                // SAFETY: `EVENT_TRACE_LOGFILEW` is a plain C struct safe to zero-initialize.
                let mut logfile: EVENT_TRACE_LOGFILEW = unsafe { std::mem::zeroed() };
                logfile.LoggerName = logger_w.as_mut_ptr();
                logfile.Anonymous1.ProcessTraceMode =
                    PROCESS_TRACE_MODE_REAL_TIME | PROCESS_TRACE_MODE_EVENT_RECORD;
                logfile.Anonymous2.EventRecordCallback = Some(event_record_callback);

                // SAFETY: `logfile` references valid local memory for the lifetime of `ProcessTrace`.
                let trace_handle = unsafe { OpenTraceW(&mut logfile) };
                if trace_handle.Value != INVALID_TRACE_HANDLE {
                    let handles = [trace_handle];
                    // SAFETY: Blocks until `ControlTraceW(..., EVENT_TRACE_CONTROL_STOP)` stops the session.
                    unsafe {
                        let _ =
                            ProcessTrace(handles.as_ptr(), 1, std::ptr::null(), std::ptr::null());
                    }
                }
                TX_SLOT.with(|slot| {
                    *slot.borrow_mut() = None;
                });
            })
            .map_err(|e| {
                stop_trace_by_name(SESSION_NAME);
                format!("failed to spawn ETW thread: {e}")
            })?;

        Ok(EtwSessionWorker {
            join: Some(join),
            session_name,
        })
    }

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
