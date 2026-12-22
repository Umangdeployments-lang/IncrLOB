# Product Requirements Document (PRD): IncrLOB
**Project Name:** IncrLOB — Event-Driven Incremental Feature Compiler for L3 Order Books  
**Target Audience:** Quantitative Trading Engineering Teams (Jane Street SWE / Quant Dev), Systems Engineers, and Quantitative Researchers  
**Version:** 1.0  

---

## 1. Executive Summary & Problem Statement

In high-frequency quantitative trading, researchers constantly invent new stateful microstructure features (e.g., rolling trade-to-mid divergence, exponentially weighted order-book imbalance, cancel-to-fill ratios) to feed into real-time ML inference models.

In naive systems, this creates a severe **Research-to-Production Gap**:
1. **Latency & Allocation Cliff:** Recomputing feature vectors from scratch on every market tick (add/cancel/modify/trade) wastes CPU cycles and triggers heap allocations, causing tail-latency spikes ($p99.9$).
2. **Engineering Bottleneck:** Every time a researcher tweaks a feature in Python, a systems engineer must manually rewrite and optimize it in C++/OCaml/Rust.

**IncrLOB** solves this by decoupling *feature definition* from *incremental execution*. Researchers define complex, stateful features in a declarative Python DSL. At startup, IncrLOB compiles those definitions into a static **Incremental Dependency DAG** inside a zero-allocation Rust engine. When a live market-data event arrives, **only the affected nodes** recompute in topological order with $0$ heap allocations on the hot path.

---

## 2. Goals & Non-Goals

### Primary Goals
* **Zero-Allocation Hot Path:** Guarantee exactly $0$ heap allocations per market event during steady-state tick processing, verified via a custom tracking allocator.
* **Sub-Microsecond Incremental Stabilization:** Achieve median ($p50$) DAG stabilization latency $< 1\,\mu\text{s}$ and $p99.9 < 5\,\mu\text{s}$ for a 50-node feature graph.
* **Declarative Researcher DSL:** Allow researchers to compose stateful, windowed, and algebraic features in Python without writing systems code.
* **Cutoff Semantics:** Prevent unnecessary downstream recomputation when an intermediate node's value does not change beyond a defined tolerance $\epsilon$.
* **Live Observable Deployment:** Ship a deployed, real-time web dashboard streaming live crypto order-book features alongside live HDR latency histograms ($p50, p99, p99.9$) and allocation counters.

### Non-Goals
* Building a full order execution / matching exchange or live trading bot with real capital.
* Supporting arbitrary Turing-complete Python callbacks inside the hot path (all execution must compile down to native DAG operators).
* Kernel-bypass networking (DPDK/Solarflare) in v1—standard Linux sockets / WebSockets with careful buffer reuse are sufficient to prove the architecture.

---

## 3. Core Functional Requirements

| ID | Requirement | Description |
| :--- | :--- | :--- |
| **FR-1** | **Live & Replay Market Ingestion** | Ingest live L2/L3 order-book updates via WebSocket (Binance/Coinbase) and support deterministic offline replay from recorded binary tick files for reproducible benchmarking. |
| **FR-2** | **L3/L2 Order Book State** | Maintain an accurate in-memory order book supporting `Add`, `Modify`, `Cancel`, and `Trade` events, exposing Top-of-Book (BBO) and $N$-level depth snapshots. |
| **FR-3** | **Python Feature DSL** | Provide a typed Python API to declare inputs (e.g., `best_bid`, `best_ask`, `trade_volume`), stateful operators (`ema`, `rolling_sum`, `vwap`), and algebraic combinators (`+`, `-`, `*`, `/`). |
| **FR-4** | **Static DAG Compilation** | Compile the Python AST into a validated, acyclic execution graph (IR) serialized to the Rust engine before the event loop starts. Reject cycles and type mismatches at compile time. |
| **FR-5** | **Incremental Stabilization** | Propagate dirty flags from modified leaf inputs through a height-ordered min-heap so each affected node recomputes at most once per market tick. |
| **FR-6** | **Real-Time Inference Sink** | Feed the stabilized feature vector into a lightweight, zero-allocation linear/MLP inference model (e.g., predicting short-term mid-price direction). |
| **FR-7** | **Telemetry & Web Dashboard** | Stream real-time feature values, DAG node recomputation heatmaps, $p50/p99/p99.9$ latency histograms, and hot-path allocation counts to a deployed web UI. |

---

## 4. Non-Functional Requirements & SLAs

* **Determinism:** Replaying the same binary tick log must produce bit-for-bit identical feature vectors and model predictions.
* **Memory Safety & Predictability:** All ring buffers, DAG node arenas, and order-book pools must be pre-allocated at startup.
* **Benchmark Rigor:** Include an automated micro-benchmark suite comparing **IncrLOB (Incremental DAG)** vs. **Naive Full Recomputation** across varying graph sizes ($10, 50, 200$ nodes) and event sparsity.

---

## 5. Success Metrics (Recruiter Signal Checklist)

1. **Verifiable Performance Proof:** Public benchmark report showing $5\times$ to $20\times$ lower $p99$ latency vs. naive recomputation on sparse updates, with $0$ hot-path allocations.
2. **Live Public URL:** Anyone clicking the GitHub README can watch live market events flow through the compiled DAG in real time.
3. **Engineering Post-Mortem:** A clear, Jane-Street-style technical write-up detailing a real performance bottleneck (e.g., cache-line false sharing or branch misprediction) and how it was diagnosed and fixed.