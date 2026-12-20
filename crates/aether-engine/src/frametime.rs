//! Lock-free frametime statistics calculator consuming `rtrb` samples.

use aether_core::FrameTelemetry;

/// Pre-allocated rolling window calculator with zero allocations per update.
pub struct FrametimeTracker {
    samples_ms: Vec<f32>,
    scratch: Vec<f32>,
    write_idx: usize,
    filled: usize,
}

impl FrametimeTracker {
    pub fn new(capacity: usize) -> Self {
        let cap = capacity.max(16);
        Self {
            samples_ms: vec![0.0; cap],
            scratch: Vec::with_capacity(cap),
            write_idx: 0,
            filled: 0,
        }
    }

    pub fn push_ms(&mut self, frametime_ms: f32) {
        if !frametime_ms.is_finite() || frametime_ms <= 0.0 {
            return;
        }
        self.samples_ms[self.write_idx] = frametime_ms;
        self.write_idx = (self.write_idx + 1) % self.samples_ms.len();
        if self.filled < self.samples_ms.len() {
            self.filled += 1;
        }
    }

    /// Drain all currently queued frametime samples (ms) from a lock-free `rtrb` consumer.
    pub fn drain_from(&mut self, consumer: &mut rtrb::Consumer<f32>) -> usize {
        let mut count = 0;
        while let Ok(sample_ms) = consumer.pop() {
            self.push_ms(sample_ms);
            count += 1;
        }
        count
    }

    /// Compute average FPS, frametime ms, 1% low, and 0.1% low FPS without heap allocation.
    pub fn snapshot(&mut self) -> FrameTelemetry {
        if self.filled == 0 {
            return FrameTelemetry::default();
        }
        self.scratch.clear();
        self.scratch
            .extend_from_slice(&self.samples_ms[..self.filled]);
        self.scratch
            .sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));

        let sum: f32 = self.scratch.iter().sum();
        let avg_ms = sum / (self.filled as f32);
        let p1_idx = ((self.filled as f32) * 0.01).floor() as usize;
        let p01_idx = ((self.filled as f32) * 0.001).floor() as usize;
        let p1_ms = self.scratch[p1_idx.min(self.filled - 1)];
        let p01_ms = self.scratch[p01_idx.min(self.filled - 1)];

        FrameTelemetry {
            fps: if avg_ms > 0.0 { 1000.0 / avg_ms } else { 0.0 },
            frametime_ms: avg_ms,
            p1_low_fps: if p1_ms > 0.0 { 1000.0 / p1_ms } else { 0.0 },
            p01_low_fps: if p01_ms > 0.0 { 1000.0 / p01_ms } else { 0.0 },
            gpu_busy_ms: None,
            pc_latency_ms: None,
        }
    }
}
