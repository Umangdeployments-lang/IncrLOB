//! Bucket Queue for O(1) Incremental Stabilization
//!
//! Height-ordered bucket queue replaces binary heap for zero-allocation,
//! deterministic node processing during DAG stabilization.

use crate::dag::NodeId;

/// Maximum DAG height (configurable)
pub const MAX_HEIGHT: usize = 256;

/// Bucket queue for height-ordered node processing
/// 
/// Each height level has its own bucket (Vec<NodeId>).
/// Push/pop are O(1) with zero allocations after initialization.
#[derive(Debug)]
pub struct BucketQueue {
    /// Buckets indexed by height [0..MAX_HEIGHT]
    buckets: [Vec<NodeId>; MAX_HEIGHT],
    /// Current maximum height with nodes
    max_height: usize,
    /// In-queue flags for O(1) membership check
    in_queue: Vec<bool>,
}

impl BucketQueue {
    /// Create a new bucket queue for the given number of nodes
    pub fn new(num_nodes: usize) -> Self {
        let mut buckets: [Vec<NodeId>; MAX_HEIGHT] = std::array::from_fn(|_| Vec::new());
        for bucket in &mut buckets {
            bucket.reserve(64); // Pre-allocate to avoid allocations during hot path
        }
        Self {
            buckets,
            max_height: 0,
            in_queue: vec![false; num_nodes],
        }
    }

    /// Reset the queue for a new stabilization cycle
    #[inline]
    pub fn clear(&mut self) {
        for bucket in &mut self.buckets {
            bucket.clear();
        }
        self.max_height = 0;
        // Don't clear in_queue - we'll set flags as we push
    }

    /// Push a node into its height bucket
    #[inline]
    pub fn push(&mut self, node: NodeId, height: usize) {
        let idx = node.0 as usize;
        if !self.in_queue[idx] {
            self.in_queue[idx] = true;
            self.buckets[height].push(node);
            if height > self.max_height {
                self.max_height = height;
            }
        }
    }

    /// Pop a node from the lowest non-empty bucket
    #[inline]
    pub fn pop(&mut self) -> Option<(NodeId, usize)> {
        for h in 0..=self.max_height {
            if let Some(node) = self.buckets[h].pop() {
                self.in_queue[node.0 as usize] = false;
                if self.buckets[h].is_empty() && h == self.max_height {
                    // Update max_height
                    while self.max_height > 0 && self.buckets[self.max_height].is_empty() {
                        self.max_height -= 1;
                    }
                }
                return Some((node, h));
            }
        }
        None
    }

    /// Check if queue is empty
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.max_height == 0 && self.buckets[0].is_empty()
    }

    /// Get current max height
    #[inline]
    pub fn max_height(&self) -> usize {
        self.max_height
    }

    /// Check if a node is already in queue
    #[inline]
    pub fn contains(&self, node: NodeId) -> bool {
        self.in_queue[node.0 as usize]
    }

    /// Resize for more nodes
    pub fn resize(&mut self, new_num_nodes: usize) {
        self.in_queue.resize(new_num_nodes, false);
    }
}

/// Stabilization statistics
#[derive(Debug, Clone, Copy, Default)]
pub struct StabilizationStats {
    pub nodes_processed: usize,
    pub nodes_skipped_cutoff: usize,
    pub max_height_reached: usize,
    pub cycles: u64,
}

impl StabilizationStats {
    pub fn new() -> Self {
        Self::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dag::NodeId;

    #[test]
    fn test_bucket_queue_basic() {
        let mut q = BucketQueue::new(10);
        
        q.push(NodeId(0), 0);
        q.push(NodeId(1), 1);
        q.push(NodeId(2), 0);
        
        assert!(!q.is_empty());
        assert_eq!(q.max_height(), 1);
        
        // Should pop height 0 first
        let (n, h) = q.pop().unwrap();
        assert_eq!(h, 0);
        assert!(n == NodeId(0) || n == NodeId(2));
        
        let (n, h) = q.pop().unwrap();
        assert_eq!(h, 0);
        
        let (n, h) = q.pop().unwrap();
        assert_eq!(h, 1);
        assert_eq!(n, NodeId(1));
        
        assert!(q.is_empty());
    }

    #[test]
    fn test_bucket_queue_dedupe() {
        let mut q = BucketQueue::new(5);
        
        q.push(NodeId(1), 2);
        q.push(NodeId(1), 2); // Duplicate
        q.push(NodeId(1), 1); // Different height - should keep original height
        
        let mut count = 0;
        while !q.is_empty() {
            q.pop();
            count += 1;
        }
        assert_eq!(count, 1); // Only one entry for NodeId(1)
    }

    #[test]
    fn test_bucket_queue_height_order() {
        let mut q = BucketQueue::new(100);
        
        // Push in random order
        for i in 0..50 {
            q.push(NodeId(i), i % 5);
        }
        
        let mut last_height = 0;
        while !q.is_empty() {
            let (_, h) = q.pop().unwrap();
            assert!(h >= last_height); // Non-decreasing height order
            last_height = h;
        }
    }
}