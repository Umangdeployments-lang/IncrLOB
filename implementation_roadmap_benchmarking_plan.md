# Implementation Roadmap, Testing & Benchmarking Plan

## 1. Repository Structure

```text
incrlob/
├── crates/
│   ├── incrlob-core/        # Zero-alloc Order Book, DAG Engine, Bucket Queue
│   ├── incrlob-ingest/      # Binance/Coinbase WS client + Binary Replay reader
│   ├── incrlob-py/          # PyO3 bindings & Python DSL compiler
│   └── incrlob-server/      # Telemetry aggregator & WebSocket server
├── python/
│   └── incrlob/             # Python DSL package & example feature scripts
├── web/                     # Next.js / React Live Dashboard
├── benches/                 # Criterion & custom HDR latency benchmarks
└── docs/                    # Architecture notes & Engineering Post-Mortem
```

---

## 2. 4-Week Execution Roadmap

### Week 1: Core Engine & Zero-Allocation Proof
* **Deliverables:**
  * Implement `MarketEvent` (64-byte aligned) and the in-memory L2/L3 Order Book.
  * Implement the contiguous DAG Arena, CSR adjacency list, and Height-Ordered Bucket Queue.
  * Implement the custom `TrackingAllocator` and write an integration test asserting `hot_path_allocations == 0` over 1,000,000 replayed ticks.

### Week 2: Python DSL (`PyO3`) & Operators
* **Deliverables:**
  * Build the Python AST builder (`Graph`, `Input`, `ema`, `rolling_sum`, `vwap`).
  * Implement CSE (Common Subexpression Elimination), cycle detection, and topological height assignment.
  * Connect Python to Rust via `PyO3` so a Python script compiles and runs a live Rust engine.
  * Add a lightweight zero-allocation linear inference sink.

### Week 3: Live Ingestion, Benchmarks & Optimization
* **Deliverables:**
  * Build the Binance/Coinbase WebSocket ingester + deterministic binary tick recorder/replayer.
  * Run head-to-head benchmarks: **IncrLOB (Incremental + Cutoff)** vs. **Naive Full Recomputation** across 10, 50, and 200 feature nodes.
  * Profile with `perf` / `flamegraph` to eliminate cache misses and branch mispredictions.

### Week 4: Live Web Dashboard & Engineering Post-Mortem
* **Deliverables:**
  * Build and deploy the live dashboard (Rust backend on Fly.io/Railway + React frontend on Vercel) displaying:
    1. Live Top-of-Book & Feature Stream.
    2. Interactive DAG visualization highlighting which nodes recomputed on the latest tick.
    3. Live $p50 / p99 / p99.9$ latency histograms and `0 allocs/tick` badge.
  * Publish a technical blog post / README post-mortem documenting the architecture, benchmark numbers, and one deep-dive performance bug you solved.

---

## 3. Rigorous Testing Strategy

1. **Property-Based Differential Testing (`proptest`):**
   * Generate random DAG topologies and random sequences of 10,000 market events.
   * Assert that `IncrLOB` produces results within $10^{-12}$ of a simple, brute-force full-recomputation reference engine on every single tick.
2. **Allocation Regression Test:**
   * CI fails if any PR introduces even a single heap allocation during `engine.on_event()`.
3. **Determinism Test:**
   * Replay a recorded 100,000-tick binary file twice and assert identical SHA-256 hashes of the output feature stream.

---

## 4. Benchmark Suite Specification

To make your results undeniable to Jane Street engineers, measure and publish these exact metrics:

| Metric | Measurement Method | Target |
| :--- | :--- | :--- |
| **Stabilization Latency ($p50 / p99 / p99.9$)** | `hdrhistogram` using `CLOCK_MONOTONIC` / `rdtsc` over 1M ticks | $p50 < 1\,\mu\text{s}$, $p99.9 < 5\,\mu\text{s}$ |
| **Throughput (Events/sec)** | Sustained single-core replay rate | $> 1,000,000\text{ events/sec}$ |
| **Hot-Path Heap Allocations** | Custom `GlobalAlloc` atomic counter | Exactly `0` |
| **Incremental Speedup Factor** | Latency ratio vs. naive recomputation on 200-node DAG | $> 10\times$ on sparse ticks |