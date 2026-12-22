//! WebSocket Server for Real-Time Telemetry Streaming

use crate::TelemetryState;
use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        State,
    },
    response::Response,
};
use futures_util::{SinkExt, StreamExt};
use serde_json;
use std::sync::Arc;
use tracing::{debug, info, warn};

/// WebSocket handler
pub async fn ws_handler(
    ws: WebSocketUpgrade,
    State(state): State<Arc<TelemetryState>>,
) -> Response {
    ws.on_upgrade(move |socket| handle_socket(socket, state))
}

/// Handle individual WebSocket connection
async fn handle_socket(mut socket: WebSocket, state: Arc<TelemetryState>) {
    let mut rx = state.subscribe();
    info!("New WebSocket connection");

    // Send initial snapshot
    let initial = state.get_latest();
    if let Ok(msg) = serde_json::to_string(&initial) {
        if socket.send(Message::Text(msg)).await.is_err() {
            return;
        }
    }

    // Stream updates
    while let Ok(snapshot) = rx.recv().await {
        if let Ok(msg) = serde_json::to_string(&snapshot) {
            if socket.send(Message::Text(msg)).await.is_err() {
                break;
            }
        } else {
            warn!("Failed to serialize snapshot");
        }
    }

    info!("WebSocket connection closed");
}

/// Run WebSocket server
pub async fn run_ws_server(addr: String, state: Arc<TelemetryState>) -> anyhow::Result<()> {
    use axum::routing::get;
    use axum::Router;
    use tokio::net::TcpListener;

    let app = Router::new()
        .route("/ws", get(ws_handler))
        .with_state(state);

    let listener = TcpListener::bind(&addr).await?;
    info!("WebSocket server listening on {}", addr);
    
    axum::serve(listener, app).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TelemetryState;
    use std::sync::Arc;

    #[tokio::test]
    async fn test_ws_state() {
        let state = Arc::new(TelemetryState::new(10));
        let snap = state.get_latest();
        assert_eq!(snap.tick_count, 0);
    }
}