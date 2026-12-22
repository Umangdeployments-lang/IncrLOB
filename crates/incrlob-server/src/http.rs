//! HTTP Server for REST API and Static Dashboard

use crate::TelemetryState;
use axum::{
    extract::State,
    http::StatusCode,
    response::{Html, IntoResponse, Json},
    routing::get,
    Router,
};
use incrlob_core::telemetry::TelemetrySnapshot;
use serde_json::json;
use std::sync::Arc;
use tokio::net::TcpListener;
use tracing::info;

/// Health check endpoint
async fn health() -> impl IntoResponse {
    Json(json!({"status": "ok"}))
}

/// Get latest telemetry snapshot
async fn get_telemetry(State(state): State<Arc<TelemetryState>>) -> impl IntoResponse {
    let snap = state.get_latest();
    Json(snap)
}

/// Get latency histogram data
async fn get_latency(State(state): State<Arc<TelemetryState>>) -> impl IntoResponse {
    let agg = state.aggregator.lock().unwrap();
    let hist = agg.latency.histogram();
    
    let mut buckets = Vec::new();
    for bucket in hist.iter() {
        buckets.push(json!({
            "value": bucket.value_iterated_to(),
            "count": bucket.count_at_value(),
        }));
    }
    
    Json(json!({
        "p50": agg.latency.p50(),
        "p99": agg.latency.p99(),
        "p999": agg.latency.p999(),
        "p9999": agg.latency.p9999(),
        "max": agg.latency.max(),
        "mean": agg.latency.mean(),
        "count": agg.latency.count(),
        "buckets": buckets,
    }))
}

/// Serve dashboard HTML
async fn dashboard() -> impl IntoResponse {
    Html(include_str!("../../web/index.html"))
}

/// Run HTTP server
pub async fn run_http_server(addr: String, state: Arc<TelemetryState>) -> anyhow::Result<()> {
    let app = Router::new()
        .route("/health", get(health))
        .route("/api/telemetry", get(get_telemetry))
        .route("/api/latency", get(get_latency))
        .route("/", get(dashboard))
        .with_state(state);

    let listener = TcpListener::bind(&addr).await?;
    info!("HTTP server listening on {}", addr);
    
    axum::serve(listener, app).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TelemetryState;
    use std::sync::Arc;

    #[tokio::test]
    async fn test_http_endpoints() {
        let state = Arc::new(TelemetryState::new(10));
        
        // Test health
        let resp = health().await.into_response();
        assert_eq!(resp.status(), StatusCode::OK);
        
        // Test telemetry
        let resp = get_telemetry(State(state.clone())).await.into_response();
        assert_eq!(resp.status(), StatusCode::OK);
    }
}