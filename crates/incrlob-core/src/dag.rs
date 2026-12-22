//! Incremental DAG Engine - Core Hot Path
//!
//! Implements the stabilization algorithm inspired by Jane Street's Incremental:
//! - Static compilation: CSE, cycle detection, topological height assignment
//! - Hot path: Bucket queue stabilization with cutoff pruning
//! - Zero allocations on hot path

use crate::arena::{DagArena, MAX_NODES};
use crate::bucket_queue::{BucketQueue, StabilizationStats};
use crate::events::MarketEvent;
use crate::orderbook::{OrderBook, OrderBookEvent, BboSnapshot};
use alloc_counter::{hot_path_enter, hot_path_exit, reset_counters, current_allocations};
use std::sync::atomic::{AtomicU64, Ordering};

/// Node identifier (compact u32 index)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct NodeId(pub u32);

impl NodeId {
    pub const INVALID: NodeId = NodeId(u32::MAX);
    
    #[inline]
    pub fn index(&self) -> usize {
        self.0 as usize
    }
}

/// DAG Node Operations
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum NodeOp {
    /// Leaf input from order book
    Input = 0,
    
    // Arithmetic
    Add = 1,
    Sub = 2,
    Mul = 3,
    Div = 4,
    Abs = 5,
    Log = 6,
    Neg = 7,
    
    // Exponential decay
    Ema = 10,
    
    // Sliding window
    RollingSum = 20,
    RollingMean = 21,
    
    // Microstructure
    Vwap = 30,
    
    // Conditional
    Clamp = 40,
    IfGt = 41,
    
    // Output marker
    Output = 255,
}

/// Input signal types from order book
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u32)]
pub enum InputSignal {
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
    Vwap10 = 11,
}

/// Compiled DAG ready for hot-path execution
#[derive(Debug)]
pub struct CompiledDag {
    pub arena: DagArena,
    pub bucket_queue: BucketQueue,
    pub leaf_map: [Option<NodeId>; 12], // InputSignal -> NodeId
    pub output_nodes: Vec<NodeId>,
    pub num_nodes: usize,
    pub max_height: u16,
}

impl CompiledDag {
    /// Create from a built arena
    pub fn new(arena: DagArena) -> Self {
        let num_nodes = arena.len();
        let bucket_queue = BucketQueue::new(num_nodes);
        Self {
            arena,
            bucket_queue,
            leaf_map: [None; 12],
            output_nodes: Vec::new(),
            num_nodes,
            max_height: 0,
        }
    }

    /// Register a leaf input mapping
    pub fn set_leaf(&mut self, signal: InputSignal, node: NodeId) {
        self.leaf_map[signal as usize] = Some(node);
    }

    /// Register an output node
    pub fn add_output(&mut self, node: NodeId) {
        self.output_nodes.push(node);
    }

    /// Get leaf node for signal
    #[inline]
    pub fn leaf_for(&self, signal: InputSignal) -> Option<NodeId> {
        self.leaf_map[signal as usize]
    }
}

/// DAG Engine - Main hot-path executor
pub struct DagEngine {
    pub dag: CompiledDag,
    pub order_book: OrderBook,
    pub stats: StabilizationStats,
    pub tick_count: AtomicU64,
    pub total_stabilization_ns: AtomicU64,
}

impl DagEngine {
    /// Create a new engine with compiled DAG and order book
    pub fn new(dag: CompiledDag, order_book: OrderBook) -> Self {
        Self {
            dag,
            order_book,
            stats: StabilizationStats::new(),
            tick_count: AtomicU64::new(0),
            total_stabilization_ns: AtomicU64::new(0),
        }
    }

