//! Binance WebSocket Ingestor

use crate::{IngestConfig, IngestError, MarketIngestor, parse_binance_depth, parse_binance_trade};
use incrlob_core::events::{MarketEvent, EventType, Side, Exchange};
use incrlob_core::telemetry::now_ns;
use futures_util::{SinkExt, StreamExt};
use serde_json::Value;
use std::sync::atomic::{AtomicU64, Ordering};
use tokio::time::{sleep, Duration};
use tokio_tungstenite::{connect_async, tungstenite::protocol::Message};
use tracing::{debug, error, info, warn};

static BINANCE_SEQUENCE: AtomicU64 = AtomicU64::new(0);

pub struct BinanceIngestor {
    config: IngestConfig,
    symbol_lower: String,
    stream_name: String,
}

impl BinanceIngestor {
    pub fn new(config: IngestConfig) -> Self {
        let symbol_lower = config.symbol.to_lowercase();
        let stream_name = format!("{}@depth@100ms/{}@trade", symbol_lower, symbol_lower);
        Self {
            config,
            symbol_lower,
            stream_name,
        }
    }

    /// Create for a specific symbol
    pub fn for_symbol(symbol: &str) -> Self {
        let config = IngestConfig {
            symbol: symbol.to_string(),
            ..Default::default()
        };
        Self::new(config)
    }
}

#[async_trait::async_trait]
impl MarketIngestor for BinanceIngestor {
    async fn connect(&mut self) -> Result<(), IngestError> {
        info!("Connecting to Binance: {}", self.config.ws_url);
        Ok(())
    }

    async fn run(&mut self, tx: crossbeam::channel::Sender<MarketEvent>) -> Result<(), IngestError> {
        let url = format!("{}/{}", self.config.ws_url, self.stream_name);
        info!("Binance WS: {}", url);

        let (ws_stream, _) = connect_async(&url).await?;
        let (mut write, mut read) = ws_stream.split();

        // Subscribe to streams
        let subscribe_msg = serde_json::json!({
            "method": "SUBSCRIBE",
            "params": [
                format!("{}@depth@100ms", self.symbol_lower),
                format!("{}@trade", self.symbol_lower)
            ],
            "id": 1
        });
        write.send(Message::Text(subscribe_msg.to_string())).await?;

        let mut reconnect_attempts = 0;
        let symbol_id = 0; // Single symbol for now

        while let Some(msg) = read.next().await {
            match msg {
                Ok(Message::Text(text)) => {
                    if let Err(e) = self.handle_message(&text, symbol_id, &tx) {
                        warn!("Failed to handle message: {}", e);
                    }
                }
                Ok(Message::Ping(data)) => {
                    write.send(Message::Pong(data)).await?;
                }
                Ok(Message::Close(_)) => {
                    warn!("Binance WS closed");
                    break;
                }
                Err(e) => {
                    error!("Binance WS error: {}", e);
                    break;
                }
                _ => {}
            }

            // Handle reconnection
            if tx.is_full() {
                warn!("Channel full, dropping events");
            }
        }

        // Reconnection logic
        while reconnect_attempts < self.config.max_reconnect_attempts {
            reconnect_attempts += 1;
            warn!("Reconnecting... attempt {}/{}", reconnect_attempts, self.config.max_reconnect_attempts);
            sleep(Duration::from_millis(self.config.reconnect_delay_ms)).await;
            
            match connect_async(&url).await {
                Ok((ws_stream, _)) => {
                    let (mut write, mut read) = ws_stream.split();
                    write.send(Message::Text(subscribe_msg.to_string())).await?;
                    info!("Reconnected to Binance");
                    return self.run(tx).await;
                }
                Err(e) => {
                    error!("Reconnect failed: {}", e);
                }
            }
        }

        Err(IngestError::Channel("Max reconnect attempts reached".to_string()))
    }

    fn exchange(&self) -> Exchange {
        Exchange::Binance
    }

    fn symbol(&self) -> &str {
        &self.config.symbol
    }
}

impl BinanceIngestor {
    fn handle_message(
        &self,
        text: &str,
        symbol_id: u16,
        tx: &crossbeam::channel::Sender<MarketEvent>,
    ) -> Result<(), IngestError> {
        let data: Value = serde_json::from_str(text)?;
        
        // Check if it's a subscription confirmation
        if data.get("result").is_some() || data.get("id").is_some() {
            debug!("Subscription confirmed");
            return Ok(());
        }

        let stream = data["stream"].as_str().unwrap_or("");
        let payload = &data["data"];
        
        if stream.contains("@depth") {
            // Depth update
            let seq = BINANCE_SEQUENCE.fetch_add(1, Ordering::Relaxed);
            let events = parse_binance_depth(payload, symbol_id, seq)?;
            for evt in events {
                let _ = tx.try_send(evt);
            }
        } else if stream.contains("@trade") {
            // Trade
            let seq = BINANCE_SEQUENCE.fetch_add(1, Ordering::Relaxed);
            let evt = parse_binance_trade(payload, symbol_id, seq)?;
            let _ = tx.try_send(evt);
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_binance_ingestor_creation() {
        let ingestor = BinanceIngestor::for_symbol("BTCUSDT");
        assert_eq!(ingestor.symbol(), "BTCUSDT");
        assert_eq!(ingestor.exchange(), Exchange::Binance);
    }
}