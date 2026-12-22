//! PyO3 Bindings for IncrLOB Python DSL
//!
//! Exposes the DagBuilder, NodeId, InputSignal, and compilation to Python.

use incrlob_core::dag::{DagBuilder, NodeId, InputSignal, NodeOp, CompiledDag};
use incrlob_core::orderbook::{OrderBook, SymbolConfig};
use incrlob_core::events::{MarketEvent, EventType, Side, Exchange};
use incrlob_core::telemetry::TelemetrySnapshot;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyModule};
use std::collections::HashMap;

/// Python wrapper for NodeId
#[pyclass]
#[derive(Clone, Copy)]
struct PyNodeId {
    inner: NodeId,
}

#[pymethods]
impl PyNodeId {
    #[new]
    fn new(index: u32) -> Self {
        Self { inner: NodeId(index) }
    }

    #[getter]
    fn index(&self) -> u32 {
        self.inner.0
    }

    fn __repr__(&self) -> String {
        format!("NodeId({})", self.inner.0)
    }
}

/// Python wrapper for InputSignal enum
#[pyclass(eq, eq_int)]
#[derive(Clone, Copy, PartialEq)]
enum PyInputSignal {
    BestBidPrice = 0,
    BestBidQty = 1,
    BestAskPrice = 2,
    BestAskQty = 3,
    BidDepth5 = 4,
    AskDepth5 = 5,
    Spread = 6,
    MidPrice = 7,
    OBI = 8,
    LastTradePrice = 9,
    LastTradeQty = 10,
}

impl From<PyInputSignal> for InputSignal {
    fn from(s: PyInputSignal) -> Self {
        match s {
            PyInputSignal::BestBidPrice => InputSignal::BestBidPrice,
            PyInputSignal::BestBidQty => InputSignal::BestBidQty,
            PyInputSignal::BestAskPrice => InputSignal::BestAskPrice,
            PyInputSignal::BestAskQty => InputSignal::BestAskQty,
            PyInputSignal::BidDepth5 => InputSignal::BidDepth5,
            PyInputSignal::AskDepth5 => InputSignal::AskDepth5,
            PyInputSignal::Spread => InputSignal::Spread,
            PyInputSignal::MidPrice => InputSignal::MidPrice,
            PyInputSignal::OBI => InputSignal::OBI,
            PyInputSignal::LastTradePrice => InputSignal::LastTradePrice,
            PyInputSignal::LastTradeQty => InputSignal::LastTradeQty,
        }
    }
}

/// Python wrapper for SymbolConfig
#[pyclass]
struct PySymbolConfig {
    inner: SymbolConfig,
}

#[pymethods]
impl PySymbolConfig {
    #[new]
    #[pyo3(signature = (tick_size=0.01, lot_size=0.001, price_offset=5000000))]
    fn new(tick_size: f64, lot_size: f64, price_offset: i64) -> Self {
        Self {
            inner: SymbolConfig {
                tick_size,
                lot_size,
                price_offset,
            },
        }
    }

    #[getter]
    fn tick_size(&self) -> f64 {
        self.inner.tick_size
    }

    #[getter]
    fn lot_size(&self) -> f64 {
        self.inner.lot_size
    }

    #[getter]
    fn price_offset(&self) -> i64 {
        self.inner.price_offset
    }
}

/// Python wrapper for DagBuilder
#[pyclass]
struct PyGraph {
    builder: DagBuilder,
    node_names: HashMap<NodeId, String>,
}

#[pymethods]
impl PyGraph {
    #[new]
    fn new() -> Self {
        Self {
            builder: DagBuilder::new(),
            node_names: HashMap::new(),
        }
    }

    fn input(&mut self, signal: PyInputSignal, name: &str) -> PyNodeId {
        let node = self.builder.input(signal.into(), name);
        self.node_names.insert(node, name.to_string());
        PyNodeId { inner: node }
    }

    fn constant(&mut self, value: f64, name: &str) -> PyNodeId {
        let node = self.builder.constant(value, name);
        self.node_names.insert(node, name.to_string());
        PyNodeId { inner: node }
    }