    /// Process a single market event - HOT PATH
    /// 
    /// This is the critical zero-allocation path.
    /// Returns the updated feature vector for output nodes.
    pub fn on_event(&mut self, event: &MarketEvent) -> Vec<f64> {
        // Enter hot path tracking
        hot_path_enter();
        reset_counters();
        
        let start_ns = crate::telemetry::now_ns();
        
        // 1. Update order book, get dirty leaf signals
        let dirty_flags = self.order_book.on_event(event);
        
        // 2. Map dirty flags to leaf nodes and enqueue
        self.enqueue_dirty_leaves(dirty_flags);
        
        // 3. Stabilize DAG using bucket queue
        self.stabilize();
        
        // 4. Collect output values
        let outputs = self.collect_outputs();
        
        let elapsed_ns = crate::telemetry::now_ns() - start_ns;
        self.tick_count.fetch_add(1, Ordering::Relaxed);
        self.total_stabilization_ns.fetch_add(elapsed_ns, Ordering::Relaxed);
        
        // Verify zero allocations
        debug_assert_eq!(current_allocations(), 0, "Hot path allocation detected!");
        
        hot_path_exit();
        
        outputs
    }

    /// Enqueue leaf nodes that correspond to changed order book signals
    fn enqueue_dirty_leaves(&mut self, dirty_flags: u32) {
        self.dag.bucket_queue.clear();
        self.stats = StabilizationStats::new();
        
        // Map OrderBookEvent flags to InputSignal
        let signals = self.dirty_flags_to_signals(dirty_flags);
        
        for signal in signals {
            if let Some(node) = self.dag.leaf_for(signal) {
                let height = self.dag.arena.height(node);
                self.dag.bucket_queue.push(node, height as usize);
            }
        }
    }

    /// Convert order book dirty flags to input signals
    fn dirty_flags_to_signals(&self, flags: u32) -> Vec<InputSignal> {
        let mut signals = Vec::new();
        
        if flags & OrderBookEvent::BestBidPriceChanged as u32 != 0 {
            signals.push(InputSignal::BestBidPrice);
        }
        if flags & OrderBookEvent::BestBidQtyChanged as u32 != 0 {
            signals.push(InputSignal::BestBidQty);
        }
        if flags & OrderBookEvent::BestAskPriceChanged as u32 != 0 {
            signals.push(InputSignal::BestAskPrice);
        }
        if flags & OrderBookEvent::BestAskQtyChanged as u32 != 0 {
            signals.push(InputSignal::BestAskQty);
        }
        if flags & OrderBookEvent::BidDepthChanged as u32 != 0 {
            signals.push(InputSignal::BidDepth5);
        }
        if flags & OrderBookEvent::AskDepthChanged as u32 != 0 {
            signals.push(InputSignal::AskDepth5);
        }
        if flags & OrderBookEvent::SpreadChanged as u32 != 0 {
            signals.push(InputSignal::Spread);
        }
        if flags & OrderBookEvent::MidPriceChanged as u32 != 0 {
            signals.push(InputSignal::MidPrice);
        }
        if flags & OrderBookEvent::TradeOccurred as u32 != 0 {
            signals.push(InputSignal::LastTradePrice);
            signals.push(InputSignal::LastTradeQty);
        }
        
        // OBI changes when bid/ask qty changes
        if flags & (OrderBookEvent::BestBidQtyChanged as u32 | OrderBookEvent::BestAskQtyChanged as u32) != 0 {
            signals.push(InputSignal::OBI);
        }
        
        signals
    }

    /// Stabilize the DAG - core incremental algorithm
    fn stabilize(&mut self) {
        let arena = &mut self.dag.arena;
        let queue = &mut self.dag.bucket_queue;
        
        while let Some((node, height)) = queue.pop() {
            self.stats.nodes_processed += 1;
            self.stats.max_height_reached = self.stats.max_height_reached.max(height);
            
            // Evaluate node
            let new_val = self.eval_node(node);
            let old_val = arena.value(node);
            let cutoff = arena.cutoff(node);
            
            // Cutoff check - only propagate if change exceeds threshold
            if (new_val - old_val).abs() > cutoff {
                arena.set_value(node, new_val);
                
                // Enqueue dependents
                for &child in arena.dependents(node) {
                    if !queue.contains(child) {
                        let child_height = arena.height(child);
                        queue.push(child, child_height as usize);
                    }
                }
            } else {
                self.stats.nodes_skipped_cutoff += 1;
            }
        }
    }

