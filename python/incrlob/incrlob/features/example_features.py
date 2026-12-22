"""
Example Feature Script - Matches DSL Specification from Documentation

This script demonstrates the Python DSL for defining stateful microstructure features.
Run with: python -m incrlob.features.example_features
"""

from incrlob import Graph, Input, SymbolConfig, OrderBook, DagEngine, MarketEvent
from incrlob import EventType, Side, Exchange

def build_feature_graph() -> Graph:
    """Build the example feature graph from the DSL specification."""
    g = Graph()

    # 1. Leaf Inputs (bound to Order Book state)
    bid_p = g.input(Input.BEST_BID_PRICE)
    ask_p = g.input(Input.BEST_ASK_PRICE)
    bid_q = g.input(Input.BEST_BID_QTY)
    ask_q = g.input(Input.BEST_ASK_QTY)
    trade_p = g.input(Input.LAST_TRADE_PRICE)
    trade_q = g.input(Input.LAST_TRADE_QTY)

    # 2. Algebraic & Stateful Features
    # Mid price
    mid_price = (bid_p + ask_p) * 0.5
    
    # Spread
    spread = ask_p - bid_p
    
    # Order Book Imbalance (OBI)
    obi = (bid_q - ask_q) / (bid_q + ask_q + 1e-9)
    obi_ema = g.ema(obi, alpha=0.1)
    
    # Rolling Trade VWAP Divergence (last 10 trades)
    trade_vwap_10 = g.vwap(trade_p, trade_q, window=10)
    vwap_divergence = (trade_vwap_10 - mid_price) / (spread + 1e-9)
    
    # Additional features for demonstration
    # Rolling mean of spread (last 100 ticks)
    spread_ma = g.rolling_mean(spread, window=100)
    
    # Bid depth vs ask depth ratio
    bid_depth = g.input(Input.BID_DEPTH_5)
    ask_depth = g.input(Input.ASK_DEPTH_5)
    depth_ratio = bid_depth / (ask_depth + 1e-9)
    
    # EMA of mid price
    mid_ema = g.ema(mid_price, alpha=0.05)
    
    # Rolling volatility (std of mid price returns)
    mid_return = (mid_price - mid_ema) / (mid_ema + 1e-9)
    vol = g.rolling_mean(g.abs(mid_return), window=50)

    # 3. Register Output Feature Vector
    g.output("mid_price", mid_price, cutoff=1e-5)
    g.output("spread", spread, cutoff=1e-5)
    g.output("obi", obi, cutoff=1e-6)
    g.output("obi_ema", obi_ema, cutoff=1e-5)
    g.output("trade_vwap_10", trade_vwap_10, cutoff=1e-5)
    g.output("vwap_divergence", vwap_divergence, cutoff=1e-5)
    g.output("spread_ma", spread_ma, cutoff=1e-5)
    g.output("depth_ratio", depth_ratio, cutoff=1e-4)
    g.output("mid_ema", mid_ema, cutoff=1e-5)
    g.output("volatility", vol, cutoff=1e-6)

    return g

def run_demo():
    """Run a demonstration with synthetic events."""
    print("Building feature graph...")
    g = build_feature_graph()
    
    print("Compiling to Rust engine...")
    engine = g.compile()
    print(f"Compiled DAG: {engine.num_nodes} nodes, max height {engine.max_height}")
    
    # Create order book and engine
    config = SymbolConfig()  # Default BTCUSDT config
    book = OrderBook(config)
    dag_engine = DagEngine(engine, book)
    
    print("\nProcessing synthetic events...")
    
    # Simulate a sequence of events
    events = [
        # Add initial bids
        MarketEvent.synthetic(5000000, 1000, EventType.Add, Side.Bid),
        MarketEvent.synthetic(4999900, 2000, EventType.Add, Side.Bid),
        MarketEvent.synthetic(4999800, 1500, EventType.Add, Side.Bid),
        # Add initial asks
        MarketEvent.synthetic(5000100, 800, EventType.Add, Side.Ask),
        MarketEvent.synthetic(5000200, 1200, EventType.Add, Side.Ask),
        MarketEvent.synthetic(5000300, 1000, EventType.Add, Side.Ask),
        # Some trades
        MarketEvent.synthetic(5000050, 100, EventType.Trade, Side.Bid),
        MarketEvent.synthetic(5000055, 200, EventType.Trade, Side.Ask),
        MarketEvent.synthetic(5000045, 150, EventType.Trade, Side.Bid),
        # Modify bid
        MarketEvent.synthetic(5000000, 1500, EventType.Modify, Side.Bid),
        # Cancel ask
        MarketEvent.synthetic(5000300, 0, EventType.Cancel, Side.Ask),
    ]
    
    for i, evt in enumerate(events):
        outputs = dag_engine.on_event(evt)
        bbo = dag_engine.bbo()
        
        print(f"\nEvent {i+1}: {evt.event_type.name} {evt.side.name} "
              f"@ {evt.price_ticks/100:.2f} x {evt.qty_lots/1000:.3f}")
        print(f"  BBO: {bbo.bid_price_ticks/100:.2f} x {bbo.bid_qty_lots/1000:.3f} | "
              f"{bbo.ask_price_ticks/100:.2f} x {bbo.ask_qty_lots/1000:.3f}")
        print(f"  Features: mid={outputs[0]:.2f}, spread={outputs[1]:.2f}, "
              f"obi={outputs[2]:.4f}, obi_ema={outputs[3]:.4f}")
        
        stats = dag_engine.stats()
        print(f"  Stats: nodes={stats.nodes_processed}, skipped={stats.nodes_skipped_cutoff}")
    
    print(f"\nTotal ticks: {dag_engine.tick_count()}")
    print(f"Avg latency: {dag_engine.avg_latency_ns()} ns")
    print("Demo complete!")

if __name__ == "__main__":
    run_demo()