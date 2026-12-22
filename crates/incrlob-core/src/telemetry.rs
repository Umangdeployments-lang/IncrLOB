//! Telemetry and Latency Tracking
//!
//! HDR Histogram for accurate tail latency measurement,
//! allocation tracking, and telemetry snapshots for the dashboard.

use hdrhistogram::Histogram;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Get current timestamp in nanoseconds
pub fn now_ns() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos() as u64
}

/// Get current timestamp in microseconds
pub fn now_us() -> u64 {
    now_ns() / 1000
}

/// Latency tracker using HDR Histogram
pub struct LatencyTracker {
    histogram: Histogram<u64>,
    sample_count: AtomicU64,
    max_latency_ns: AtomicU64,
}

impl LatencyTracker {
    /// Create a new latency tracker
    /// Range: 100ns to 10 seconds, 3 significant figures
    pub fn new() -> Self {
        Self {
            histogram: Histogram::new_with_bounds(100, 10_000_000_000, 3).unwrap(),
            sample_count: AtomicU64::new(0),
            max_latency_ns: AtomicU64::new(0),
        }
    }

    /// Record a latency sample in nanoseconds
    pub fn record(&self, latency_ns: u64) {
        let _ = self.histogram.record(latency_ns);
        self.sample_count.fetch_add(1, Ordering::Relaxed);
        let mut max = self.max_latency_ns.load(Ordering::Relaxed);
        while latency_ns > max {
            match self.max_latency_ns.compare_exchange_weak(
                max, latency_ns, Ordering::Relaxed, Ordering::Relaxed
            ) {
                Ok(_) => break,
                Err(x) => max = x,
            }
        }
    }

    /// Get percentile latency in nanoseconds
    pub fn percentile(&self, p: f64) -> u64 {
        self.histogram.value_at_percentile(p) as u64
    }

    /// Get p50 latency
    pub fn p50(&self) -> u64 {
        self.percentile(50.0)
    }

    /// Get p99 latency
    pub fn p99(&self) -> u64 {
        self.percentile(99.0)
    }

    /// Get p99.9 latency
    pub fn p999(&self) -> u64 {
        self.percentile(99.9)
    }

    /// Get p99.99 latency
    pub fn p9999(&self) -> u64 {
        self.percentile(99.99)
    }

    /// Get max latency
    pub fn max(&self) -> u64 {
        self.max_latency_ns.load(Ordering::Relaxed)
    }

    /// Get mean latency
    pub fn mean(&self) -> f64 {
        self.histogram.mean()
    }

    /// Get sample count
    pub fn count(&self) -> u64 {
        self.sample_count.load(Ordering::Relaxed)
    }

    /// Reset histogram
    pub fn reset(&mut self) {
        self.histogram.reset();
        self.sample_count.store(0, Ordering::Relaxed);
        self.max_latency_ns.store(0, Ordering::Relaxed);
    }

    /// Get histogram for serialization
    pub fn histogram(&self) -> &Histogram<u64> {
        &self.histogram
    }
}

impl Default for LatencyTracker {
    fn default() -> Self {
        Self::new()
    }
}

/// Allocation tracker for zero-allocation verification
pub struct AllocationTracker {
    pub alloc_count: AtomicU64,
    pub alloc_bytes: AtomicU64,
    pub dealloc_count: AtomicU64,
    pub dealloc_bytes: AtomicU64,
    pub peak_allocations: AtomicU64,
    pub peak_bytes: AtomicU64,
}

impl AllocationTracker {
    pub fn new() -> Self {
        Self {
            alloc_count: AtomicU64::new(0),
            alloc_bytes: AtomicU64::new(0),
            dealloc_count: AtomicU64::new(0),
            dealloc_bytes: AtomicU64::new(0),
            peak_allocations: AtomicU64::new(0),
            peak_bytes: AtomicU64::new(0),
        }
    }

    pub fn record_alloc(&self, size: usize) {
        let count = self.alloc_count.fetch_add(1, Ordering::Relaxed) + 1;
        let bytes = self.alloc_bytes.fetch_add(size as u64, Ordering::Relaxed) + size as u64;
        let current = count - self.dealloc_count.load(Ordering::Relaxed);
        let current_bytes = bytes - self.dealloc_bytes.load(Ordering::Relaxed);
        
        // Update peak
        let mut peak = self.peak_allocations.load(Ordering::Relaxed);
        while current > peak {
            if self.peak_allocations.compare_exchange_weak(peak, current, Ordering::Relaxed, Ordering::Relaxed).is_ok() {
                break;
            }
            peak = self.peak_allocations.load(Ordering::Relaxed);
        }
        
        let mut peak_bytes = self.peak_bytes.load(Ordering::Relaxed);
        while current_bytes > peak_bytes {
            if self.peak_bytes.compare_exchange_weak(peak_bytes, current_bytes, Ordering::Relaxed, Ordering::Relaxed).is_ok() {
                break;
            }
            peak_bytes = self.peak_bytes.load(Ordering::Relaxed);
        }
    }

