//! IncrLOB Demo - Complete System Demonstration
//!
//! This binary demonstrates the full IncrLOB pipeline:
//! 1. Build feature graph from Python-like DSL
//! 2. Compile to zero-allocation Rust DAG
//! 3. Process synthetic market events
//! 4. Display real-time features and latency

use incrlob_core::dag::{DagBuilder, InputSignal, DagEngine};
use incrlob_core::orderbook::{OrderBook, SymbolConfig};
use incrlob_core::events::{MarketEvent, EventType, Side, Exchange};
use incrlob_core::telemetry::{TelemetryAggregator, now_ns};
use std::time::{Duration, Instant};
use std::thread;

fn main() -> anyhow::Result<()> {
    // Initialize tracing
    tracing_subscriber::fmt()
        .with_env_filter("info")
        .init();

    println!("╔══════════════════════════════════════════════════════════════╗");
    println!("║                    IncrLOB Demo v0.1.0                       ║");
    println!("║     Zero-Allocation Incremental Feature Compiler             ║");
    println!("╚══════════════════════════════════════════════════════════════╝");
    println!();

    // 1. Build feature graph (equivalent to Python DSL)
    println!("📊 Building feature graph...");
    let mut builder = DagBuilder::new();

    // Leaf inputs from order book
    let bid_p = builder.input(InputSignal::BestBidPrice, "bid_p");
    let ask_p = builder.input(InputSignal::BestAskPrice, "ask_p");
    let bid_q = builder.input(InputSignal::BestBidQty, "bid_q");
    let ask_q = builder.input(InputSignal::BestAskQty, "ask_q");
    let trade_p = builder.input(InputSignal::LastTradePrice, "trade_p");
    let trade_q = builder.input(InputSignal::LastTradeQty, "trade_q");

    // Algebraic features
    let mid_price = builder.mul(
        builder.add(bid_p, ask_p, "sum"),
        builder.constant(0.5, "half"),
        "mid_price"
    );
    let spread = builder.sub(ask_p, bid_p, "spread");

    // Order Book Imbalance (OBI)
    let obi = builder.div(
        builder.sub(bid_q, ask_q, "obi_num"),
        builder.add(
            builder.add(bid_q, ask_q, "obi_den"),
            builder.constant(1e-9, "eps"),
            "obi_den_safe"
        ),
        "obi"
    );
    let obi_ema = builder.ema(obi, 0.1, "obi_ema");

    // Rolling Trade VWAP (last 10 trades)
    let trade_vwap_10 = builder.vwap(trade_p, trade_q, 10, "trade_vwap_10");
    let vwap_divergence = builder.div(
        builder.sub(trade_vwap_10, mid_price, "vwap_diff"),
        builder.add(spread, builder.constant(1e-9, "eps2"), "spread_safe"),
        "vwap_divergence"
    );

    // Additional features
    let spread_ma = builder.rolling_mean(spread, 100, "spread_ma");
    let depth_ratio = builder.div(
        builder.input(InputSignal::BidDepth5, "bid_depth"),
        builder.add(
            builder.input(InputSignal::AskDepth5, "ask_depth"),
            builder.constant(1e-9, "eps3"),
            "depth_den"
        ),
        "depth_ratio"
    );
    let mid_ema = builder.ema(mid_price, 0.05, "mid_ema");

    // Register outputs
    builder.output("mid_price", mid_price, 1e-5);
    builder.output("spread", spread, 1e-5);
    builder.output("obi", obi, 1e-6);
    builder.output("obi_ema", obi_ema, 1e-5);
    builder.output("trade_vwap_10", trade_vwap_10, 1e-5);
    builder.output("vwap_divergence", vwap_divergence, 1e-5);
    builder.output("spread_ma", spread_ma, 1e-5);
    builder.output("depth_ratio", depth_ratio, 1e-4);
    builder.output("mid_ema", mid_ema, 1e-5);

    // 2. Compile to Rust engine
    println!("⚙️  Compiling DAG to zero-allocation engine...");
    let dag = builder.compile();
    println!("   Nodes: {}", dag.num_nodes);
    println!("   Max height: {}", dag.max_height);
    println!("   Outputs: {}", dag.output_nodes.len());

    // 3. Create order book and engine
    let config = SymbolConfig::default();
    let book = OrderBook::new(config);
    let mut engine = DagEngine::new(dag, book);

    // 4. Create telemetry aggregator
    let mut telemetry = TelemetryAggregator::new(10); // 10 Hz updates

    println!("\n🚀 Processing synthetic market events...\n");

    // Generate synthetic events
    let events = generate_synthetic_events(500);
    
    let mut last_print = Instant::now();
    let print_interval = Duration::from_millis(500);

    for (i, event) in events.iter().enumerate() {
        let start = now_ns();
        let outputs = engine.on_event(event);
        let latency_ns = now_ns() - start;

        telemetry.record_tick(latency_ns);
        telemetry.update_from_engine(&engine, vec![
            "mid_price".to_string(),
            "spread".to_string(),
            "obi".to_string(),
            "obi_ema".to_string(),
            "trade_vwap_10".to_string(),
            "vwap_divergence".to_string(),
            "spread_ma".to_string(),
            "depth_ratio".to_string(),
            "mid_ema".to_string(),
        ]);

        // Print periodic updates
        if last_print.elapsed() >= print_interval {
            print_status(&engine, &telemetry, &outputs, i + 1, events.len());
            last_print = Instant::now();
        }

        // Small delay to simulate real-time
        thread::sleep(Duration::from_micros(100));
    }

    // Final stats
    println!("\n{}", "=".repeat(60));
    println!("📈 FINAL STATISTICS");
    println!("{}", "=".repeat(60));
    print_final_stats(&engine, &telemetry);

    // Verify zero allocations
    let allocs = incrlob_core::alloc_counter::current_allocations();
    println!("\n🔍 Hot-path allocation check: {}", if allocs == 0 { "✅ PASS (0 allocations)" } else { "❌ FAIL" });
    println!("   Total allocations during demo: {}", allocs);

    Ok(())
}