    // Arithmetic
    fn add(&mut self, a: PyNodeId, b: PyNodeId, name: &str) -> PyNodeId {
        let node = self.builder.add(a.inner, b.inner, name);
        self.node_names.insert(node, name.to_string());
        PyNodeId { inner: node }
    }

    fn sub(&mut self, a: PyNodeId, b: PyNodeId, name: &str) -> PyNodeId {
        let node = self.builder.sub(a.inner, b.inner, name);
        self.node_names.insert(node, name.to_string());
        PyNodeId { inner: node }
    }

    fn mul(&mut self, a: PyNodeId, b: PyNodeId, name: &str) -> PyNodeId {
        let node = self.builder.mul(a.inner, b.inner, name);
        self.node_names.insert(node, name.to_string());
        PyNodeId { inner: node }
    }

    fn div(&mut self, a: PyNodeId, b: PyNodeId, name: &str) -> PyNodeId {
        let node = self.builder.div(a.inner, b.inner, name);
        self.node_names.insert(node, name.to_string());
        PyNodeId { inner: node }
    }

    // Unary
    fn abs(&mut self, a: PyNodeId, name: &str) -> PyNodeId {
        let node = self.builder.abs(a.inner, name);
        self.node_names.insert(node, name.to_string());
        PyNodeId { inner: node }
    }

    fn log(&mut self, a: PyNodeId, name: &str) -> PyNodeId {
        let node = self.builder.log(a.inner, name);
        self.node_names.insert(node, name.to_string());
        PyNodeId { inner: node }
    }

    fn neg(&mut self, a: PyNodeId, name: &str) -> PyNodeId {
        let node = self.builder.neg(a.inner, name);
        self.node_names.insert(node, name.to_string());
        PyNodeId { inner: node }
    }

    // Stateful
    fn ema(&mut self, input: PyNodeId, alpha: f64, name: &str) -> PyNodeId {
        let node = self.builder.ema(input.inner, alpha, name);
        self.node_names.insert(node, name.to_string());
        PyNodeId { inner: node }
    }

    fn rolling_sum(&mut self, input: PyNodeId, window: usize, name: &str) -> PyNodeId {
        let node = self.builder.rolling_sum(input.inner, window, name);
        self.node_names.insert(node, name.to_string());
        PyNodeId { inner: node }
    }

    fn rolling_mean(&mut self, input: PyNodeId, window: usize, name: &str) -> PyNodeId {
        let node = self.builder.rolling_mean(input.inner, window, name);
        self.node_names.insert(node, name.to_string());
        PyNodeId { inner: node }
    }

    fn vwap(&mut self, price: PyNodeId, qty: PyNodeId, window: usize, name: &str) -> PyNodeId {
        let node = self.builder.vwap(price.inner, qty.inner, window, name);
        self.node_names.insert(node, name.to_string());
        PyNodeId { inner: node }
    }

    // Conditional
    fn clamp(&mut self, input: PyNodeId, min: f64, max: f64, name: &str) -> PyNodeId {
        let node = self.builder.clamp(input.inner, min, max, name);
        self.node_names.insert(node, name.to_string());
        PyNodeId { inner: node }
    }

    fn if_gt(&mut self, a: PyNodeId, b: PyNodeId, x: PyNodeId, y: PyNodeId, name: &str) -> PyNodeId {
        let node = self.builder.if_gt(a.inner, b.inner, x.inner, y.inner, name);
        self.node_names.insert(node, name.to_string());
        PyNodeId { inner: node }
    }

    // Output registration
    fn output(&mut self, name: &str, node: PyNodeId, cutoff: f64) {
        self.builder.output(name, node.inner, cutoff);
    }

    // Compile to engine
    fn compile(&mut self) -> PyCompiledDag {
        let dag = self.builder.compile();
        PyCompiledDag { inner: dag }
    }
}

/// Compiled DAG ready for execution
#[pyclass]
struct PyCompiledDag {
    inner: CompiledDag,
}