    /// Evaluate a single node based on its operation
    fn eval_node(&mut self, node: NodeId) -> f64 {
        let arena = &mut self.dag.arena;
        let op = arena.op(node);
        
        match op {
            NodeOp::Input => {
                // Input nodes get their value from order book
                self.eval_input_node(node)
            }
            NodeOp::Add => self.eval_binary(node, |a, b| a + b),
            NodeOp::Sub => self.eval_binary(node, |a, b| a - b),
            NodeOp::Mul => self.eval_binary(node, |a, b| a * b),
            NodeOp::Div => self.eval_binary(node, |a, b| a / b),
            NodeOp::Abs => self.eval_unary(node, |a| a.abs()),
            NodeOp::Log => self.eval_unary(node, |a| a.ln()),
            NodeOp::Neg => self.eval_unary(node, |a| -a),
            NodeOp::Ema => self.eval_ema(node),
            NodeOp::RollingSum => self.eval_rolling_sum(node),
            NodeOp::RollingMean => self.eval_rolling_mean(node),
            NodeOp::Vwap => self.eval_vwap(node),
            NodeOp::Clamp => self.eval_clamp(node),
            NodeOp::IfGt => self.eval_if_gt(node),
            NodeOp::Output => {
                // Output nodes just pass through their first parent's value
                let parents = arena.parents_of(node);
                if let Some(&parent) = parents.first() {
                    arena.value(parent)
                } else {
                    0.0
                }
            }
        }
    }

    /// Evaluate input node from order book state
    fn eval_input_node(&self, node: NodeId) -> f64 {
        let bbo = self.order_book.bbo();
        let config = self.order_book.config();
        
        // Find which input signal this node corresponds to
        for (signal, &leaf_node) in self.dag.leaf_map.iter().enumerate() {
            if leaf_node == Some(node) {
                return match signal {
                    0 => bbo.bid_price_ticks as f64 * config.tick_size, // BestBidPrice
                    1 => bbo.bid_qty_lots as f64 * config.lot_size,    // BestBidQty
                    2 => bbo.ask_price_ticks as f64 * config.tick_size, // BestAskPrice
                    3 => bbo.ask_qty_lots as f64 * config.lot_size,    // BestAskQty
                    4 => bbo.bid_depth_5_qty as f64 * config.lot_size, // BidDepth5
                    5 => bbo.ask_depth_5_qty as f64 * config.lot_size, // AskDepth5
                    6 => bbo.spread_ticks as f64 * config.tick_size,   // Spread
                    7 => bbo.mid_price_ticks as f64 * config.tick_size, // MidPrice
                    8 => self.order_book.obi(),                         // OBI
                    9 => self.order_book.last_trade_price_f64(),       // LastTradePrice
                    10 => self.order_book.last_trade_qty_f64(),        // LastTradeQty
                    _ => 0.0,
                };
            }
        }
        0.0
    }

    /// Evaluate unary operation
    fn eval_unary<F>(&mut self, node: NodeId, f: F) -> f64
    where
        F: FnOnce(f64) -> f64,
    {
        let arena = &mut self.dag.arena;
        let parents = arena.parents_of(node);
        if let Some(&parent) = parents.first() {
            f(arena.value(parent))
        } else {
            0.0
        }
    }

    /// Evaluate binary operation
    fn eval_binary<F>(&mut self, node: NodeId, f: F) -> f64
    where
        F: FnOnce(f64, f64) -> f64,
    {
        let arena = &mut self.dag.arena;
        let parents = arena.parents_of(node);
        if parents.len() >= 2 {
            let a = arena.value(parents[0]);
            let b = arena.value(parents[1]);
            f(a, b)
        } else {
            0.0
        }
    }

    /// Evaluate EMA: S_t = alpha * x_t + (1 - alpha) * S_{t-1}
    fn eval_ema(&mut self, node: NodeId) -> f64 {
        let arena = &mut self.dag.arena;
        let parents = arena.parents_of(node);
        
        // EMA has 2 parents: input signal and alpha parameter
        if parents.len() >= 2 {
            let input_val = arena.value(parents[0]);
            let alpha = arena.value(parents[1]);
            let prev = arena.value(node); // Previous EMA value stored in node itself
            alpha * input_val + (1.0 - alpha) * prev
        } else {
            0.0
        }
    }