fn generate_synthetic_events(count: usize) -> Vec<MarketEvent> {
    let mut events = Vec::with_capacity(count);
    let mut rng = fastrand::Rng::with_seed(42);
    
    let mut bid_price = 5000000i64;
    let mut ask_price = 5000100i64;
    let mut order_id = 1u64;

    for seq in 0..count {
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

        events.push(MarketEvent::new(
            seq as u64 * 1_000_000,
            order_id,
            price_ticks,
            qty_lots,
            event_type,
            side,
            Exchange::Synthetic,
            0,
            seq as u64,
        ));

        order_id += 1;
    }

    events
}

fn print_status(
    engine: &DagEngine,
    telemetry: &TelemetryAggregator,
    outputs: &[f64],
    tick: usize,
    total: usize,
) {
    let bbo = engine.bbo();
    let stats = engine.stats();
    let snap = telemetry.get_latest();

    println!(
        "📊 Tick {}/{} | Mid: {:.2} | Spread: {:.2} | OBI: {:.4} | OBI_EMA: {:.4} | VWAP_DIV: {:.4}",
        tick, total,
        outputs[0], outputs[1], outputs[2], outputs[3], outputs[5]
    );
    println!(
        "   BBO: {:.2}×{:.4} | {:.2}×{:.4} | Latency: p50={} p99={} p99.9={} | Nodes: {} | Cutoff: {}",
        bbo.bid_price_ticks as f64 * 0.01,
        bbo.bid_qty_lots as f64 * 0.001,
        bbo.ask_price_ticks as f64 * 0.01,
        bbo.ask_qty_lots as f64 * 0.001,
        format_latency(snap.latency_p50_ns),
        format_latency(snap.latency_p99_ns),
        format_latency(snap.latency_p999_ns),
        stats.nodes_processed,
        stats.nodes_skipped_cutoff
    );
}

fn print_final_stats(engine: &DagEngine, telemetry: &TelemetryAggregator) {
    let snap = telemetry.get_latest();
    
    println!("Total ticks processed: {}", engine.tick_count());
    println!("Average latency: {} ns", engine.avg_latency_ns());
    println!();
    println!("Latency Distribution:");
    println!("  P50:     {}", format_latency(snap.latency_p50_ns));
    println!("  P99:     {}", format_latency(snap.latency_p99_ns));
    println!("  P99.9:   {}", format_latency(snap.latency_p999_ns));
    println!("  P99.99:  {}", format_latency(snap.latency_p9999_ns));
    println!("  Max:     {}", format_latency(snap.latency_max_ns));
    println!("  Mean:    {:.1} ns", snap.latency_mean_ns);
    println!();
    println!("DAG Stats:");
    println!("  Nodes processed:      {}", snap.nodes_processed);
    println!("  Nodes skipped (cutoff): {}", snap.nodes_skipped_cutoff);
    println!("  Max height reached:   {}", snap.max_height_reached);
    println!();
    println!("Allocations:");
    println!("  Hot-path allocs:  {}", snap.hot_path_allocations);
    println!("  Hot-path bytes:   {}", snap.hot_path_bytes);
    println!("  Peak allocs:      {}", snap.peak_allocations);
    println!("  Peak bytes:       {}", snap.peak_bytes);
}

fn format_latency(ns: u64) -> String {
    if ns < 1000 {
        format!("{}ns", ns)
    } else if ns < 1_000_000 {
        format!("{:.1}µs", ns as f64 / 1000.0)
    } else {
        format!("{:.2}ms", ns as f64 / 1_000_000.0)
    }
}