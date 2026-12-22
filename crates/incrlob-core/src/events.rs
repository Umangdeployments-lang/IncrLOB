//! Market Event definitions - 64-byte cache-line aligned structures

use serde::{Deserialize, Serialize};
use std::fmt;

/// Exchange identifiers
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum Exchange {
    Binance = 0,
    Coinbase = 1,
    Synthetic = 255,
}

/// Event types for order book updates
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum EventType {
    Add = 0,
    Modify = 1,
    Cancel = 2,
    Trade = 3,
    Snapshot = 4,
}

/// Order book side
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum Side {
    Bid = 0,
    Ask = 1,
}

impl Side {
    pub fn opposite(self) -> Self {
        match self {
            Side::Bid => Side::Ask,
            Side::Ask => Side::Bid,
        }
    }

    pub fn is_bid(self) -> bool {
        matches!(self, Side::Bid)
    }

    pub fn is_ask(self) -> bool {
        matches!(self, Side::Ask)
    }
}

impl fmt::Display for Side {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Side::Bid => write!(f, "BID"),
            Side::Ask => write!(f, "ASK"),
        }
    }
}

/// 64-byte cache-line aligned market event
/// 
/// Fixed-point representation avoids float drift:
/// - price_ticks: price in integer ticks (e.g., 1 tick = 0.01 USDT for BTCUSDT)
/// - qty_lots: quantity in integer lots (e.g., 1 lot = 0.001 BTC)
#[repr(C, align(64))]
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct MarketEvent {
    /// Exchange timestamp in nanoseconds
    pub exchange_ts_ns: u64,
    /// Local ingestion timestamp in nanoseconds
    pub ingest_ts_ns: u64,
    /// Unique order ID
    pub order_id: u64,
    /// Price in fixed-point ticks (i64 for signed operations)
    pub price_ticks: i64,
    /// Quantity in fixed-point lots
    pub qty_lots: u64,
    /// Event type: Add, Modify, Cancel, Trade
    pub event_type: EventType,
    /// Side: Bid or Ask
    pub side: Side,
    /// Exchange identifier
    pub exchange: Exchange,
    /// Symbol ID (for multi-symbol support)
    pub symbol_id: u16,
    /// Sequence number for gap detection
    pub sequence: u64,
    /// Padding to reach exactly 64 bytes
    _padding: [u8; 22],
}

impl MarketEvent {
    /// Size of MarketEvent in bytes (should be 64)
    pub const SIZE: usize = 64;

    /// Create a new market event
    pub fn new(
        exchange_ts_ns: u64,
        order_id: u64,
        price_ticks: i64,
        qty_lots: u64,
        event_type: EventType,
        side: Side,
        exchange: Exchange,
        symbol_id: u16,
        sequence: u64,
    ) -> Self {
        let ingest_ts_ns = crate::telemetry::now_ns();
        Self {
            exchange_ts_ns,
            ingest_ts_ns,
            order_id,
            price_ticks,
            qty_lots,
            event_type,
            side,
            exchange,
            symbol_id,
            sequence,
            _padding: [0; 22],
        }
    }

    /// Create a synthetic event for testing
    pub fn synthetic(
        price_ticks: i64,
        qty_lots: u64,
        event_type: EventType,
        side: Side,
    ) -> Self {
        static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        Self::new(
            crate::telemetry::now_ns(),
            SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            price_ticks,
            qty_lots,
            event_type,
            side,
            Exchange::Synthetic,
            0,
            0,
        )
    }

    /// Get price as f64 (for display/debugging)
    pub fn price_f64(&self, tick_size: f64) -> f64 {
        self.price_ticks as f64 * tick_size
    }

    /// Get quantity as f64
    pub fn qty_f64(&self, lot_size: f64) -> f64 {
        self.qty_lots as f64 * lot_size
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_market_event_size() {
        assert_eq!(std::mem::size_of::<MarketEvent>(), 64);
        assert_eq!(std::mem::align_of::<MarketEvent>(), 64);
    }

    #[test]
    fn test_event_creation() {
        let evt = MarketEvent::synthetic(5000000, 1000, EventType::Add, Side::Bid);
        assert_eq!(evt.price_ticks, 5000000);
        assert_eq!(evt.qty_lots, 1000);
        assert_eq!(evt.event_type, EventType::Add);
        assert_eq!(evt.side, Side::Bid);
    }
}