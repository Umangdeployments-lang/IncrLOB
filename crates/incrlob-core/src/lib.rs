//! IncrLOB Core: Zero-allocation Order Book, Incremental DAG Engine, Bucket Queue
//!
//! This crate implements the hot-path data plane for incremental feature computation
//! on L3 order book events. Inspired by Jane Street's Incremental library.

#![deny(unsafe_op_in_unsafe_fn)]
#![warn(missing_docs)]

pub mod dag;
pub mod orderbook;
pub mod events;
pub mod bucket_queue;
pub mod arena;
pub mod telemetry;

pub use dag::{DagEngine, NodeId, NodeOp, CompiledDag, CutoffConfig};
pub use orderbook::{OrderBook, OrderBookEvent, PriceLevel, Side, BboSnapshot};
pub use events::{MarketEvent, EventType, Exchange};
pub use bucket_queue::BucketQueue;
pub use arena::{DagArena, NodeArena, SlabArena};
pub use telemetry::{TelemetrySnapshot, LatencyTracker, AllocationTracker};

/// Re-export commonly used types
pub mod prelude {
    pub use crate::dag::{DagEngine, NodeId, NodeOp, CompiledDag};
    pub use crate::orderbook::{OrderBook, OrderBookEvent, Side, BboSnapshot};
    pub use crate::events::{MarketEvent, EventType};
    pub use crate::bucket_queue::BucketQueue;
    pub use crate::arena::DagArena;
    pub use crate::telemetry::{TelemetrySnapshot, LatencyTracker};
}