    pub fn record_dealloc(&self, size: usize) {
        self.dealloc_count.fetch_add(1, Ordering::Relaxed);
        self.dealloc_bytes.fetch_add(size as u64, Ordering::Relaxed);
    }

    pub fn current_allocations(&self) -> u64 {
        self.alloc_count.load(Ordering::Relaxed) - self.dealloc_count.load(Ordering::Relaxed)
    }

    pub fn current_bytes(&self) -> u64 {
        self.alloc_bytes.load(Ordering::Relaxed) - self.dealloc_bytes.load(Ordering::Relaxed)
    }

    pub fn peak_allocations(&self) -> u64 {
        self.peak_allocations.load(Ordering::Relaxed)
    }

    pub fn peak_bytes(&self) -> u64 {
        self.peak_bytes.load(Ordering::Relaxed)
    }

    pub fn reset(&self) {
        self.alloc_count.store(0, Ordering::Relaxed);
        self.alloc_bytes.store(0, Ordering::Relaxed);
        self.dealloc_count.store(0, Ordering::Relaxed);
        self.dealloc_bytes.store(0, Ordering::Relaxed);
        self.peak_allocations.store(0, Ordering::Relaxed);
        self.peak_bytes.store(0, Ordering::Relaxed);
    }
}

impl Default for AllocationTracker {
    fn default() -> Self {
        Self::new()
    }
}

/// Telemetry snapshot for dashboard streaming
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelemetrySnapshot {
    pub timestamp_ns: u64,
    pub tick_count: u64,
    
    // Latency
    pub latency_p50_ns: u64,
    pub latency_p99_ns: u64,
    pub latency_p999_ns: u64,
    pub latency_p9999_ns: u64,
    pub latency_max_ns: u64,
    pub latency_mean_ns: f64,
    
    // Allocations
    pub hot_path_allocations: u64,
    pub hot_path_bytes: u64,
    pub peak_allocations: u64,
    pub peak_bytes: u64,
    
    // DAG stats
    pub nodes_processed: usize,
    pub nodes_skipped_cutoff: usize,
    pub max_height_reached: usize,
    
    // Order book state
    pub bid_price: f64,
    pub bid_qty: f64,
    pub ask_price: f64,
    pub ask_qty: f64,
    pub spread: f64,
    pub mid_price: f64,
    pub obi: f64,
    pub last_trade_price: f64,
    pub last_trade_qty: f64,
    
    // Feature outputs
    pub feature_values: Vec<f64>,
    pub feature_names: Vec<String>,
}

impl TelemetrySnapshot {
    pub fn new() -> Self {
        Self {
            timestamp_ns: now_ns(),
            tick_count: 0,
            latency_p50_ns: 0,
            latency_p99_ns: 0,
            latency_p999_ns: 0,
            latency_p9999_ns: 0,
            latency_max_ns: 0,
            latency_mean_ns: 0.0,
            hot_path_allocations: 0,
            hot_path_bytes: 0,
            peak_allocations: 0,
            peak_bytes: 0,
            nodes_processed: 0,
            nodes_skipped_cutoff: 0,
            max_height_reached: 0,
            bid_price: 0.0,
            bid_qty: 0.0,
            ask_price: 0.0,
            ask_qty: 0.0,
            spread: 0.0,
            mid_price: 0.0,
            obi: 0.0,
            last_trade_price: 0.0,
            last_trade_qty: 0.0,
            feature_values: Vec::new(),
            feature_names: Vec::new(),
        }
    }
}

impl Default for TelemetrySnapshot {
    fn default() -> Self {
        Self::new()
    }
}

/// Telemetry aggregator for the observability plane
pub struct TelemetryAggregator {
    pub latency: LatencyTracker,
    pub allocations: AllocationTracker,
    pub snapshot: TelemetrySnapshot,
    pub last_emit: Instant,
    pub emit_interval: Duration,
}