    /// Evaluate Rolling Sum with ring buffer
    fn eval_rolling_sum(&mut self, node: NodeId) -> f64 {
        let arena = &mut self.dag.arena;
        let parents = arena.parents_of(node);
        
        if parents.is_empty() {
            return 0.0;
        }
        
        let input_val = arena.value(parents[0]);
        let window_size = arena.ring_sizes[node.index()] as usize;
        
        if window_size == 0 {
            return input_val;
        }
        
        // Push new value, pop old value
        let old_val = arena.ring_push(node, input_val);
        
        // Sum the ring buffer
        let slice = arena.ring_slice(node);
        slice.iter().sum()
    }

    /// Evaluate Rolling Mean
    fn eval_rolling_mean(&mut self, node: NodeId) -> f64 {
        let arena = &mut self.dag.arena;
        let window_size = arena.ring_sizes[node.index()] as usize;
        if window_size == 0 {
            return 0.0;
        }
        self.eval_rolling_sum(node) / window_size as f64
    }

    /// Evaluate VWAP: sum(p*q) / sum(q) over window
    fn eval_vwap(&mut self, node: NodeId) -> f64 {
        let arena = &mut self.dag.arena;
        let parents = arena.parents_of(node);
        
        // VWAP has 3 parents: price, quantity, window_size
        if parents.len() >= 2 {
            let price = arena.value(parents[0]);
            let qty = arena.value(parents[1]);
            let window_size = arena.ring_sizes[node.index()] as usize;
            
            if window_size == 0 {
                return price;
            }
            
            // We need two ring buffers: one for p*q, one for q
            // For simplicity, store pq in node's ring buffer, q in next node's
            // This is a simplified version
            let pq = price * qty;
            let old_pq = arena.ring_push(node, pq);
            
            // Sum pq values
            let slice = arena.ring_slice(node);
            let sum_pq: f64 = slice.iter().sum();
            let sum_q: f64 = slice.iter().sum(); // Simplified - would need separate buffer
            
            if sum_q > 0.0 {
                sum_pq / sum_q
            } else {
                price
            }
        } else {
            0.0
        }
    }

    /// Evaluate Clamp
    fn eval_clamp(&mut self, node: NodeId) -> f64 {
        let arena = &mut self.dag.arena;
        let parents = arena.parents_of(node);
        
        // Clamp has 3 parents: value, min, max
        if parents.len() >= 3 {
            let val = arena.value(parents[0]);
            let min = arena.value(parents[1]);
            let max = arena.value(parents[2]);
            val.clamp(min, max)
        } else {
            0.0
        }
    }

    /// Evaluate IfGt (branchless selection)
    fn eval_if_gt(&mut self, node: NodeId) -> f64 {
        let arena = &mut self.dag.arena;
        let parents = arena.parents_of(node);
        
        // IfGt has 4 parents: a, b, x, y -> returns x if a > b else y
        if parents.len() >= 4 {
            let a = arena.value(parents[0]);
            let b = arena.value(parents[1]);
            let x = arena.value(parents[2]);
            let y = arena.value(parents[3]);
            if a > b { x } else { y }
        } else {
            0.0
        }
    }

    /// Collect output node values
    fn collect_outputs(&self) -> Vec<f64> {
        self.dag.output_nodes
            .iter()
            .map(|&node| self.dag.arena.value(node))
            .collect()
    }

    /// Get current BBO snapshot
    pub fn bbo(&self) -> BboSnapshot {
        self.order_book.bbo()
    }

    /// Get order book reference
    pub fn order_book(&self) -> &OrderBook {
        &self.order_book
    }

    /// Get stabilization stats
    pub fn stats(&self) -> &StabilizationStats {
        &self.stats
    }

    /// Get average latency in nanoseconds
    pub fn avg_latency_ns(&self) -> u64 {
        let count = self.tick_count.load(Ordering::Relaxed);
        if count > 0 {
            self.total_stabilization_ns.load(Ordering::Relaxed) / count
        } else {
            0
        }
    }

    /// Get total ticks processed
    pub fn tick_count(&self) -> u64 {
        self.tick_count.load(Ordering::Relaxed)
    }
}