#[pymethods]
impl PyCompiledDag {
    fn num_nodes(&self) -> usize {
        self.inner.num_nodes
    }

    fn max_height(&self) -> u16 {
        self.inner.max_height
    }

    fn output_count(&self) -> usize {
        self.inner.output_nodes.len()
    }
}

/// Python wrapper for OrderBook
#[pyclass]
struct PyOrderBook {
    inner: OrderBook,
}

#[pymethods]
impl PyOrderBook {
    #[new]
    #[pyo3(signature = (config=None))]
    fn new(config: Option<PySymbolConfig>) -> Self {
        let inner = config.map(|c| OrderBook::new(c.inner)).unwrap_or_default();
        Self { inner }
    }

    fn on_event(&mut self, event: PyMarketEvent) -> u32 {
        self.inner.on_event(&event.inner)
    }

    fn bbo(&self) -> PyBboSnapshot {
        PyBboSnapshot { inner: self.inner.bbo() }
    }

    fn mid_price(&self) -> f64 {
        self.inner.mid_price_f64()
    }

    fn spread(&self) -> f64 {
        self.inner.spread_f64()
    }

    fn obi(&self) -> f64 {
        self.inner.obi()
    }

    fn last_trade_price(&self) -> f64 {
        self.inner.last_trade_price_f64()
    }

    fn last_trade_qty(&self) -> f64 {
        self.inner.last_trade_qty_f64()
    }

    fn sequence(&self) -> u64 {
        self.inner.sequence()
    }
}

impl Default for PyOrderBook {
    fn default() -> Self {
        Self {
            inner: OrderBook::new(SymbolConfig::default()),
        }
    }
}

/// Python wrapper for MarketEvent
#[pyclass]
struct PyMarketEvent {
    inner: MarketEvent,
}

#[pymethods]
impl PyMarketEvent {
    #[new]
    #[pyo3(signature = (exchange_ts_ns, order_id, price_ticks, qty_lots, event_type, side, exchange, symbol_id=0, sequence=0))]
    fn new(
        exchange_ts_ns: u64,
        order_id: u64,
        price_ticks: i64,
        qty_lots: u64,
        event_type: u8,
        side: u8,
        exchange: u8,
        symbol_id: u16,
        sequence: u64,
    ) -> Self {
        Self {
            inner: MarketEvent {
                exchange_ts_ns,
                ingest_ts_ns: 0,
                order_id,
                price_ticks,
                qty_lots,
                event_type: match event_type {
                    0 => EventType::Add,
                    1 => EventType::Modify,
                    2 => EventType::Cancel,
                    3 => EventType::Trade,
                    4 => EventType::Snapshot,
                    _ => EventType::Add,
                },
                side: match side {
                    0 => Side::Bid,
                    1 => Side::Ask,
                    _ => Side::Bid,
                },
                exchange: match exchange {
                    0 => Exchange::Binance,
                    1 => Exchange::Coinbase,
                    _ => Exchange::Synthetic,
                },
                symbol_id,
                sequence,
                _padding: [0; 22],
            }
        }
    }

    #[staticmethod]
    fn synthetic(price_ticks: i64, qty_lots: u64, event_type: u8, side: u8) -> Self {
        let inner = match (event_type, side) {
            (3, _) => MarketEvent::synthetic(price_ticks, qty_lots, EventType::Trade, if side == 0 { Side::Bid } else { Side::Ask }),
            _ => MarketEvent::synthetic(price_ticks, qty_lots, 
                match event_type {
                    0 => EventType::Add,
                    1 => EventType::Modify,
                    2 => EventType::Cancel,
                    _ => EventType::Add,
                },
                if side == 0 { Side::Bid } else { Side::Ask }
            ),
        };
        Self { inner }
    }

    #[getter]
    fn price_ticks(&self) -> i64 {
        self.inner.price_ticks
    }

    #[getter]
    fn qty_lots(&self) -> u64 {
        self.inner.qty_lots
    }

