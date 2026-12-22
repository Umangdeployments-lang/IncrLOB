//! IncrLOB Benchmark - Standalone Benchmark Runner

use incrlob_core::dag::{DagBuilder, InputSignal, DagEngine};
use incrlob_core::orderbook::{OrderBook, SymbolConfig};
use incrlob_core::events::{MarketEvent, EventType, Side, Exchange};
use incrlob_core::telemetry::{LatencyTracker, AllocationTracker, now_ns};
use incrlob_core::alloc_counter::{reset_counters, hot_path_enter, hot_path_exit, current_allocations};
use std::time::Instant;

fn main() {
    println!("╔══════════════════════════════════════════════════════════════╗");
    println!("║                    IncrLOB Benchmark v0.1.0                  ║");
    println!("╚══════════════════════════════════════════════════════════════╝");
    println!();

    // Test different graph sizes
    for num_nodes in [10, 50, 200, 500] {
        println!("\n📊 Testing with {} feature nodes...", num_nodes);
        run_benchmark(num_nodes);
    }

    // Allocation test
    println!("\n🔍 Allocation verification test...");
    test_zero_allocations();

    println!("\n✅ All benchmarks complete!");
}

fn run_benchmark(num_nodes: usize) {
    // Build DAG
    let mut builder = DagBuilder::new();
    let bid_p = builder.input(InputSignal::BestBidPrice, "bid_p");
    let ask_p = builder.input(InputSignal::BestAskPrice, "ask_p");
    let bid_q = builder.input(InputSignal::BestBidQty, "bid_q");
    let ask_q = builder.input(InputSignal::BestAskQty, "ask_q");
    let trade_p = builder.input(InputSignal::LastTradePrice, "trade_p");
    let trade_q = builder.input(InputSignal::LastTradeQty, "trade_q");

    let mut nodes = Vec::new();
    let mid = builder.mul(builder.add(bid_p, ask_p, "sum"), builder.constant(0.5, "half"), "mid");
    let spread = builder.sub(ask_p, bid_p, "spread");
    let obi = builder.div(builder.sub(bid_q, ask_q, "obi_num"), builder.add(builder.add(bid_q, ask_q, "obi_den"), builder.constant(1e-9, "eps"), "obi_den_safe"), "obi");
    let obi_ema = builder.ema(obi, 0.1, "obi_ema");
    let trade_vwap = builder.vwap(trade_p, trade_q, 10, "trade_vwap");
    let vwap_div = builder.div(builder.sub(trade_vwap, mid, "vwap_diff"), builder.add(spread, builder.constant(1e-9, "eps2"), "spread_safe"), "vwap_div");
    nodes.extend([mid, spread, obi, obi_ema, trade_vwap, vwap_div]);

    for i in 6..num_nodes {
        let feat = match i % 8 {
            0 => builder.ema(mid, 0.05, &format!("ema_{}", i)),
            1 => builder.rolling_mean(spread, 20, &format!("roll_mean_{}", i)),
            2 => builder.rolling_sum(obi, 50, &format!("roll_sum_{}", i)),
            3 => builder.vwap(bid_p, bid_q, 10, &format!("vwap_bid_{}", i)),
            4 => builder.clamp(mid, 0.0, 100000.0, &format!("clamp_{}", i)),
            5 => builder.abs(builder.sub(mid, builder.constant(50000.0, "ref")), &format!("abs_{}", i)),
            6 => builder.mul(obi, spread, &format!("mul_{}", i)),
            _ => builder.div(spread, builder.add(mid, builder.constant(1.0, "one")), &format!("div_{}", i)),
        };
        nodes.push(feat);
    }

    for (i, node) in nodes.iter().enumerate() {
        builder.output(&format!("feature_{}", i), *node, 1e-5);
    }

    let dag = builder.compile();
    let config = SymbolConfig::default();
    let book = OrderBook::new(config);
    let mut engine = DagEngine::new(dag, book);

    // Generate events
    let events = generate_events(100_000);
    
    // Warmup
    for evt in &events[..1000] {
        let _ = engine.on_event(evt);
    }

    // Benchmark
    let mut tracker = LatencyTracker::new();
    let mut alloc_tracker = AllocationTracker::new();
    
    let start = Instant::now();
    hot_path_enter();
    reset_counters();

    for evt in &events {
        let tick_start = now_ns();
        let _ = engine.on_event(evt);
        let latency = now_ns() - tick_start;
        tracker.record(latency);
    }

    hot_path_enter(); // Re-enter to capture final state
    let allocs = current_allocations();
    hot_path_exit();

    let elapsed = start.elapsed();
    let throughput = events.len() as f64 / elapsed.as_secs_f64();

    println!("  Throughput:    {:.0} events/sec", throughput);
    println!("  Latency P50:   {:.0} ns ({})", tracker.p50(), format_latency(tracker.p50()));
    println!("  Latency P99:   {:.0} ns ({})", tracker.p99(), format_latency(tracker.p99()));
    println!("  Latency P99.9: {:.0} ns ({})", tracker.p999(), format_latency(tracker.p999()));
    println!("  Hot-path allocs: {}", allocs);
    println!("  DAG nodes:     {}", num_nodes);
    println!("  Engine ticks:  {}", engine.tick_count());
}

fn test_zero_allocations() {
    let mut builder = DagBuilder::new();
    let bid_p = builder.input(InputSignal::BestBidPrice, "bid_p");
    let ask_p = builder.input(InputSignal::BestAskPrice, "ask_p");
    let mid = builder.mul(builder.add(bid_p, ask_p, "sum"), builder.constant(0.5, "half"), "mid");
    builder.output("mid", mid, 1e-5);

    let dag = builder.compile();
    let config = SymbolConfig::default();
    let book = OrderBook::new(config);
    let mut engine = DagEngine::new(dag, book);

    let events = generate_events(10_000);

    // Run with allocation tracking
    hot_path_enter();
    reset_counters();

    for evt in &events {
        let _ = engine.on_event(evt);
    }

    hot_path_exit();
    let allocs = current_allocations();

    if allocs == 0 {
        println!("  ✅ PASS: Zero heap allocations on hot path");
    } else {
        println!("  ❌ FAIL: {} heap allocations detected on hot path", allocs);
    }
}

fn generate_events(count: usize) -> Vec<MarketEvent> {
    let mut rng = fastrand::Rng::with_seed(42);
    let mut events = Vec::with_capacity(count);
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

fn format_latency(ns: u64) -> String {
    if ns < 1000 {
        format!("{}ns", ns)
    } else if ns < 1_000_000 {
        format!("{:.1}µs", ns as f64 / 1000.0)
    } else {
        format!("{:.2}ms", ns as f64 / 1_000_000.0)
    }
}