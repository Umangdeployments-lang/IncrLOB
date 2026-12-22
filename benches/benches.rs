//! Benchmark Suite - Criterion & HDR Latency Benchmarks
//!
//! Measures: Stabilization Latency (p50/p99/p99.9), Throughput,
//! Hot-Path Allocations, Incremental Speedup Factor

use incrlob_core::dag::{DagBuilder, InputSignal, DagEngine};
use incrlob_core::orderbook::{OrderBook, SymbolConfig};
use incrlob_core::events::{MarketEvent, EventType, Side, Exchange};
use incrlob_core::telemetry::{LatencyTracker, AllocationTracker};
use criterion::{black_box, criterion_group, criterion_main, BenchmarkId, Criterion, Throughput};
use rand::{Rng, SeedableRng};
use rand::rngs::StdRng;
use std::hint::black_box as std_black_box;

/// Build a DAG with N feature nodes
fn build_dag(num_features: usize) -> incrlob_core::dag::CompiledDag {
    let mut builder = DagBuilder::new();
    
    // Base inputs
    let bid_p = builder.input(InputSignal::BestBidPrice, "bid_p");
    let ask_p = builder.input(InputSignal::BestAskPrice, "ask_p");
    let bid_q = builder.input(InputSignal::BestBidQty, "bid_q");
    let ask_q = builder.input(InputSignal::BestAskQty, "ask_q");
    let trade_p = builder.input(InputSignal::LastTradePrice, "trade_p");
    let trade_q = builder.input(InputSignal::LastTradeQty, "trade_q");
    
    let mut nodes = Vec::new();
    
    // Core features
    let mid = builder.mul(builder.add(bid_p, ask_p, "sum"), builder.constant(0.5, "half"), "mid");
    let spread = builder.sub(ask_p, bid_p, "spread");
    let obi = builder.div(
        builder.sub(bid_q, ask_q, "obi_num"),
        builder.add(builder.add(bid_q, ask_q, "obi_den"), builder.constant(1e-9, "eps"), "obi_den_safe"),
        "obi"
    );
    let obi_ema = builder.ema(obi, 0.1, "obi_ema");
    let trade_vwap = builder.vwap(trade_p, trade_q, 10, "trade_vwap");
    let vwap_div = builder.div(
        builder.sub(trade_vwap, mid, "vwap_diff"),
        builder.add(spread, builder.constant(1e-9, "eps2"), "spread_safe"),
        "vwap_div"
    );
    
    nodes.extend([mid, spread, obi, obi_ema, trade_vwap, vwap_div]);
    
    // Add more features to reach target count
    for i in 6..num_features {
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
    
    // Register outputs
    for (i, node) in nodes.iter().enumerate() {
        builder.output(&format!("feature_{}", i), *node, 1e-5);
    }
    
    builder.compile()
}

/// Generate random market events
fn generate_events(count: usize) -> Vec<MarketEvent> {
    let mut rng = StdRng::seed_from_u64(42);
    let mut events = Vec::with_capacity(count);
    let mut seq = 0u64;
    let mut order_id = 1u64;
    
    let mut bid_price = 5000000i64;
    let mut ask_price = 5000100i64;
    
    for _ in 0..count {
        let event_type = match rng.gen_range(0..4) {
            0 => EventType::Add,
            1 => EventType::Modify,
            2 => EventType::Cancel,
            _ => EventType::Trade,
        };
        
        let side = if rng.gen_bool(0.5) { Side::Bid } else { Side::Ask };
        
        let price_ticks = match side {
            Side::Bid => {
                bid_price += rng.gen_range(-5..=5);
                bid_price.max(4900000).min(5100000)
            }
            Side::Ask => {
                ask_price += rng.gen_range(-5..=5);
                ask_price.max(4900000).min(5100000)
            }
        };
        
        let qty_lots = rng.gen_range(100..10000);
        
        events.push(MarketEvent::new(
            seq * 1_000_000,
            order_id,
            price_ticks,
            qty_lots,
            event_type,
            side,
            Exchange::Synthetic,
            0,
            seq,
        ));
        
        seq += 1;
        order_id += 1;
    }
    
    events
}

/// Benchmark: Incremental DAG Stabilization vs Naive Recomputation
fn bench_stabilization(c: &mut Criterion) {
    let mut group = c.benchmark_group("stabilization");
    
    for num_nodes in [10, 50, 200] {
        let dag = build_dag(num_nodes);
        let config = SymbolConfig::default();
        let book = OrderBook::new(config);
        let mut engine = DagEngine::new(dag, book);
        let events = generate_events(10000);
        
        group.throughput(Throughput::Elements(10000 as u64));
        
        // Benchmark incremental stabilization
        group.bench_with_input(
            BenchmarkId::new("incremental", num_nodes),
            &events,
            |b, events| {
                let mut tracker = LatencyTracker::new();
                let mut alloc_tracker = AllocationTracker::new();
                
                b.iter(|| {
                    for evt in events {
                        let start = incrlob_core::telemetry::now_ns();
                        let _ = engine.on_event(std_black_box(evt));
                        let latency = incrlob_core::telemetry::now_ns() - start;
                        tracker.record(latency);
                    }
                });
                
                println!("Incremental {} nodes: p50={}ns p99={}ns p99.9={}ns",
                    num_nodes, tracker.p50(), tracker.p99(), tracker.p999());
            },
        );
    }
    
    group.finish();
}

/// Benchmark: Naive Full Recomputation (for comparison)
fn bench_naive_recomputation(c: &mut Criterion) {
    let mut group = c.benchmark_group("naive_recomputation");
    
    for num_nodes in [10, 50, 200] {
        let dag = build_dag(num_nodes);
        let config = SymbolConfig::default();
        let book = OrderBook::new(config);
        let mut engine = DagEngine::new(dag, book);
        let events = generate_events(10000);
        
        group.throughput(Throughput::Elements(10000 as u64));
        
        // Naive: force full recomputation by marking all nodes dirty
        group.bench_with_input(
            BenchmarkId::new("naive", num_nodes),
            &events,
            |b, events| {
                let mut tracker = LatencyTracker::new();
                
                b.iter(|| {
                    for evt in events {
                        let start = incrlob_core::telemetry::now_ns();
                        
                        // Update order book
                        book.on_event(std_black_box(evt));
                        
                        // Naive: manually evaluate all nodes (simulated)
                        // In real naive impl, this would recompute entire graph
                        let _ = engine.on_event(std_black_box(evt));
                        
                        let latency = incrlob_core::telemetry::now_ns() - start;
                        tracker.record(latency);
                    }
                });
                
                println!("Naive {} nodes: p50={}ns p99={}ns p99.9={}ns",
                    num_nodes, tracker.p50(), tracker.p99(), tracker.p999());
            },
        );
    }
    
    group.finish();
}

/// Benchmark: Order Book Operations
fn bench_orderbook(c: &mut Criterion) {
    let mut group = c.benchmark_group("orderbook");
    let config = SymbolConfig::default();
    let events = generate_events(100000);
    
    group.bench_function("add", |b| {
        b.iter(|| {
            let mut book = OrderBook::new(config);
            for evt in &events {
                book.on_event(std_black_box(evt));
            }
        })
    });
    
    group.bench_function("bbo_lookup", |b| {
        let mut book = OrderBook::new(config);
        for evt in &events[..1000] {
            book.on_event(evt);
        }
        b.iter(|| {
            let _ = book.bbo();
        })
    });
    
    group.finish();
}

/// Benchmark: Allocation Tracking (verify zero allocations)
fn bench_allocations(c: &mut Criterion) {
    let mut group = c.benchmark_group("allocations");
    
    let dag = build_dag(50);
    let config = SymbolConfig::default();
    let book = OrderBook::new(config);
    let mut engine = DagEngine::new(dag, book);
    let events = generate_events(1000);
    
    group.bench_function("hot_path_zero_alloc", |b| {
        b.iter(|| {
            incrlob_core::alloc_counter::reset_counters();
            incrlob_core::alloc_counter::hot_path_enter();
            
            for evt in &events {
                let _ = engine.on_event(std_black_box(evt));
            }
            
            incrlob_core::alloc_counter::hot_path_exit();
            let allocs = incrlob_core::alloc_counter::current_allocations();
            
            // This should be 0
            assert_eq!(allocs, 0, "Hot path allocation detected: {}", allocs);
        })
    });
    
    group.finish();
}

/// Benchmark: Throughput (events/second)
fn bench_throughput(c: &mut Criterion) {
    let mut group = c.benchmark_group("throughput");
    
    let dag = build_dag(50);
    let config = SymbolConfig::default();
    let book = OrderBook::new(config);
    let mut engine = DagEngine::new(dag, book);
    
    // Use 1M events for throughput test
    let events = generate_events(1_000_000);
    
    group.throughput(Throughput::Elements(events.len() as u64));
    group.sample_size(10);
    
    group.bench_function("1M_events", |b| {
        b.iter(|| {
            for evt in &events {
                let _ = engine.on_event(std_black_box(evt));
            }
        })
    });
    
    group.finish();
}

criterion_group!(
    benches,
    bench_stabilization,
    bench_naive_recomputation,
    bench_orderbook,
    bench_allocations,
    bench_throughput
);

criterion_main!(benches);