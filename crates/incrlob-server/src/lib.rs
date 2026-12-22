//! Telemetry Aggregator & WebSocket Server

pub mod websocket;
pub mod http;

use incrlob_core::telemetry::{TelemetrySnapshot, TelemetryAggregator, LatencyTracker, AllocationTracker};
use incrlob_core::dag::DagEngine;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::broadcast;
use tracing::{info, debug};

/// Server configuration
#[derive(Debug, Clone)]
pub struct ServerConfig {
    pub ws_port: u16,
    pub http_port: u16,
    pub telemetry_hz: u32,
    pub max_connections: usize,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            ws_port: 8080,
            http_port: 8081,
            telemetry_hz: 20,
            max_connections: 1000,
        }
    }
}

/// Shared telemetry state
pub struct TelemetryState {
    pub aggregator: Mutex<TelemetryAggregator>,
    pub tx: broadcast::Sender<TelemetrySnapshot>,
}

impl TelemetryState {
    pub fn new(hz: u32) -> Self {
        let (tx, _rx) = broadcast::channel(1000);
        Self {
            aggregator: Mutex::new(TelemetryAggregator::new(hz)),
            tx,
        }
    }

    pub fn update_from_engine(&self, engine: &DagEngine, feature_names: Vec<String>) {
        let mut agg = self.aggregator.lock().unwrap();
        agg.update_from_engine(engine);
        agg.set_features(engine.dag.output_nodes.iter()
            .map(|n| engine.dag.arena.value(*n))
            .collect(), feature_names);
        
        if agg.should_emit() {
            let snap = agg.take_snapshot();
            let _ = self.tx.send(snap);
        }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<TelemetrySnapshot> {
        self.tx.subscribe()
    }

    pub fn record_latency(&self, latency_ns: u64) {
        self.aggregator.lock().unwrap().record_tick(latency_ns);
    }

    pub fn get_latest(&self) -> TelemetrySnapshot {
        self.aggregator.lock().unwrap().snapshot.clone()
    }
}

/// Main server struct
pub struct TelemetryServer {
    config: ServerConfig,
    state: Arc<TelemetryState>,
}

impl TelemetryServer {
    pub fn new(config: ServerConfig) -> Self {
        let state = Arc::new(TelemetryState::new(config.telemetry_hz));
        Self { config, state }
    }

    pub fn state(&self) -> Arc<TelemetryState> {
        self.state.clone()
    }

    /// Run the WebSocket and HTTP servers
    pub async fn run(self) -> anyhow::Result<()> {
        let ws_addr = format!("0.0.0.0:{}", self.config.ws_port);
        let http_addr = format!("0.0.0.0:{}", self.config.http_port);

        info!("Starting WebSocket server on {}", ws_addr);
        info!("Starting HTTP server on {}", http_addr);

        let ws_state = self.state.clone();
        let http_state = self.state.clone();

        // Spawn WebSocket server
        let ws_handle = tokio::spawn(async move {
            if let Err(e) = websocket::run_ws_server(ws_addr, ws_state).await {
                tracing::error!("WebSocket server error: {}", e);
            }
        });

        // Spawn HTTP server
        let http_handle = tokio::spawn(async move {
            if let Err(e) = http::run_http_server(http_addr, http_state).await {
                tracing::error!("HTTP server error: {}", e);
            }
        });

        // Wait for both
        tokio::try_join!(ws_handle, http_handle)?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use incrlob_core::dag::{DagBuilder, InputSignal};
    use incrlob_core::orderbook::{OrderBook, SymbolConfig};

    #[test]
    fn test_telemetry_state() {
        let state = TelemetryState::new(10);
        let rx = state.subscribe();
        
        // Create a dummy engine
        let mut builder = DagBuilder::new();
        let bid = builder.input(InputSignal::BestBidPrice, "bid");
        builder.output("bid", bid, 1e-5);
        let dag = builder.compile();
        let book = OrderBook::new(SymbolConfig::default());
        let engine = DagEngine::new(dag, book);
        
        state.update_from_engine(&engine, vec!["bid".to_string()]);
        
        // Should be able to get latest
        let snap = state.get_latest();
        assert_eq!(snap.feature_names.len(), 1);
    }
}