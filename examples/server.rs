//! IncrLOB Server - Live Telemetry WebSocket/HTTP Server

use incrlob_core::dag::{DagBuilder, InputSignal, DagEngine};
use incrlob_core::orderbook::{OrderBook, SymbolConfig};
use incrlob_core::events::{MarketEvent, EventType, Side, Exchange};
use incrlob_server::{TelemetryServer, ServerConfig};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Mutex;
use tracing_subscriber;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter("info,incrlob_server=debug")
        .init();

    println!("╔══════════════════════════════════════════════════════════════╗");
    println!("║                    IncrLOB Server v0.1.0                     ║");
    println!("║     Real-time Telemetry & Dashboard Backend                  ║");
    println!("╚══════════════════════════════════════════════════════════════╝");
    println!();

    // Build feature graph
    println!("📊 Building feature graph...");
    let mut builder = DagBuilder::new();

    let bid_p = builder.input(InputSignal::BestBidPrice, "bid_p");
    let ask_p = builder.input(InputSignal::BestAskPrice, "ask_p");
    let bid_q = builder.input(InputSignal::BestBidQty, "bid_q");
    let ask_q = builder.input(InputSignal::BestAskQty, "ask_q");
    let trade_p = builder.input(InputSignal::LastTradePrice, "trade_p");
    let trade_q = builder.input(InputSignal::LastTradeQty, "trade_q");

    let mid_price = builder.mul(
        builder.add(bid_p, ask_p, "sum"),
        builder.constant(0.5, "half"),
        "mid_price"
    );
    let spread = builder.sub(ask_p, bid_p, "spread");
    let obi = builder.div(
        builder.sub(bid_q, ask_q, "obi_num"),
        builder.add(builder.add(bid_q, ask_q, "obi_den"), builder.constant(1e-9, "eps"), "obi_den_safe"),
        "obi"
    );
    let obi_ema = builder.ema(obi, 0.1, "obi_ema");
    let trade_vwap_10 = builder.vwap(trade_p, trade_q, 10, "trade_vwap_10");
    let vwap_divergence = builder.div(
        builder.sub(trade_vwap_10, mid_price, "vwap_diff"),
        builder.add(spread, builder.constant(1e-9, "eps2"), "spread_safe"),
        "vwap_divergence"
    );

    builder.output("mid_price", mid_price, 1e-5);
    builder.output("spread", spread, 1e-5);
    builder.output("obi", obi, 1e-6);
    builder.output("obi_ema", obi_ema, 1e-5);
    builder.output("trade_vwap_10", trade_vwap_10, 1e-5);
    builder.output("vwap_divergence", vwap_divergence, 1e-5);

    let dag = builder.compile();
    let config = SymbolConfig::default();
    let book = OrderBook::new(config);
    let engine = Arc::new(Mutex::new(DagEngine::new(dag, book)));

    // Create server
    let server_config = ServerConfig {
        ws_port: 8080,
        http_port: 8081,
        telemetry_hz: 20,
        max_connections: 1000,
    };

    let server = TelemetryServer::new(server_config);
    let state = server.state();

    // Spawn event simulation task
    let engine_clone = engine.clone();
    let state_clone = state.clone();
    tokio::spawn(async move {
        simulate_events(engine_clone, state_clone).await;
    });

    println!("🌐 Starting servers...");
    println!("   WebSocket: ws://localhost:8080/ws");
    println!("   HTTP:      http://localhost:8081");
    println!("   Dashboard: http://localhost:8081");
    println!();

    // Run server
    server.run().await?;

    Ok(())
}

async fn simulate_events(
    engine: Arc<Mutex<DagEngine>>,
    state: Arc<incrlob_server::TelemetryState>,
) {
    let mut rng = fastrand::Rng::with_seed(42);
    let mut bid_price = 5000000i64;
    let mut ask_price = 5000100i64;
    let mut order_id = 1u64;
    let mut seq = 0u64;

    let feature_names = vec![
        "mid_price".to_string(),
        "spread".to_string(),
        "obi".to_string(),
        "obi_ema".to_string(),
        "trade_vwap_10".to_string(),
        "vwap_divergence".to_string(),
    ];

    loop {
        // Generate 100 events per second
        for _ in 0..100 {
            let event_type = match rng.u8(0..4) {
                0 => EventType::Add,
                1 => EventType::Modify,
                2 => EventType::Cancel,
                _ => EventType::Trade,
            };

            let side = if rng.bool() { Side::Bid } else { Side::Ask };

            let price_ticks = match side {
                Side::Bid => {
                    bid_price += rng.i64(-5..=5);
                    bid_price.clamp(4900000, 5100000)
                }
                Side::Ask => {
                    ask_price += rng.i64(-5..=5);
                    ask_price.clamp(4900000, 5100000)
                }
            };

            let qty_lots = rng.u64(100..10000);

            let event = MarketEvent::new(
                seq * 1_000_000,
                order_id,
                price_ticks,
                qty_lots,
                event_type,
                side,
                Exchange::Synthetic,
                0,
                seq,
            );

            let mut engine_guard = engine.lock().await;
            let start = incrlob_core::telemetry::now_ns();
            let _outputs = engine_guard.on_event(&event);
            let latency = incrlob_core::telemetry::now_ns() - start;
            
            state.record_latency(latency);
            state.update_from_engine(&engine_guard, feature_names.clone());

            order_id += 1;
            seq += 1;
        }

        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}