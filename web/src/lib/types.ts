export interface TelemetrySnapshot {
  timestamp_ns: number
  tick_count: number
  
  // Latency (nanoseconds)
  latency_p50_ns: number
  latency_p99_ns: number
  latency_p999_ns: number
  latency_p9999_ns: number
  latency_max_ns: number
  latency_mean_ns: number
  
  // Allocations
  hot_path_allocations: number
  hot_path_bytes: number
  peak_allocations: number
  peak_bytes: number
  
  // DAG stats
  nodes_processed: number
  nodes_skipped_cutoff: number
  max_height_reached: number
  
  // Order book state
  bid_price: number
  bid_qty: number
  ask_price: number
  ask_qty: number
  spread: number
  mid_price: number
  obi: number
  last_trade_price: number
  last_trade_qty: number
  
  // Feature outputs
  feature_values: number[]
  feature_names: string[]
}

export type WebSocketStatus = 'connecting' | 'connected' | 'disconnected' | 'error'

export interface FeatureValue {
  name: string
  value: number
  change?: number
}

export interface LatencyPoint {
  time: number
  p50: number
  p99: number
  p999: number
}

export interface AllocationPoint {
  time: number
  current: number
  peak: number
}

export interface DagNode {
  id: string
  name: string
  type: 'input' | 'compute' | 'output' | 'stateful'
  height: number
  value: number
  active: boolean
  cutoffSkip: boolean
  x: number
  y: number
}

export interface DagEdge {
  from: string
  to: string
  path: string
  active: boolean
}

export interface HistoricalSnapshot extends TelemetrySnapshot {
  // For historical data storage
}

export interface WSCommand {
  type: 'pause' | 'resume' | 'reset' | 'config' | 'subscribe' | 'unsubscribe'
  payload?: Record<string, unknown>
}

export interface WSResponse {
  type: 'ack' | 'error' | 'data' | 'config'
  payload?: Record<string, unknown>
  requestId?: string
}

export interface DashboardConfig {
  wsUrl: string
  httpUrl: string
  updateInterval: number
  maxHistoryPoints: number
  theme: 'dark' | 'light' | 'system'
  showGrid: boolean
  enableSounds: boolean
  compactMode: boolean
}