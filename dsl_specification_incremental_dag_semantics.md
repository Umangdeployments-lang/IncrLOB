# Feature DSL Specification & Incremental DAG Semantics

## 1. Python Researcher DSL

Researchers define features by composing strongly-typed expression nodes in Python. Evaluating the script does **not** run math in Python; it constructs an **Abstract Syntax Tree (AST)** that compiles into a static execution graph.

### Example Researcher Script
```python
from incrlob import Graph, Input, ema, rolling_sum, vwap

g = Graph()

# 1. Leaf Inputs (bound to Order Book state)
bid_p = g.input(Input.BEST_BID_PRICE)
ask_p = g.input(Input.BEST_ASK_PRICE)
bid_q = g.input(Input.BEST_BID_QTY)
ask_q = g.input(Input.BEST_ASK_QTY)
trade_p = g.input(Input.LAST_TRADE_PRICE)
trade_q = g.input(Input.LAST_TRADE_QTY)

# 2. Algebraic & Stateful Features
mid_price = (bid_p + ask_p) * 0.5
spread = ask_p - bid_p

# Order Book Imbalance (OBI)
obi = (bid_q - ask_q) / (bid_q + ask_q + 1e-9)
obi_ema = ema(obi, alpha=0.1)

# Rolling Trade VWAP Divergence (last 10 trades)
trade_vwap_10 = vwap(trade_p, trade_q, window=10)
vwap_divergence = (trade_vwap_10 - mid_price) / (spread + 1e-9)

# 3. Register Output Feature Vector
g.output("mid_price", mid_price)
g.output("obi_ema", obi_ema, cutoff=1e-5)
g.output("vwap_divergence", vwap_divergence, cutoff=1e-5)

# Compile and hand off to Rust Engine
engine = g.compile()
```

---

## 2. Supported Operator Set (v1)

| Category | Operators | Mathematical Definition |
| :--- | :--- | :--- |
| **Arithmetic** | `Add`, `Sub`, `Mul`, `Div`, `Abs`, `Log` | Element-wise $f(x, y)$ |
| **Exponential Decay** | `EMA(x, alpha)` | $S_t = \alpha x_t + (1 - \alpha) S_{t-1}$ |
| **Sliding Window** | `RollingSum(x, W)`, `RollingMean(x, W)` | $O(1)$ incremental update: $S_t = S_{t-1} + x_t - x_{t-W}$ |
| **Microstructure** | `VWAP(p, q, W)` | $\frac{\sum_{i=t-W+1}^{t} p_i q_i}{\sum_{i=t-W+1}^{t} q_i}$ maintained in $O(1)$ via two ring buffers |
| **Conditional** | `Clamp(x, lo, hi)`, `IfGt(a, b, x, y)` | Branchless `f64::clamp` / selection |

---

## 3. Incremental Stabilization Algorithm

Inspired directly by Jane Street's `Incremental` library, IncrLOB guarantees that **no node is ever recomputed more than once per market tick**, even in diamond-shaped graphs.

### 3.1 Static Compilation Phase (Cold Path)
1. **Common Subexpression Elimination (CSE):** Identical sub-expressions (e.g., `bid_q + ask_q` used in two features) are deduplicated into a single `NodeId`.
2. **Cycle Detection:** Kahn's algorithm verifies the graph is a strict DAG; cycles raise a compile-time error.
3. **Topological Height Assignment:** Every node $u$ is assigned a static integer height:
   $$h(u) = \begin{cases} 0 & \text{if } u \text{ is a leaf input} \\ 1 + \max_{p \in \text{parents}(u)} h(p) & \text{otherwise} \end{cases}$$

### 3.2 Hot-Path Stabilization Loop
A pre-allocated **Bucket Queue** (indexed by height $0 \dots H_{\max}$) replaces a standard binary heap, giving $O(1)$ push and pop operations with zero allocations.

```text
Function Stabilize(dirty_leaves):
  1. For each leaf u in dirty_leaves:
       If not in_queue[u]:
         in_queue[u] = true
         bucket_queue[0].push(u)

  2. For h from 0 to H_max:
       While bucket_queue[h] is not empty:
         u = bucket_queue[h].pop()
         in_queue[u] = false

         old_val = values[u]
         new_val = eval_node(u)

         // Cutoff check: only propagate if value changed meaningfully
         If |new_val - old_val| > cutoff[u]:
           values[u] = new_val
           For each child v in dependents(u):
             If not in_queue[v]:
               in_queue[v] = true
               bucket_queue[height[v]].push(v)
```

### 3.3 Why This Beats Naive Recomputation
* **Sparse Updates:** If a `Trade` event arrives, only trade-dependent subgraphs (`trade_vwap_10`, `vwap_divergence`) execute. Order-book-only subgraphs (`obi`, `obi_ema`) are completely untouched.
* **Cutoff Pruning:** If a noisy input changes by $10^{-8}$ and a node has $\text{cutoff} = 10^{-5}$, propagation halts immediately, saving all downstream work.
* **Diamond Safety:** Because nodes are processed strictly by increasing height $h$, a node at height $h=3$ is guaranteed to execute only *after* all its parents at heights $h \le 2$ have stabilized.