    #[getter]
    fn event_type(&self) -> u8 {
        self.inner.event_type as u8
    }

    #[getter]
    fn side(&self) -> u8 {
        self.inner.side as u8
    }
}

/// Python wrapper for BboSnapshot
#[pyclass]
struct PyBboSnapshot {
    inner: incrlob_core::orderbook::BboSnapshot,
}

#[pymethods]
impl PyBboSnapshot {
    #[getter]
    fn bid_price(&self) -> f64 {
        self.inner.bid_price_ticks as f64 * 0.01 // Default tick size
    }

    #[getter]
    fn bid_qty(&self) -> f64 {
        self.inner.bid_qty_lots as f64 * 0.001
    }

    #[getter]
    fn ask_price(&self) -> f64 {
        self.inner.ask_price_ticks as f64 * 0.01
    }

    #[getter]
    fn ask_qty(&self) -> f64 {
        self.inner.ask_qty_lots as f64 * 0.001
    }

    #[getter]
    fn spread(&self) -> f64 {
        self.inner.spread_ticks as f64 * 0.01
    }

    #[getter]
    fn mid_price(&self) -> f64 {
        self.inner.mid_price_ticks as f64 * 0.01
    }
}

/// Python wrapper for DagEngine
#[pyclass]
struct PyDagEngine {
    engine: incrlob_core::dag::DagEngine,
}

#[pymethods]
impl PyDagEngine {
    #[new]
    fn new(dag: PyCompiledDag, book: PyOrderBook) -> Self {
        Self {
            engine: incrlob_core::dag::DagEngine::new(dag.inner, book.inner),
        }
    }

    fn on_event(&mut self, event: PyMarketEvent) -> Vec<f64> {
        self.engine.on_event(&event.inner)
    }

    fn bbo(&self) -> PyBboSnapshot {
        PyBboSnapshot { inner: self.engine.bbo() }
    }

    fn tick_count(&self) -> u64 {
        self.engine.tick_count()
    }

    fn avg_latency_ns(&self) -> u64 {
        self.engine.avg_latency_ns()
    }

    fn stats(&self) -> PyStabilizationStats {
        let s = self.engine.stats();
        PyStabilizationStats {
            nodes_processed: s.nodes_processed,
            nodes_skipped_cutoff: s.nodes_skipped_cutoff,
            max_height_reached: s.max_height_reached,
        }
    }
}

/// Stabilization stats for Python
#[pyclass]
struct PyStabilizationStats {
    nodes_processed: usize,
    nodes_skipped_cutoff: usize,
    max_height_reached: usize,
}

#[pymethods]
impl PyStabilizationStats {
    #[getter]
    fn nodes_processed(&self) -> usize {
        self.nodes_processed
    }

    #[getter]
    fn nodes_skipped_cutoff(&self) -> usize {
        self.nodes_skipped_cutoff
    }

    #[getter]
    fn max_height_reached(&self) -> usize {
        self.max_height_reached
    }
}

/// Module definition
#[pymodule]
fn incrlob(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PyGraph>()?;
    m.add_class::<PyNodeId>()?;
    m.add_class::<PyInputSignal>()?;
    m.add_class::<PySymbolConfig>()?;
    m.add_class::<PyCompiledDag>()?;
    m.add_class::<PyOrderBook>()?;
    m.add_class::<PyMarketEvent>()?;
    m.add_class::<PyBboSnapshot>()?;
    m.add_class::<PyDagEngine>()?;
    m.add_class::<PyStabilizationStats>()?;
    
    // Constants
    m.add("EventType_Add", 0)?;
    m.add("EventType_Modify", 1)?;
    m.add("EventType_Cancel", 2)?;
    m.add("EventType_Trade", 3)?;
    m.add("EventType_Snapshot", 4)?;
    
    m.add("Side_Bid", 0)?;
    m.add("Side_Ask", 1)?;
    
    m.add("Exchange_Binance", 0)?;
    m.add("Exchange_Coinbase", 1)?;
    m.add("Exchange_Synthetic", 255)?;
    
    Ok(())
}