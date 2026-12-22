# System Architecture & Low-Latency Design: IncrLOB

## 1. High-Level Architecture

IncrLOB is strictly partitioned into two execution planes: the **Control Plane (Cold Path)** for graph compilation and telemetry, and the **Data Plane (Hot Path)** for deterministic, zero-allocation market-data processing.

```text
+-------------------------------------------------------------------------+
|                       CONTROL PLANE (Cold Path)                         |
|                                                                         |
|  [Python Researcher DSL] --(PyO3 / JSON IR)--> [DAG Compiler & Planner] |
|                                                        |                |
|                                         Pre-allocates Arena & Topology  |
+--------------------------------------------------------|----------------+
                                                         v
+-------------------------------------------------------------------------+
|                        DATA PLANE (Hot Path - Core 1)                   |
|                                                                         |
|  [Binance/Coinbase WS]                                                  |
|   or [Binary Replay]                                                    |
|          |                                                              |
|          v                                                              |
|  [Zero-Copy Parser] --> [L3/L2 Order Book] --> [Incremental DAG Engine] |
|                                                        |                |
|                                                        v                |
|                                               [Tiny Inference Sink]     |
|                                                        |                |
+--------------------------------------------------------|----------------+
                                                         |
                                    Lock-Free SPSC Ring Buffer (Non-Blocking)
                                                         |
                                                         v
+-------------------------------------------------------------------------+
|                     OBSERVABILITY PLANE (Core 2)                        |
|                                                                         |
|  [Telemetry Aggregator] --> [HDR Histogram] --> [WebSocket Server]      |
|                                                        |                |
|                                                        v                |
|                                             [Live Web Dashboard (UI)]   |
+-------------------------------------------------------------------------+
```

---

## 2. Threading & CPU Isolation Model

To prevent I/O, JSON serialization, or WebSocket clients from introducing jitter into the feature engine, IncrLOB uses a **Single-Writer, Lock-Free Pipeline**:

1. **Thread 1 — Ingest Thread:** Reads raw WebSocket frames from the network socket, parses them into fixed-size `MarketEvent` structs (64 bytes, cache-line aligned), and pushes them into a pre-allocated **SPSC (Single-Producer, Single-Consumer) Ring Buffer**.
2. **Thread 2 — Hot-Path Engine Thread (Pinned Core):** Polls the ingest ring buffer, updates the in-memory Order Book, runs **Incremental DAG Stabilization**, executes the inference model, and pushes a compact `TelemetrySnapshot` into an outbound SPSC ring buffer. **Zero locks, zero syscalls, zero heap allocations.**
3. **Thread 3 — Telemetry & Web Server Thread:** Drains the outbound ring buffer, updates HDR latency histograms, and broadcasts throttled updates (e.g., 20 Hz) to connected browser clients via WebSockets.

---

## 3. Memory Layout & Cache Optimization

### 3.1 Fixed-Size `MarketEvent` (64 Bytes)
Aligning events to a single x86-64 cache line prevents split-line loads and false sharing:
```rust
#[repr(C, align(64))]
pub struct MarketEvent {
    pub exchange_ts_ns: u64,
    pub ingest_ts_ns: u64,
    pub order_id: u64,
    pub price_ticks: i64,     // Fixed-point integer price (avoids float drift)
    pub qty_lots: u64,        // Fixed-point integer quantity
    pub event_type: u8,       // 0=Add, 1=Modify, 2=Cancel, 3=Trade
    pub side: u8,             // 0=Bid, 1=Ask
    pub _padding: [u8; 22],
}
```

### 3.2 Contiguous Arena for DAG Nodes (SoA vs. AoS)
Instead of heap-allocated trait objects (`Box<dyn Node>`) which cause pointer chasing and cache misses, all DAG nodes live in a flat, contiguous `Vec<Node>` allocated once at startup.
* **Node References:** Represented as compact `u32` indices (`NodeId(u32)`), not pointers.
* **Adjacency Lists:** Stored in a Compressed Sparse Row (CSR) flat array (`edges: Vec<NodeId>`, `edge_offsets: Vec<u32>`) so iterating over a node's dependents is a sequential memory scan.
* **Rolling Window Buffers:** Any stateful node (e.g., rolling sum over $N$ ticks) uses a pre-allocated fixed-size ring buffer slice inside a shared `f64` slab.

---

## 4. Order Book Design

For L2/L3 ingestion, the order book must support $O(1)$ BBO (Best Bid/Offer) lookups and fast price-level updates without dynamic allocation:
* **Price Indexing:** Prices are represented as integer ticks ($p \in \mathbb{Z}$).
* **Active Price Levels:** Stored in a pre-allocated flat array indexed by offset from a reference price (for tight spreads) with a fallback fixed-capacity intrusive B-Tree or sorted array for deep book levels.
* **Dirty Input Tracking:** When an event mutates the book, the book records *which* leaf signals actually changed (e.g., `BEST_BID_PRICE`, `BEST_BID_QTY`, `BID_DEPTH_5`, `LAST_TRADE_PRICE`). If a deep cancel at level 20 does not affect levels 1–5, **zero** level-1–5 DAG nodes are marked dirty.

---

## 5. Tech Stack Selection

| Component | Technology | Rationale |
| :--- | :--- | :--- |
| **Core Engine** | **Rust** (stable) | Zero-cost abstractions, deterministic memory layout, no GC pauses, first-class `PyO3` bindings. |
| **Researcher DSL** | **Python 3.11+ (`PyO3`)** | Native quant workflow; compiles Python expressions into static Rust DAGs. |
| **Lock-Free IPC** | `rtrb` or custom SPSC ring buffer | Wait-free message passing between ingest, engine, and telemetry threads. |
| **Latency Metrics** | `hdrhistogram` | Accurate tail latency ($p99, p99.9, p99.99$) without coordinated omission. |
| **Allocation Proof** | Custom `GlobalAlloc` wrapper | Atomic counter asserted to be `0` across the hot-path tick loop. |
| **Web Dashboard** | **Next.js / React + Tailwind + Canvas/ECharts** | Smooth 60fps rendering of live DAG recomputation heatmaps and latency distributions. |