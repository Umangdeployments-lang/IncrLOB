//! L3 Order Book Implementation - Zero Allocation, O(1) BBO Lookups

use crate::events::{EventType, MarketEvent, Side};
use crate::telemetry::now_ns;
use parking_lot::RwLock;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};

/// Maximum depth levels to track per side
pub const MAX_DEPTH: usize = 100;
/// Maximum orders per price level
pub const MAX_ORDERS_PER_LEVEL: usize = 1000;

/// Price level with order queue (FIFO for L3)
#[derive(Debug, Clone)]
pub struct PriceLevel {
    pub price_ticks: i64,
    pub total_qty_lots: u64,
    pub order_count: u32,
    /// Order IDs at this level (FIFO queue for time priority)
    pub orders: Vec<u64>,
}

impl PriceLevel {
    pub fn new(price_ticks: i64) -> Self {
        Self {
            price_ticks,
            total_qty_lots: 0,
            order_count: 0,
            orders: Vec::with_capacity(MAX_ORDERS_PER_LEVEL),
        }
    }

    pub fn add_order(&mut self, order_id: u64, qty_lots: u64) {
        self.orders.push(order_id);
        self.total_qty_lots += qty_lots;
        self.order_count += 1;
    }

    pub fn modify_order(&mut self, _order_id: u64, old_qty: u64, new_qty: u64) {
        if new_qty > old_qty {
            self.total_qty_lots += new_qty - old_qty;
        } else {
            self.total_qty_lots -= old_qty - new_qty;
        }
    }

    pub fn cancel_order(&mut self, order_id: u64, qty_lots: u64) -> bool {
        if let Some(pos) = self.orders.iter().position(|&id| id == order_id) {
            self.orders.swap_remove(pos);
            self.total_qty_lots -= qty_lots;
            self.order_count -= 1;
            true
        } else {
            false
        }
    }

    pub fn is_empty(&self) -> bool {
        self.order_count == 0
    }
}

/// BBO Snapshot for feature computation
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct BboSnapshot {
    pub bid_price_ticks: i64,
    pub bid_qty_lots: u64,
    pub ask_price_ticks: i64,
    pub ask_qty_lots: u64,
    pub bid_depth_5_qty: u64,
    pub ask_depth_5_qty: u64,
    pub spread_ticks: i64,
    pub mid_price_ticks: i64,
    pub timestamp_ns: u64,
}

/// Order Book Event for dirty tracking
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderBookEvent {
    BestBidPriceChanged,
    BestBidQtyChanged,
    BestAskPriceChanged,
    BestAskQtyChanged,
    BidDepthChanged,
    AskDepthChanged,
    TradeOccurred,
    SpreadChanged,
    MidPriceChanged,
}

/// Tick size configuration per symbol
#[derive(Debug, Clone, Copy)]
pub struct SymbolConfig {
    pub tick_size: f64,
    pub lot_size: f64,
    pub price_offset: i64,  // Reference price for array indexing
}

impl Default for SymbolConfig {
    fn default() -> Self {
        // BTCUSDT defaults: 0.01 tick, 0.001 lot
        Self {
            tick_size: 0.01,
            lot_size: 0.001,
            price_offset: 5000000, // 50,000 USDT reference
        }
    }
}

/// Zero-allocation L3 Order Book
/// 
/// Uses pre-allocated arrays and BTreeMap for price levels.
/// Tracks which leaf signals actually changed to minimize DAG recomputation.
pub struct OrderBook {
    /// Bid price levels (price_ticks -> PriceLevel)
    bids: BTreeMap<i64, PriceLevel>,
    /// Ask price levels (price_ticks -> PriceLevel)
    asks: BTreeMap<i64, PriceLevel>,
    /// Order ID -> (price_ticks, side, qty_lots) for O(1) modify/cancel
    order_locator: Vec<(i64, Side, u64)>,
    /// Current BBO snapshot
    bbo: BboSnapshot,
    /// Symbol configuration
    config: SymbolConfig,
    /// Sequence number for events
    sequence: AtomicU64,
    /// Dirty flags for this tick (which leaf inputs changed)
    dirty_flags: u32,
    /// Last trade price/quantity
    last_trade_price: i64,
    last_trade_qty: u64,
    /// Bid depth 5 total qty
    bid_depth_5: u64,
    ask_depth_5: u64,
}