impl TelemetryAggregator {
    pub fn new(emit_hz: u32) -> Self {
        Self {
            latency: LatencyTracker::new(),
            allocations: AllocationTracker::new(),
            snapshot: TelemetrySnapshot::new(),
            last_emit: Instant::now(),
            emit_interval: Duration::from_millis(1000 / emit_hz as u64),
        }
    }

    /// Record a tick's latency
    pub fn record_tick(&mut self, latency_ns: u64) {
        self.latency.record(latency_ns);
    }

    /// Record allocations from hot path
    pub fn record_allocations(&mut self, alloc_count: u64, alloc_bytes: u64) {
        self.allocations.record_alloc(alloc_bytes as usize);
    }

    /// Update snapshot from engine state
    pub fn update_from_engine(&mut self, engine: &crate::dag::DagEngine) {
        let stats = engine.stats();
        let bbo = engine.bbo();
        let config = engine.order_book().config();
        
        self.snapshot.timestamp_ns = now_ns();
        self.snapshot.tick_count = engine.tick_count();
        
        // Latency
        self.snapshot.latency_p50_ns = self.latency.p50();
        self.snapshot.latency_p99_ns = self.latency.p99();
        self.snapshot.latency_p999_ns = self.latency.p999();
        self.snapshot.latency_p9999_ns = self.latency.p9999();
        self.snapshot.latency_max_ns = self.latency.max();
        self.snapshot.latency_mean_ns = self.latency.mean();
        
        // Allocations
        self.snapshot.hot_path_allocations = self.allocations.current_allocations();
        self.snapshot.hot_path_bytes = self.allocations.current_bytes();
        self.snapshot.peak_allocations = self.allocations.peak_allocations();
        self.snapshot.peak_bytes = self.allocations.peak_bytes();
        
        // DAG stats
        self.snapshot.nodes_processed = stats.nodes_processed;
        self.snapshot.nodes_skipped_cutoff = stats.nodes_skipped_cutoff;
        self.snapshot.max_height_reached = stats.max_height_reached;
        
        // Order book
        self.snapshot.bid_price = bbo.bid_price_ticks as f64 * config.tick_size;
        self.snapshot.bid_qty = bbo.bid_qty_lots as f64 * config.lot_size;
        self.snapshot.ask_price = bbo.ask_price_ticks as f64 * config.tick_size;
        self.snapshot.ask_qty = bbo.ask_qty_lots as f64 * config.lot_size;
        self.snapshot.spread = bbo.spread_ticks as f64 * config.tick_size;
        self.snapshot.mid_price = bbo.mid_price_ticks as f64 * config.tick_size;
        self.snapshot.obi = engine.order_book().obi();
        self.snapshot.last_trade_price = engine.order_book().last_trade_price_f64();
        self.snapshot.last_trade_qty = engine.order_book().last_trade_qty_f64();
    }

    /// Set feature outputs
    pub fn set_features(&mut self, values: Vec<f64>, names: Vec<String>) {
        self.snapshot.feature_values = values;
        self.snapshot.feature_names = names;
    }

    /// Check if it's time to emit
    pub fn should_emit(&self) -> bool {
        self.last_emit.elapsed() >= self.emit_interval
    }

    /// Get snapshot and mark emitted
    pub fn take_snapshot(&mut self) -> TelemetrySnapshot {
        self.last_emit = Instant::now();
        self.snapshot.clone()
    }

    /// Reset all trackers
    pub fn reset(&mut self) {
        self.latency.reset();
        self.allocations.reset();
        self.snapshot = TelemetrySnapshot::new();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_latency_tracker() {
        let tracker = LatencyTracker::new();
        
        tracker.record(1000);
        tracker.record(2000);
        tracker.record(3000);
        
        assert_eq!(tracker.count(), 3);
        assert_eq!(tracker.p50(), 2000);
        assert!(tracker.mean() > 1900.0 && tracker.mean() < 2100.0);
    }

    #[test]
    fn test_allocation_tracker() {
        let tracker = AllocationTracker::new();
        
        tracker.record_alloc(100);
        tracker.record_alloc(200);
        tracker.record_dealloc(50);
        
        assert_eq!(tracker.current_allocations(), 2);
        assert_eq!(tracker.current_bytes(), 250);
    }

    #[test]
    fn test_telemetry_snapshot() {
        let mut agg = TelemetryAggregator::new(10);
        agg.record_tick(500);
        agg.record_tick(1000);
        agg.record_tick(2000);
        
        let snap = agg.take_snapshot();
        assert!(snap.latency_p50_ns > 0);
    }
}