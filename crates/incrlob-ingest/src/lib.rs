//! Ingestion Layer - Binance/Coinbase WebSocket + Binary Replay

pub mod binance;
pub mod coinbase;
pub mod replay;
pub mod ring_buffer;

pub use binance::BinanceIngestor;
pub use coinbase::CoinbaseIngestor;
pub use replay::{ReplayReader, ReplayWriter, BinaryTick};
pub use ring_buffer::{SpscRingBuffer, RingBufferConfig};

use incrlob_core::events::{MarketEvent, EventType, Side, Exchange};
use incrlob_core::telemetry::now_ns;
use std::sync::Arc;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum IngestError {
    #[error("WebSocket error: {0}")]
    WebSocket(#[from] tungstenite::Error),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Parse error: {0}")]
    Parse(String),
    #[error("Channel error: {0}")]
    Channel(String),
}

/// Trait for market data ingestors
#[async_trait::async_trait]
pub trait MarketIngestor: Send + Sync {
    async fn connect(&mut self) -> Result<(), IngestError>;
    async fn run(&mut self, tx: crossbeam::channel::Sender<MarketEvent>) -> Result<(), IngestError>;
    fn exchange(&self) -> Exchange;
    fn symbol(&self) -> &str;
}

/// Configuration for ingestion
#[derive(Debug, Clone)]
pub struct IngestConfig {
    pub symbol: String,
    pub exchange: Exchange,
    pub ws_url: String,
    pub reconnect_delay_ms: u64,
    pub max_reconnect_attempts: u32,
}

impl Default for IngestConfig {
    fn default() -> Self {
        Self {
            symbol: "BTCUSDT".to_string(),
            exchange: Exchange::Binance,
            ws_url: "wss://stream.binance.com:9443/ws".to_string(),
            reconnect_delay_ms: 1000,
            max_reconnect_attempts: 10,
        }
    }
}

/// Parse Binance depth update to MarketEvent
pub fn parse_binance_depth(
    data: &serde_json::Value,
    symbol_id: u16,
    sequence: u64,
) -> Result<Vec<MarketEvent>, IngestError> {
    let mut events = Vec::new();
    let timestamp = data["E"].as_u64().unwrap_or(0) * 1_000_000; // ms to ns
    
    // Bids
    if let Some(bids) = data["b"].as_array() {
        for (i, bid) in bids.iter().enumerate() {
            let price_str = bid[0].as_str().unwrap_or("0");
            let qty_str = bid[1].as_str().unwrap_or("0");
            
            let price_ticks = (price_str.parse::<f64>().unwrap_or(0.0) * 100.0) as i64; // 0.01 tick
            let qty_lots = (qty_str.parse::<f64>().unwrap_or(0.0) * 1000.0) as u64; // 0.001 lot
            
            if qty_lots == 0 {
                events.push(MarketEvent::new(
                    timestamp,
                    sequence + i as u64,
                    price_ticks,
                    0,
                    EventType::Cancel,
                    Side::Bid,
                    Exchange::Binance,
                    symbol_id,
                    sequence + i as u64,
                ));
            } else {
                events.push(MarketEvent::new(
                    timestamp,
                    sequence + i as u64,
                    price_ticks,
                    qty_lots,
                    EventType::Add,
                    Side::Bid,
                    Exchange::Binance,
                    symbol_id,
                    sequence + i as u64,
                ));
            }
        }
    }
    
    // Asks
    if let Some(asks) = data["a"].as_array() {
        for (i, ask) in asks.iter().enumerate() {
            let price_str = ask[0].as_str().unwrap_or("0");
            let qty_str = ask[1].as_str().unwrap_or("0");
            
            let price_ticks = (price_str.parse::<f64>().unwrap_or(0.0) * 100.0) as i64;
            let qty_lots = (qty_str.parse::<f64>().unwrap_or(0.0) * 1000.0) as u64;
            
            if qty_lots == 0 {
                events.push(MarketEvent::new(
                    timestamp,
                    sequence + 1000 + i as u64,
                    price_ticks,
                    0,
                    EventType::Cancel,
                    Side::Ask,
                    Exchange::Binance,
                    symbol_id,
                    sequence + 1000 + i as u64,
                ));
            } else {
                events.push(MarketEvent::new(
                    timestamp,
                    sequence + 1000 + i as u64,
                    price_ticks,
                    qty_lots,
                    EventType::Add,
                    Side::Ask,
                    Exchange::Binance,
                    symbol_id,
                    sequence + 1000 + i as u64,
                ));
            }
        }
    }
    
    Ok(events)
}

/// Parse Binance trade to MarketEvent
pub fn parse_binance_trade(
    data: &serde_json::Value,
    symbol_id: u16,
    sequence: u64,
) -> Result<MarketEvent, IngestError> {
    let timestamp = data["E"].as_u64().unwrap_or(0) * 1_000_000;
    let price_str = data["p"].as_str().unwrap_or("0");
    let qty_str = data["q"].as_str().unwrap_or("0");
    let is_buyer_maker = data["m"].as_bool().unwrap_or(false);
    
    let price_ticks = (price_str.parse::<f64>().unwrap_or(0.0) * 100.0) as i64;
    let qty_lots = (qty_str.parse::<f64>().unwrap_or(0.0) * 1000.0) as u64;
    let side = if is_buyer_maker { Side::Ask } else { Side::Bid };
    
    Ok(MarketEvent::new(
        timestamp,
        sequence,
        price_ticks,
        qty_lots,
        EventType::Trade,
        side,
        Exchange::Binance,
        symbol_id,
        sequence,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_parse_binance_trade() {
        let data = json!({
            "E": 1234567890,
            "p": "50000.01",
            "q": "1.5",
            "m": false
        });
        
        let evt = parse_binance_trade(&data, 0, 1).unwrap();
        assert_eq!(evt.price_ticks, 5000001);
        assert_eq!(evt.qty_lots, 1500);
        assert_eq!(evt.event_type, EventType::Trade);
        assert_eq!(evt.side, Side::Bid);
    }

    #[test]
    fn test_parse_binance_depth() {
        let data = json!({
            "E": 1234567890,
            "b": [["50000.00", "1.0"], ["49999.99", "2.0"]],
            "a": [["50000.01", "0.5"], ["50000.02", "1.5"]]
        });
        
        let events = parse_binance_depth(&data, 0, 1).unwrap();
        assert_eq!(events.len(), 4);
        
        // First bid
        assert_eq!(events[0].price_ticks, 5000000);
        assert_eq!(events[0].qty_lots, 1000);
        assert_eq!(events[0].side, Side::Bid);
        
        // First ask
        assert_eq!(events[2].price_ticks, 5000001);
        assert_eq!(events[2].qty_lots, 500);
        assert_eq!(events[2].side, Side::Ask);
    }
}