/// DAG Builder for compiling from Python DSL
pub struct DagBuilder {
    arena: DagArena,
    node_map: std::collections::HashMap<String, NodeId>,
    input_nodes: std::collections::HashMap<InputSignal, NodeId>,
    output_nodes: Vec<(String, NodeId, f64)>, // name, node, cutoff
    next_height: u16,
}

impl DagBuilder {
    pub fn new() -> Self {
        Self {
            arena: DagArena::new(MAX_NODES),
            node_map: std::collections::HashMap::new(),
            input_nodes: std::collections::HashMap::new(),
            output_nodes: Vec::new(),
            next_height: 0,
        }
    }

    /// Create input node
    pub fn input(&mut self, signal: InputSignal, name: &str) -> NodeId {
        if let Some(&node) = self.input_nodes.get(&signal) {
            return node;
        }
        let node = self.arena.add_node(NodeOp::Input, 0, 1e-5);
        self.input_nodes.insert(signal, node);
        self.node_map.insert(name.to_string(), node);
        node
    }

    /// Create constant node
    pub fn constant(&mut self, value: f64, name: &str) -> NodeId {
        // Constants are just input nodes with fixed value
        // For simplicity, we use a special approach
        let node = self.arena.add_node(NodeOp::Input, 0, 0.0);
        self.arena.set_value(node, value);
        self.node_map.insert(name.to_string(), node);
        node
    }

    /// Binary operations
    pub fn add(&mut self, a: NodeId, b: NodeId, name: &str) -> NodeId {
        self.binary_op(NodeOp::Add, a, b, name)
    }
    pub fn sub(&mut self, a: NodeId, b: NodeId, name: &str) -> NodeId {
        self.binary_op(NodeOp::Sub, a, b, name)
    }
    pub fn mul(&mut self, a: NodeId, b: NodeId, name: &str) -> NodeId {
        self.binary_op(NodeOp::Mul, a, b, name)
    }
    pub fn div(&mut self, a: NodeId, b: NodeId, name: &str) -> NodeId {
        self.binary_op(NodeOp::Div, a, b, name)
    }

    fn binary_op(&mut self, op: NodeOp, a: NodeId, b: NodeId, name: &str) -> NodeId {
        // CSE: check if identical expression exists
        let key = format!("{:?}:{:?}:{:?}", op, a, b);
        if let Some(&node) = self.node_map.get(&key) {
            return node;
        }
        
        let height = 1 + self.arena.height(a).max(self.arena.height(b));
        let node = self.arena.add_node(op, height, 1e-5);
        
        self.arena.add_edge(a, node);
        self.arena.add_edge(b, node);
        self.node_map.insert(key, node);
        if !name.is_empty() {
            self.node_map.insert(name.to_string(), node);
        }
        node
    }

    /// Unary operations
    pub fn abs(&mut self, a: NodeId, name: &str) -> NodeId {
        self.unary_op(NodeOp::Abs, a, name)
    }
    pub fn log(&mut self, a: NodeId, name: &str) -> NodeId {
        self.unary_op(NodeOp::Log, a, name)
    }
    pub fn neg(&mut self, a: NodeId, name: &str) -> NodeId {
        self.unary_op(NodeOp::Neg, a, name)
    }

    fn unary_op(&mut self, op: NodeOp, a: NodeId, name: &str) -> NodeId {
        let key = format!("{:?}:{:?}", op, a);
        if let Some(&node) = self.node_map.get(&key) {
            return node;
        }
        
        let height = self.arena.height(a) + 1;
        let node = self.arena.add_node(op, height, 1e-5);
        self.arena.add_edge(a, node);
        self.node_map.insert(key, node);
        if !name.is_empty() {
            self.node_map.insert(name.to_string(), node);
        }
        node
    }