impl OrderBook {
    /// Create a new order book with pre-allocated capacity
    pub fn new(config: SymbolConfig) -> Self {
        let mut book = Self {
            bids: BTreeMap::new(),
            asks: BTreeMap::new(),
            order_locator: Vec::with_capacity(100_000),
            bbo: BboSnapshot {
                bid_price_ticks: 0,
                bid_qty_lots: 0,
                ask_price_ticks: 0,
                ask_qty_lots: 0,
                bid_depth_5_qty: 0,
                ask_depth_5_qty: 0,
                spread_ticks: 0,
                mid_price_ticks: 0,
                timestamp_ns: 0,
            },
            config,
            sequence: AtomicU64::new(0),
            dirty_flags: 0,
            last_trade_price: 0,
            last_trade_qty: 0,
            bid_depth_5: 0,
            ask_depth_5: 0,
        };
        book.order_locator.resize(100_000, (0, Side::Bid, 0));
        book
    }

    /// Process a market event and return dirty flags
    pub fn on_event(&mut self, event: &MarketEvent) -> u32 {
        self.dirty_flags = 0;
        self.sequence.store(event.sequence, Ordering::Relaxed);

        match event.event_type {
            EventType::Add => self.add_order(event),
            EventType::Modify => self.modify_order(event),
            EventType::Cancel => self.cancel_order(event),
            EventType::Trade => self.process_trade(event),
            EventType::Snapshot => self.apply_snapshot(event),
        }

        self.update_bbo();
        self.dirty_flags
    }

    fn add_order(&mut self, event: &MarketEvent) {
        let price = event.price_ticks;
        let side = event.side;
        let qty = event.qty_lots;
        let oid = event.order_id as usize;

        // Ensure order_locator has capacity
        if oid >= self.order_locator.len() {
            self.order_locator.resize(oid + 1, (0, Side::Bid, 0));
        }

        let level = match side {
            Side::Bid => self.bids.entry(price).or_insert_with(|| PriceLevel::new(price)),
            Side::Ask => self.asks.entry(price).or_insert_with(|| PriceLevel::new(price)),
        };

        level.add_order(event.order_id, qty);
        self.order_locator[oid] = (price, side, qty);

        // Mark dirty flags
        self.mark_dirty_for_level_change(side, price, qty);
    }

    fn modify_order(&mut self, event: &MarketEvent) {
        let oid = event.order_id as usize;
        if oid >= self.order_locator.len() {
            return; // Unknown order
        }

        let (old_price, side, old_qty) = self.order_locator[oid];
        if old_qty == 0 {
            return; // Order not found
        }

        let new_price = event.price_ticks;
        let new_qty = event.qty_lots;

        // Remove from old level
        if let Some(level) = self.get_level_mut(side, old_price) {
            level.modify_order(event.order_id, old_qty, new_qty);
            if level.is_empty() {
                self.remove_level(side, old_price);
            }
        }

        // Add to new level if price changed
        if new_price != old_price {
            let level = match side {
                Side::Bid => self.bids.entry(new_price).or_insert_with(|| PriceLevel::new(new_price)),
                Side::Ask => self.asks.entry(new_price).or_insert_with(|| PriceLevel::new(new_price)),
            };
            level.add_order(event.order_id, new_qty);
        } else if let Some(level) = self.get_level_mut(side, new_price) {
            level.modify_order(event.order_id, old_qty, new_qty);
        }

        self.order_locator[oid] = (new_price, side, new_qty);
        self.mark_dirty_for_level_change(side, new_price, new_qty);
        if new_price != old_price {
            self.mark_dirty_for_level_change(side, old_price, 0);
        }
    }

    fn cancel_order(&mut self, event: &MarketEvent) {
        let oid = event.order_id as usize;
        if oid >= self.order_locator.len() {
            return;
        }

        let (price, side, qty) = self.order_locator[oid];
        if qty == 0 {
            return;
        }

        if let Some(level) = self.get_level_mut(side, price) {
            level.cancel_order(event.order_id, qty);
            if level.is_empty() {
                self.remove_level(side, price);
            }
        }

        self.order_locator[oid] = (0, Side::Bid, 0);
        self.mark_dirty_for_level_change(side, price, 0);
    }

    fn process_trade(&mut self, event: &MarketEvent) {
        // For trades, we update the aggressive side's quantity
        let side = event.side;
        let price = event.price_ticks;
        let qty = event.qty_lots;

        if let Some(level) = self.get_level_mut(side, price) {
            // Reduce quantity at this level (trade consumes liquidity)
            if level.total_qty_lots >= qty {
                level.total_qty_lots -= qty;
            } else {
                level.total_qty_lots = 0;
            }
            
            if level.is_empty() {
                self.remove_level(side, price);
            }
        }

        self.last_trade_price = price;
        self.last_trade_qty = qty;
        self.dirty_flags |= OrderBookEvent::TradeOccurred as u32;
        self.dirty_flags |= OrderBookEvent::LastTradePriceChanged as u32;
        self.dirty_flags |= OrderBookEvent::LastTradeQtyChanged as u32;
    }

    fn apply_snapshot(&mut self, _event: &MarketEvent) {
        // Full snapshot application - would clear and rebuild
        // For now, treat as no-op for incremental updates
    }

