//! Coinbase WebSocket Ingestor

use crate::{IngestConfig, IngestError, MarketIngestor};
use incrlob_core::events::{MarketEvent, EventType, Side, Exchange};
use incrlob_core::telemetry::now_ns;
use futures_util::{SinkExt, StreamExt};
use serde_json::Value;
use std::sync::atomic::{AtomicU64, Ordering};
use tokio::time::{sleep, Duration};
use tokio_tungstenite::{connect_async, tungstenite::protocol::Message};
use tracing::{debug, error, info, warn};

static COINBASE_SEQUENCE: AtomicU64 = AtomicU64::new(0);

pub struct CoinbaseIngestor {
    config: IngestConfig,
    product_id: String,
}

impl CoinbaseIngestor {
    pub fn new(config: IngestConfig) -> Self {
        let product_id = config.symbol.replace("USDT", "-USD").replace("USDC", "-USD");
        Self {
            config,
            product_id,
        }
    }

    pub fn for_symbol(symbol: &str) -> Self {
        let config = IngestConfig {
            symbol: symbol.to_string(),
            exchange: Exchange::Coinbase,
            ws_url: "wss://ws-feed.exchange.coinbase.com".to_string(),
            ..Default::default()
        };
        Self::new(config)
    }
}

#[async_trait::async_trait]
impl MarketIngestor for CoinbaseIngestor {
    async fn connect(&mut self) -> Result<(), IngestError> {
        info!("Connecting to Coinbase: {}", self.config.ws_url);
        Ok(())
    }

    async fn run(&mut self, tx: crossbeam::channel::Sender<MarketEvent>) -> Result<(), IngestError> {
        let (ws_stream, _) = connect_async(&self.config.ws_url).await?;
        let (mut write, mut read) = ws_stream.split();

        // Subscribe to level2 and matches channels
        let subscribe_msg = serde_json::json!({
            "type": "subscribe",
            "product_ids": [self.product_id.clone()],
            "channels": ["level2", "matches"]
        });
        write.send(Message::Text(subscribe_msg.to_string())).await?;

        let mut reconnect_attempts = 0;
        let symbol_id = 0;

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
                    warn!("Coinbase WS closed");
                    break;
                }
                Err(e) => {
                    error!("Coinbase WS error: {}", e);
                    break;
                }
                _ => {}
            }
        }

        // Reconnection logic
        while reconnect_attempts < self.config.max_reconnect_attempts {
            reconnect_attempts += 1;
            warn!("Reconnecting... attempt {}/{}", reconnect_attempts, self.config.max_reconnect_attempts);
            sleep(Duration::from_millis(self.config.reconnect_delay_ms)).await;
            
            match connect_async(&self.config.ws_url).await {
                Ok((ws_stream, _)) => {
                    let (mut write, mut read) = ws_stream.split();
                    write.send(Message::Text(subscribe_msg.to_string())).await?;
                    info!("Reconnected to Coinbase");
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
        Exchange::Coinbase
    }

    fn symbol(&self) -> &str {
        &self.config.symbol
    }
}

impl CoinbaseIngestor {
    fn handle_message(
        &self,
        text: &str,
        symbol_id: u16,
        tx: &crossbeam::channel::Sender<MarketEvent>,
    ) -> Result<(), IngestError> {
        let data: Value = serde_json::from_str(text)?;
        
        let msg_type = data["type"].as_str().unwrap_or("");
        
        match msg_type {
            "subscriptions" => {
                debug!("Coinbase subscription confirmed");
            }
            "l2update" => {
                // Level 2 update
                let seq = COINBASE_SEQUENCE.fetch_add(1, Ordering::Relaxed);
                let changes = data["changes"].as_array().unwrap_or(&vec![]);
                let timestamp = now_ns();
                
                for change in changes {
                    let side_str = change[0].as_str().unwrap_or("");
                    let price_str = change[1].as_str().unwrap_or("0");
                    let qty_str = change[2].as_str().unwrap_or("0");
                    
                    let side = if side_str == "buy" { Side::Bid } else { Side::Ask };
                    let price_ticks = (price_str.parse::<f64>().unwrap_or(0.0) * 100.0) as i64;
                    let qty_lots = (qty_str.parse::<f64>().unwrap_or(0.0) * 1000.0) as u64;
                    
                    let evt_type = if qty_lots == 0 { EventType::Cancel } else { EventType::Add };
                    
                    let evt = MarketEvent::new(
                        timestamp,
                        seq,
                        price_ticks,
                        qty_lots,
                        evt_type,
                        side,
                        Exchange::Coinbase,
                        symbol_id,
                        seq,
                    );
                    let _ = tx.try_send(evt);
                }
            }
            "match" => {
                // Trade execution
                let seq = COINBASE_SEQUENCE.fetch_add(1, Ordering::Relaxed);
                let side_str = data["side"].as_str().unwrap_or("buy");
                let price_str = data["price"].as_str().unwrap_or("0");
                let size_str = data["size"].as_str().unwrap_or("0");
                let time_str = data["time"].as_str().unwrap_or("");
                
                let side = if side_str == "buy" { Side::Bid } else { Side::Ask };
                let price_ticks = (price_str.parse::<f64>().unwrap_or(0.0) * 100.0) as i64;
                let qty_lots = (size_str.parse::<f64>().unwrap_or(0.0) * 1000.0) as u64;
                
                // Parse timestamp
                let timestamp = if !time_str.is_empty() {
                    // Parse ISO 8601 timestamp
                    chrono::DateTime::parse_from_rfc3339(time_str)
                        .map(|dt| dt.timestamp_nanos_opt().unwrap_or(0) as u64)
                        .unwrap_or_else(|_| now_ns())
                } else {
                    now_ns()
                };
                
                let evt = MarketEvent::new(
                    timestamp,
                    seq,
                    price_ticks,
                    qty_lots,
                    EventType::Trade,
                    side,
                    Exchange::Coinbase,
                    symbol_id,
                    seq,
                );
                let _ = tx.try_send(evt);
            }
            _ => {}
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_coinbase_ingestor_creation() {
        let ingestor = CoinbaseIngestor::for_symbol("BTC-USD");
        assert_eq!(ingestor.symbol(), "BTC-USD");
        assert_eq!(ingestor.exchange(), Exchange::Coinbase);
    }
}