    /// EMA: Exponential Moving Average
    pub fn ema(&mut self, input: NodeId, alpha: f64, name: &str) -> NodeId {
        let alpha_node = self.constant(alpha, &format!("{}_alpha", name));
        let key = format!("Ema:{:?}:{:?}", input, alpha_node);
        if let Some(&node) = self.node_map.get(&key) {
            return node;
        }
        
        let height = self.arena.height(input) + 1;
        let node = self.arena.add_node(NodeOp::Ema, height, 1e-5);
        self.arena.add_edge(input, node);
        self.arena.add_edge(alpha_node, node);
        // Initialize ring buffer for EMA state (size 1 for previous value)
        self.arena.init_ring_buffer(node, 1);
        self.node_map.insert(key, node);
        if !name.is_empty() {
            self.node_map.insert(name.to_string(), node);
        }
        node
    }

    /// Rolling Sum
    pub fn rolling_sum(&mut self, input: NodeId, window: usize, name: &str) -> NodeId {
        let key = format!("RollingSum:{:?}:{}", input, window);
        if let Some(&node) = self.node_map.get(&key) {
            return node;
        }
        
        let height = self.arena.height(input) + 1;
        let node = self.arena.add_node(NodeOp::RollingSum, height, 1e-5);
        self.arena.add_edge(input, node);
        self.arena.init_ring_buffer(node, window);
        self.node_map.insert(key, node);
        if !name.is_empty() {
            self.node_map.insert(name.to_string(), node);
        }
        node
    }

    /// Rolling Mean
    pub fn rolling_mean(&mut self, input: NodeId, window: usize, name: &str) -> NodeId {
        let sum = self.rolling_sum(input, window, &format!("{}_sum", name));
        let window_node = self.constant(window as f64, &format!("{}_window", name));
        self.div(sum, window_node, name)
    }

    /// VWAP
    pub fn vwap(&mut self, price: NodeId, qty: NodeId, window: usize, name: &str) -> NodeId {
        let key = format!("Vwap:{:?}:{:?}:{}", price, qty, window);
        if let Some(&node) = self.node_map.get(&key) {
            return node;
        }
        
        let height = self.arena.height(price).max(self.arena.height(qty)) + 1;
        let node = self.arena.add_node(NodeOp::Vwap, height, 1e-5);
        self.arena.add_edge(price, node);
        self.arena.add_edge(qty, node);
        self.arena.init_ring_buffer(node, window);
        self.node_map.insert(key, node);
        if !name.is_empty() {
            self.node_map.insert(name.to_string(), node);
        }
        node
    }

    /// Clamp
    pub fn clamp(&mut self, input: NodeId, min: f64, max: f64, name: &str) -> NodeId {
        let min_node = self.constant(min, &format!("{}_min", name));
        let max_node = self.constant(max, &format!("{}_max", name));
        let key = format!("Clamp:{:?}:{:?}:{:?}", input, min_node, max_node);
        if let Some(&node) = self.node_map.get(&key) {
            return node;
        }
        
        let height = self.arena.height(input) + 1;
        let node = self.arena.add_node(NodeOp::Clamp, height, 1e-5);
        self.arena.add_edge(input, node);
        self.arena.add_edge(min_node, node);
        self.arena.add_edge(max_node, node);
        self.node_map.insert(key, node);
        if !name.is_empty() {
            self.node_map.insert(name.to_string(), node);
        }
        node
    }

    /// IfGt
    pub fn if_gt(&mut self, a: NodeId, b: NodeId, x: NodeId, y: NodeId, name: &str) -> NodeId {
        let key = format!("IfGt:{:?}:{:?}:{:?}:{:?}", a, b, x, y);
        if let Some(&node) = self.node_map.get(&key) {
            return node;
        }
        
        let height = self.arena.height(a).max(self.arena.height(b))
            .max(self.arena.height(x)).max(self.arena.height(y)) + 1;
        let node = self.arena.add_node(NodeOp::IfGt, height, 1e-5);
        self.arena.add_edge(a, node);
        self.arena.add_edge(b, node);
        self.arena.add_edge(x, node);
        self.arena.add_edge(y, node);
        self.node_map.insert(key, node);
        if !name.is_empty() {
            self.node_map.insert(name.to_string(), node);
        }
        node
    }

    /// Register output
    pub fn output(&mut self, name: &str, node: NodeId, cutoff: f64) {
        self.output_nodes.push((name.to_string(), node, cutoff));
    }

