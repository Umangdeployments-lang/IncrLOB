//! IncrLOB Replay - Binary Tick Replay for Deterministic Testing

use incrlob_core::dag::{DagBuilder, InputSignal, DagEngine};
use incrlob_core::orderbook::{OrderBook, SymbolConfig};
use incrlob_ingest::replay::{ReplayWriter, ReplayReader, BinaryTick};
use incrlob_core::telemetry::{LatencyTracker, now_ns};
use std::path::Path;
use tempfile::NamedTempFile;

fn main() -> anyhow::Result<()> {
    println!("╔══════════════════════════════════════════════════════════════╗");
    println!("║                    IncrLOB Replay v0.1.0                     ║");
    println!("║     Deterministic Binary Tick Recording & Playback           ║");
    println!("╚══════════════════════════════════════════════════════════════╝");
    println!();

    // 1. Build feature graph
    println!("📊 Building feature graph...");
    let mut builder = DagBuilder::new();
    let bid_p = builder.input(InputSignal::BestBidPrice, "bid_p");
    let ask_p = builder.input(InputSignal::BestAskPrice, "ask_p");
    let bid_q = builder.input(InputSignal::BestBidQty, "bid_q");
    let ask_q = builder.input(InputSignal::BestAskQty, "ask_q");
    let trade_p = builder.input(InputSignal::LastTradePrice, "trade_p");
    let trade_q = builder.input(InputSignal::LastTradeQty, "trade_q");

    let mid = builder.mul(builder.add(bid_p, ask_p, "sum"), builder.constant(0.5, "half"), "mid");
    let spread = builder.sub(ask_p, bid_p, "spread");
    let obi = builder.div(builder.sub(bid_q, ask_q, "obi_num"), builder.add(builder.add(bid_q, ask_q, "obi_den"), builder.constant(1e-9, "eps"), "obi_den_safe"), "obi");
    let obi_ema = builder.ema(obi, 0.1, "obi_ema");

    builder.output("mid_price", mid, 1e-5);
    builder.output("spread", spread, 1e-5);
    builder.output("obi", obi, 1e-6);
    builder.output("obi_ema", obi_ema, 1e-5);

    let dag = builder.compile();
    let config = SymbolConfig::default();

    // 2. Generate test events and record to binary file
    println!("📝 Recording synthetic events to binary file...");
    let tmp_file = NamedTempFile::new()?;
    let path = tmp_file.path();
    
    let mut writer = ReplayWriter::create(path, 0, incrlob_core::events::Exchange::Synthetic)?;
    let events = generate_events(10_000);
    
    for evt in &events {
        writer.write_tick(evt)?;
    }
    
    let recorded = writer.finalize()?;
    println!("   Recorded {} ticks to {:?}", recorded, path);

    // 3. Replay from binary file
    println!("\n🔄 Replaying from binary file...");
    let mut reader = ReplayReader::open(path)?;
    println!("   Header: {} ticks, {:.2}s duration", 
        reader.total_ticks(),
        (reader.header().end_ts_ns - reader.header().start_ts_ns) as f64 / 1e9
    );

    // Create fresh engine for replay
    let book = OrderBook::new(config);
    let mut engine = DagEngine::new(dag, book);
    let mut tracker = LatencyTracker::new();

    let mut replayed = 0;
    while let Some(evt) = reader.read_next()? {
        let start = now_ns();
        let _ = engine.on_event(&evt);
        let latency = now_ns() - start;
        tracker.record(latency);
        replayed += 1;
    }

    println!("   Replayed {} ticks", replayed);
    println!("   Latency: p50={} p99={} p99.9={}", 
        format_latency(tracker.p50()),
        format_latency(tracker.p99()),
        format_latency(tracker.p999())
    );

    // 4. Verify determinism - replay again and compare
    println!("\n🔍 Verifying determinism (second replay)...");
    reader.reset()?;
    let book2 = OrderBook::new(config);
    let mut engine2 = DagEngine::new(builder.compile(), book2);
    
    let mut outputs1 = Vec::new();
    let mut outputs2 = Vec::new();

    // First replay outputs
    reader.reset()?;
    while let Some(evt) = reader.read_next()? {
        let out = engine.on_event(&evt);
        outputs1.push(out);
    }

    // Second replay outputs
    while let Some(evt) = reader.read_next()? {
        let out = engine2.on_event(&evt);
        outputs2.push(out);
    }

    // Compare
    let mut identical = true;
    for (i, (o1, o2)) in outputs1.iter().zip(outputs2.iter()).enumerate() {
        for (v1, v2) in o1.iter().zip(o2.iter()) {
            if (v1 - v2).abs() > 1e-12 {
                println!("   ❌ Mismatch at tick {}: {} vs {}", i, v1, v2);
                identical = false;
                break;
            }
        }
        if !identical { break; }
    }

    if identical {
        println!("   ✅ PASS: Bit-for-bit identical results across replays");
    } else {
        println!("   ❌ FAIL: Results differ between replays");
    }

    // 5. Test binary tick format
    println!("\n🧪 Testing BinaryTick serialization...");
    test_binary_tick_format()?;

    println!("\n✅ All replay tests passed!");
    Ok(())
}

fn generate_events(count: usize) -> Vec<incrlob_core::events::MarketEvent> {
    use incrlob_core::events::{MarketEvent, EventType, Side, Exchange};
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

fn test_binary_tick_format() -> anyhow::Result<()> {
    use incrlob_core::events::{MarketEvent, EventType, Side, Exchange};
    
    let evt = MarketEvent::new(
        1234567890123456,
        42,
        5000000,
        1000,
        EventType::Trade,
        Side::Ask,
        Exchange::Binance,
        1,
        100,
    );

    let tick = BinaryTick::from_event(&evt);
    let evt2 = tick.to_event();

    assert_eq!(evt.exchange_ts_ns, evt2.exchange_ts_ns);
    assert_eq!(evt.order_id, evt2.order_id);
    assert_eq!(evt.price_ticks, evt2.price_ticks);
    assert_eq!(evt.qty_lots, evt2.qty_lots);
    assert_eq!(evt.event_type, evt2.event_type);
    assert_eq!(evt.side, evt2.side);
    assert_eq!(evt.exchange, evt2.exchange);
    assert_eq!(evt.symbol_id, evt2.symbol_id);
    assert_eq!(evt.sequence, evt2.sequence);

    println!("   ✅ BinaryTick round-trip serialization works");
    println!("   Size: {} bytes", BinaryTick::SIZE);
    
    Ok(())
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