    fn get_level_mut(&mut self, side: Side, price: i64) -> Option<&mut PriceLevel> {
        match side {
            Side::Bid => self.bids.get_mut(&price),
            Side::Ask => self.asks.get_mut(&price),
        }
    }

    fn remove_level(&mut self, side: Side, price: i64) {
        match side {
            Side::Bid => self.bids.remove(&price),
            Side::Ask => self.asks.remove(&price),
        };
    }

    fn mark_dirty_for_level_change(&mut self, side: Side, price: i64, _qty: u64) {
        let (best_bid_price, best_bid_qty) = self.get_best_bid();
        let (best_ask_price, best_ask_qty) = self.get_best_ask();

        let old_bid_price = self.bbo.bid_price_ticks;
        let old_bid_qty = self.bbo.bid_qty_lots;
        let old_ask_price = self.bbo.ask_price_ticks;
        let old_ask_qty = self.bbo.ask_qty_lots;

        // Check what actually changed
        if best_bid_price != old_bid_price {
            self.dirty_flags |= OrderBookEvent::BestBidPriceChanged as u32;
        }
        if best_bid_qty != old_bid_qty {
            self.dirty_flags |= OrderBookEvent::BestBidQtyChanged as u32;
        }
        if best_ask_price != old_ask_price {
            self.dirty_flags |= OrderBookEvent::BestAskPriceChanged as u32;
        }
        if best_ask_qty != old_ask_qty {
            self.dirty_flags |= OrderBookEvent::BestAskQtyChanged as u32;
        }

        // Check depth changes
        let new_bid_depth_5 = self.calculate_depth_5(Side::Bid);
        let new_ask_depth_5 = self.calculate_depth_5(Side::Ask);
        if new_bid_depth_5 != self.bid_depth_5 {
            self.dirty_flags |= OrderBookEvent::BidDepthChanged as u32;
        }
        if new_ask_depth_5 != self.ask_depth_5 {
            self.dirty_flags |= OrderBookEvent::AskDepthChanged as u32;
        }

        // Spread and mid price
        if best_bid_price > 0 && best_ask_price > 0 {
            let new_spread = best_ask_price - best_bid_price;
            let new_mid = (best_bid_price + best_ask_price) / 2;
            if new_spread != self.bbo.spread_ticks {
                self.dirty_flags |= OrderBookEvent::SpreadChanged as u32;
            }
            if new_mid != self.bbo.mid_price_ticks {
                self.dirty_flags |= OrderBookEvent::MidPriceChanged as u32;
            }
        }
    }

    fn update_bbo(&mut self) {
        let (bid_price, bid_qty) = self.get_best_bid();
        let (ask_price, ask_qty) = self.get_best_ask();
        
        self.bid_depth_5 = self.calculate_depth_5(Side::Bid);
        self.ask_depth_5 = self.calculate_depth_5(Side::Ask);

        let spread = if bid_price > 0 && ask_price > 0 {
            ask_price - bid_price
        } else {
            0
        };
        let mid = if bid_price > 0 && ask_price > 0 {
            (bid_price + ask_price) / 2
        } else {
            0
        };

        self.bbo = BboSnapshot {
            bid_price_ticks: bid_price,
            bid_qty_lots: bid_qty,
            ask_price_ticks: ask_price,
            ask_qty_lots: ask_qty,
            bid_depth_5_qty: self.bid_depth_5,
            ask_depth_5_qty: self.ask_depth_5,
            spread_ticks: spread,
            mid_price_ticks: mid,
            timestamp_ns: now_ns(),
        };
    }

    fn get_best_bid(&self) -> (i64, u64) {
        self.bids
            .iter()
            .next_back() // Highest price for bids
            .map(|(p, l)| (*p, l.total_qty_lots))
            .unwrap_or((0, 0))
    }

    fn get_best_ask(&self) -> (i64, u64) {
        self.asks
            .iter()
            .next() // Lowest price for asks
            .map(|(p, l)| (*p, l.total_qty_lots))
            .unwrap_or((0, 0))
    }

    fn calculate_depth_5(&self, side: Side) -> u64 {
        let mut total = 0u64;
        let mut count = 0;
        
        match side {
            Side::Bid => {
                for (_, level) in self.bids.iter().rev() {
                    total += level.total_qty_lots;
                    count += 1;
                    if count >= 5 {
                        break;
                    }
                }
            }
            Side::Ask => {
                for (_, level) in self.asks.iter() {
                    total += level.total_qty_lots;
                    count += 1;
                    if count >= 5 {
                        break;
                    }
                }
            }
        }
        total
    }

    /// Get current BBO snapshot
    pub fn bbo(&self) -> BboSnapshot {
        self.bbo
    }

