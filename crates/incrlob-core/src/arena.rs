//! Contiguous Arena Allocation for DAG Nodes (SoA Layout)
//!
//! All DAG nodes live in flat, pre-allocated Vec<Node> with u32 indices.
//! No heap allocations after initialization - critical for zero-allocation hot path.

use crate::dag::{NodeId, NodeOp};
use crate::bucket_queue::MAX_HEIGHT;

/// Maximum number of nodes in a DAG
pub const MAX_NODES: usize = 10_000;
/// Maximum edges per node
pub const MAX_EDGES_PER_NODE: usize = 16;
/// Maximum window size for rolling operators
pub const MAX_WINDOW: usize = 10_000;

/// Node storage using Structure of Arrays (SoA) for cache efficiency
#[derive(Debug)]
pub struct DagArena {
    /// Node operation type
    pub ops: Vec<NodeOp>,
    /// Node heights (topological order)
    pub heights: Vec<u16>,
    /// Current values
    pub values: Vec<f64>,
    /// Previous values (for cutoff comparison)
    pub prev_values: Vec<f64>,
    /// Cutoff thresholds per node
    pub cutoffs: Vec<f64>,
    /// CSR adjacency: flat edge array
    pub edges: Vec<NodeId>,
    /// CSR offsets: start index in edges for each node
    pub edge_offsets: Vec<u32>,
    /// Edge counts per node
    pub edge_counts: Vec<u16>,
    /// Parent node indices (for reverse traversal if needed)
    pub parents: Vec<NodeId>,
    /// Parent counts
    pub parent_counts: Vec<u16>,
    /// Number of active nodes
    pub node_count: usize,
    /// Number of active edges
    pub edge_count: usize,
    /// Ring buffers for stateful nodes (EMA, Rolling, VWAP)
    /// Each stateful node gets a slice of this buffer
    pub ring_buffer: Vec<f64>,
    /// Ring buffer head positions per node
    pub ring_heads: Vec<u32>,
    /// Ring buffer sizes per node
    pub ring_sizes: Vec<u32>,
    /// Ring buffer start offsets per node
    pub ring_offsets: Vec<u32>,
}

impl DagArena {
    /// Create a new arena with pre-allocated capacity
    pub fn new(capacity: usize) -> Self {
        let capacity = capacity.max(MAX_NODES);
        Self {
            ops: Vec::with_capacity(capacity),
            heights: Vec::with_capacity(capacity),
            values: Vec::with_capacity(capacity),
            prev_values: Vec::with_capacity(capacity),
            cutoffs: Vec::with_capacity(capacity),
            edges: Vec::with_capacity(capacity * MAX_EDGES_PER_NODE),
            edge_offsets: Vec::with_capacity(capacity + 1),
            edge_counts: Vec::with_capacity(capacity),
            parents: Vec::with_capacity(capacity * 4),
            parent_counts: Vec::with_capacity(capacity),
            node_count: 0,
            edge_count: 0,
            ring_buffer: Vec::with_capacity(capacity * 100), // Generous for rolling windows
            ring_heads: Vec::with_capacity(capacity),
            ring_sizes: Vec::with_capacity(capacity),
            ring_offsets: Vec::with_capacity(capacity),
        }
    }

    /// Add a node and return its NodeId
    pub fn add_node(&mut self, op: NodeOp, height: u16, cutoff: f64) -> NodeId {
        let id = NodeId(self.node_count as u32);
        self.ops.push(op);
        self.heights.push(height);
        self.values.push(0.0);
        self.prev_values.push(0.0);
        self.cutoffs.push(cutoff);
        self.edge_offsets.push(self.edge_count as u32);
        self.edge_counts.push(0);
        self.parent_counts.push(0);
        self.ring_heads.push(0);
        self.ring_sizes.push(0);
        self.ring_offsets.push(self.ring_buffer.len() as u32);
        self.node_count += 1;
        id
    }

    /// Add an edge from parent to child
    pub fn add_edge(&mut self, parent: NodeId, child: NodeId) {
        let p = parent.0 as usize;
        let c = child.0 as usize;
        
        // Add to child's parent list
        if self.parent_counts[c] < 4 {
            // Store parent in a compact way - we'll use a separate parents array
            // For now, push to parents vec
            self.parents.push(parent);
            self.parent_counts[c] += 1;
        }
        
        // Add to parent's edge list (CSR)
        self.edges.push(child);
        self.edge_counts[p] += 1;
        self.edge_count += 1;
    }

    /// Finalize CSR structure after all edges added
    pub fn finalize(&mut self) {
        // Build edge_offsets from edge_counts
        let mut offset = 0u32;
        for i in 0..self.node_count {
            self.edge_offsets[i] = offset;
            offset += self.edge_counts[i] as u32;
        }
        self.edge_offsets[self.node_count] = offset;
        
        // Rebuild edges in CSR order (already in order if added correctly)
        // This is a placeholder - full CSR build would reorder edges
    }

    /// Get dependents (children) of a node
    #[inline]
    pub fn dependents(&self, node: NodeId) -> &[NodeId] {
        let idx = node.0 as usize;
        let start = self.edge_offsets[idx] as usize;
        let end = start + self.edge_counts[idx] as usize;
        &self.edges[start..end]
    }