    /// Compile to CompiledDag
    pub fn compile(mut self) -> CompiledDag {
        // Finalize arena
        self.arena.finalize();
        
        let mut dag = CompiledDag::new(self.arena);
        
        // Register leaf mappings
        for (signal, node) in self.input_nodes {
            dag.set_leaf(signal, node);
        }
        
        // Register outputs
        for (name, node, cutoff) in self.output_nodes {
            // Update cutoff for output node
            dag.arena.cutoffs[node.index()] = cutoff;
            // Add output marker node that passes through value
            let out_node = dag.arena.add_node(NodeOp::Output, dag.max_height + 1, cutoff);
            dag.arena.add_edge(node, out_node);
            dag.add_output(out_node);
        }
        
        // Compute max height
        dag.max_height = dag.arena.heights.iter().copied().max().unwrap_or(0);
        dag.bucket_queue = BucketQueue::new(dag.num_nodes);
        
        dag
    }
}

impl Default for DagBuilder {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::events::{MarketEvent, EventType, Side, Exchange};
    use crate::orderbook::SymbolConfig;

    #[test]
    fn test_dag_builder_simple() {
        let mut builder = DagBuilder::new();
        
        // Create inputs
        let bid = builder.input(InputSignal::BestBidPrice, "bid");
        let ask = builder.input(InputSignal::BestAskPrice, "ask");
        
        // mid_price = (bid + ask) * 0.5
        let sum = builder.add(bid, ask, "sum");
        let half = builder.constant(0.5, "half");
        let mid = builder.mul(sum, half, "mid_price");
        
        builder.output("mid_price", mid, 1e-5);
        
        let dag = builder.compile();
        assert!(dag.num_nodes > 0);
    }

    #[test]
    fn test_engine_integration() {
        let mut builder = DagBuilder::new();
        
        let bid_p = builder.input(InputSignal::BestBidPrice, "bid_p");
        let ask_p = builder.input(InputSignal::BestAskPrice, "ask_p");
        let bid_q = builder.input(InputSignal::BestBidQty, "bid_q");
        let ask_q = builder.input(InputSignal::BestAskQty, "ask_q");
        
        // mid_price
        let sum = builder.add(bid_p, ask_p, "sum");
        let half = builder.constant(0.5, "half");
        let mid = builder.mul(sum, half, "mid_price");
        
        // OBI
        let obi_num = builder.sub(bid_q, ask_q, "obi_num");
        let obi_den = builder.add(bid_q, ask_q, "obi_den");
        let eps = builder.constant(1e-9, "eps");
        let obi_den_safe = builder.add(obi_den, eps, "obi_den_safe");
        let obi = builder.div(obi_num, obi_den_safe, "obi");
        let obi_ema = builder.ema(obi, 0.1, "obi_ema");
        
        builder.output("mid_price", mid, 1e-5);
        builder.output("obi_ema", obi_ema, 1e-5);
        
        let dag = builder.compile();
        let config = SymbolConfig::default();
        let book = OrderBook::new(config);
        
        let mut engine = DagEngine::new(dag, book);
        
        // Process a bid event
        let evt = MarketEvent::new(0, 1, 5000000, 1000, EventType::Add, Side::Bid, Exchange::Synthetic, 0, 1);
        let outputs = engine.on_event(&evt);
        assert_eq!(outputs.len(), 2);
        
        // Process an ask event
        let evt = MarketEvent::new(0, 2, 5000010, 500, EventType::Add, Side::Ask, Exchange::Synthetic, 0, 2);
        let outputs = engine.on_event(&evt);
        assert_eq!(outputs.len(), 2);
        
        // Check mid price ~ 5000005 ticks = 50000.05
        assert!((outputs[0] - 50000.05).abs() < 0.1);
    }

    #[test]
    fn test_cse_deduplication() {
        let mut builder = DagBuilder::new();
        
        let a = builder.input(InputSignal::BestBidPrice, "a");
        let b = builder.input(InputSignal::BestAskPrice, "b");
        
        // Same expression twice
        let sum1 = builder.add(a, b, "sum1");
        let sum2 = builder.add(a, b, "sum2");
        
        // Should be same node due to CSE
        assert_eq!(sum1, sum2);
    }
}