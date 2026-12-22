"""
IncrLOB Python DSL - Incremental Feature Compiler for L3 Order Books

Researchers define features by composing strongly-typed expression nodes in Python.
Evaluating the script constructs an AST that compiles into a static execution graph.

Example:
    from incrlob import Graph, Input, ema, rolling_sum, vwap

    g = Graph()
    bid_p = g.input(Input.BEST_BID_PRICE)
    ask_p = g.input(Input.BEST_ASK_PRICE)
    mid_price = (bid_p + ask_p) * 0.5
    g.output("mid_price", mid_price)
    engine = g.compile()
"""

from .incrlob import (
    Graph,
    NodeId,
    Input,
    CompiledDag,
    OrderBook,
    SymbolConfig,
    MarketEvent,
    DagEngine,
    StabilizationStats,
)

__version__ = "0.1.0"
__all__ = [
    "Graph",
    "NodeId", 
    "Input",
    "CompiledDag",
    "OrderBook",
    "SymbolConfig",
    "MarketEvent",
    "DagEngine",
    "StabilizationStats",
]