    /// Get parents of a node
    #[inline]
    pub fn parents_of(&self, node: NodeId) -> &[NodeId] {
        // Parents are stored contiguously per node
        let idx = node.0 as usize;
        let mut start = 0;
        for i in 0..idx {
            start += self.parent_counts[i] as usize;
        }
        let end = start + self.parent_counts[idx] as usize;
        &self.parents[start..end]
    }

    /// Get node height
    #[inline]
    pub fn height(&self, node: NodeId) -> u16 {
        self.heights[node.0 as usize]
    }

    /// Get node operation
    #[inline]
    pub fn op(&self, node: NodeId) -> NodeOp {
        self.ops[node.0 as usize]
    }

    /// Get node value
    #[inline]
    pub fn value(&self, node: NodeId) -> f64 {
        self.values[node.0 as usize]
    }

    /// Set node value (with cutoff check handled by caller)
    #[inline]
    pub fn set_value(&mut self, node: NodeId, value: f64) {
        let idx = node.0 as usize;
        self.prev_values[idx] = self.values[idx];
        self.values[idx] = value;
    }

    /// Get node cutoff
    #[inline]
    pub fn cutoff(&self, node: NodeId) -> f64 {
        self.cutoffs[node.0 as usize]
    }

    /// Initialize ring buffer for stateful node
    pub fn init_ring_buffer(&mut self, node: NodeId, size: usize) {
        let idx = node.0 as usize;
        if idx < self.ring_offsets.len() {
            self.ring_sizes[idx] = size as u32;
            self.ring_heads[idx] = 0;
            self.ring_offsets[idx] = self.ring_buffer.len() as u32;
            self.ring_buffer.resize(self.ring_buffer.len() + size, 0.0);
        }
    }

    /// Push value to ring buffer (for rolling/EMA/VWAP)
    #[inline]
    pub fn ring_push(&mut self, node: NodeId, value: f64) -> f64 {
        let idx = node.0 as usize;
        let offset = self.ring_offsets[idx] as usize;
        let size = self.ring_sizes[idx] as usize;
        let head = self.ring_heads[idx] as usize;
        
        if size == 0 {
            return value;
        }
        
        let old = self.ring_buffer[offset + head];
        self.ring_buffer[offset + head] = value;
        self.ring_heads[idx] = ((head + 1) % size) as u32;
        old
    }

    /// Get ring buffer slice
    #[inline]
    pub fn ring_slice(&self, node: NodeId) -> &[f64] {
        let idx = node.0 as usize;
        let offset = self.ring_offsets[idx] as usize;
        let size = self.ring_sizes[idx] as usize;
        &self.ring_buffer[offset..offset + size]
    }

    /// Reset all values to zero
    pub fn reset_values(&mut self) {
        self.values.fill(0.0);
        self.prev_values.fill(0.0);
        self.ring_buffer.fill(0.0);
        self.ring_heads.fill(0);
    }

    /// Get node count
    pub fn len(&self) -> usize {
        self.node_count
    }

    pub fn is_empty(&self) -> bool {
        self.node_count == 0
    }
}

/// Slab arena for variable-size allocations (ring buffers, etc.)
#[derive(Debug)]
pub struct SlabArena {
    data: Vec<u8>,
    offset: usize,
}

impl SlabArena {
    pub fn new(capacity: usize) -> Self {
        Self {
            data: vec![0; capacity],
            offset: 0,
        }
    }

    pub fn allocate(&mut self, size: usize, align: usize) -> Option<*mut u8> {
        let aligned_offset = (self.offset + align - 1) & !(align - 1);
        if aligned_offset + size > self.data.len() {
            return None;
        }
        let ptr = self.data.as_mut_ptr().add(aligned_offset);
        self.offset = aligned_offset + size;
        Some(ptr)
    }

    pub fn reset(&mut self) {
        self.offset = 0;
    }

    pub fn used(&self) -> usize {
        self.offset
    }
}

/// NodeArena - unified arena for all node data
pub type NodeArena = DagArena;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dag::{NodeId, NodeOp};

    #[test]
    fn test_arena_basic() {
        let mut arena = DagArena::new(100);
        
        let n1 = arena.add_node(NodeOp::Input, 0, 1e-5);
        let n2 = arena.add_node(NodeOp::Add, 1, 1e-5);
        
        assert_eq!(n1, NodeId(0));
        assert_eq!(n2, NodeId(1));
        assert_eq!(arena.len(), 2);
    }

    #[test]
    fn test_arena_edges() {
        let mut arena = DagArena::new(100);
        
        let n1 = arena.add_node(NodeOp::Input, 0, 1e-5);
        let n2 = arena.add_node(NodeOp::Add, 1, 1e-5);
        let n3 = arena.add_node(NodeOp::Mul, 2, 1e-5);
        
        arena.add_edge(n1, n2);
        arena.add_edge(n1, n3);
        arena.add_edge(n2, n3);
        arena.finalize();
        
        let deps = arena.dependents(n1);
        assert_eq!(deps.len(), 2);
    }

    #[test]
    fn test_ring_buffer() {
        let mut arena = DagArena::new(10);
        let n = arena.add_node(NodeOp::RollingSum, 1, 1e-5);
        arena.init_ring_buffer(n, 5);
        
        // Push values
        arena.ring_push(n, 1.0);
        arena.ring_push(n, 2.0);
        arena.ring_push(n, 3.0);
        
        let slice = arena.ring_slice(n);
        assert_eq!(slice.len(), 5);
        // Values should be in ring buffer
    }
}