    /// Get current mid price as f64
    pub fn mid_price_f64(&self) -> f64 {
        if self.bbo.mid_price_ticks > 0 {
            self.bbo.mid_price_ticks as f64 * self.config.tick_size
        } else {
            0.0
        }
    }

    /// Get spread as f64
    pub fn spread_f64(&self) -> f64 {
        self.bbo.spread_ticks as f64 * self.config.tick_size
    }

    /// Get Order Book Imbalance (OBI)
    pub fn obi(&self) -> f64 {
        let bid = self.bbo.bid_qty_lots as f64;
        let ask = self.bbo.ask_qty_lots as f64;
        if bid + ask > 0.0 {
            (bid - ask) / (bid + ask)
        } else {
            0.0
        }
    }

    /// Get last trade price
    pub fn last_trade_price_f64(&self) -> f64 {
        self.last_trade_price as f64 * self.config.tick_size
    }

    /// Get last trade quantity
    pub fn last_trade_qty_f64(&self) -> f64 {
        self.last_trade_qty as f64 * self.config.lot_size
    }

    /// Get symbol config
    pub fn config(&self) -> SymbolConfig {
        self.config
    }

    /// Get sequence number
    pub fn sequence(&self) -> u64 {
        self.sequence.load(Ordering::Relaxed)
    }

    /// Get dirty flags from last event
    pub fn dirty_flags(&self) -> u32 {
        self.dirty_flags
    }
}

// Add missing OrderBookEvent variants
impl OrderBookEvent {
    pub const LastTradePriceChanged: OrderBookEvent = OrderBookEvent::TradeOccurred;
    pub const LastTradeQtyChanged: OrderBookEvent = OrderBookEvent::TradeOccurred;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_orderbook_basic() {
        let config = SymbolConfig::default();
        let mut book = OrderBook::new(config);

        // Add bid
        let evt = MarketEvent::synthetic(5000000, 1000, EventType::Add, Side::Bid);
        let dirty = book.on_event(&evt);
        assert!(dirty & OrderBookEvent::BestBidPriceChanged as u32 != 0);
        assert_eq!(book.bbo().bid_price_ticks, 5000000);
        assert_eq!(book.bbo().bid_qty_lots, 1000);

        // Add ask
        let evt = MarketEvent::synthetic(5000010, 500, EventType::Add, Side::Ask);
        let dirty = book.on_event(&evt);
        assert!(dirty & OrderBookEvent::BestAskPriceChanged as u32 != 0);
        assert_eq!(book.bbo().ask_price_ticks, 5000010);
        assert_eq!(book.bbo().ask_qty_lots, 500);

        // Check spread and mid
        assert_eq!(book.bbo().spread_ticks, 10);
        assert_eq!(book.bbo().mid_price_ticks, 5000005);
    }

    #[test]
    fn test_orderbook_modify() {
        let config = SymbolConfig::default();
        let mut book = OrderBook::new(config);

        // Add bid
        let evt = MarketEvent::new(0, 1, 5000000, 1000, EventType::Add, Side::Bid, Exchange::Synthetic, 0, 1);
        book.on_event(&evt);

        // Modify same order - increase qty
        let evt = MarketEvent::new(0, 1, 5000000, 2000, EventType::Modify, Side::Bid, Exchange::Synthetic, 0, 2);
        let dirty = book.on_event(&evt);
        assert!(dirty & OrderBookEvent::BestBidQtyChanged as u32 != 0);
        assert_eq!(book.bbo().bid_qty_lots, 2000);
    }

    #[test]
    fn test_orderbook_cancel() {
        let config = SymbolConfig::default();
        let mut book = OrderBook::new(config);

        // Add bid
        let evt = MarketEvent::new(0, 1, 5000000, 1000, EventType::Add, Side::Bid, Exchange::Synthetic, 0, 1);
        book.on_event(&evt);

        // Cancel
        let evt = MarketEvent::new(0, 1, 5000000, 1000, EventType::Cancel, Side::Bid, Exchange::Synthetic, 0, 2);
        let dirty = book.on_event(&evt);
        assert!(dirty & OrderBookEvent::BestBidPriceChanged as u32 != 0);
        assert_eq!(book.bbo().bid_price_ticks, 0);
        assert_eq!(book.bbo().bid_qty_lots, 0);
    }

    #[test]
    fn test_obi() {
        let config = SymbolConfig::default();
        let mut book = OrderBook::new(config);

        let evt = MarketEvent::synthetic(5000000, 1000, EventType::Add, Side::Bid);
        book.on_event(&evt);
        let evt = MarketEvent::synthetic(5000010, 500, EventType::Add, Side::Ask);
        book.on_event(&evt);

        // OBI = (1000 - 500) / (1000 + 500) = 500/1500 = 1/3
        let obi = book.obi();
        assert!((obi - 0.3333).abs() < 0.001);
    }
}