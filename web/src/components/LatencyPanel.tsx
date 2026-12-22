'use client'

import { useEffect, useState, useCallback } from 'react'
import { cn, formatLatency, formatNumber, getLatencyColor, getStatusColor } from '@/lib/utils'
import { TelemetrySnapshot, WebSocketStatus } from '@/lib/types'
import { LineChart, Line, XAxis, YAxis, CartesianGrid, Tooltip, ResponsiveContainer, Legend, Area, AreaChart } from 'recharts'
import { Zap, Database, TrendingUp, TrendingDown, Minus, Activity } from 'lucide-react'

interface LatencyPoint {
  time: number
  p50: number
  p99: number
  p999: number
  p9999: number
}

interface AllocPoint {
  time: number
  current: number
  peak: number
}

interface LatencyPanelProps {
  snapshot: TelemetrySnapshot | null
  isPaused: boolean
}

export function LatencyPanel({ snapshot, isPaused }: LatencyPanelProps) {
  const [latencyHistory, setLatencyHistory] = useState<LatencyPoint[]>([])
  const [allocHistory, setAllocHistory] = useState<AllocPoint[]>([])
  const [latestLatencies, setLatestLatencies] = useState<{
    p50: number, p99: number, p999: number, p9999: number, max: number, mean: number
  } | null>(null)

  useEffect(() => {
    if (snapshot && !isPaused) {
      const time = Date.now()
      setLatencyHistory(prev => {
        const next = [...prev, {
          time,
          p50: snapshot.latency_p50_ns,
          p99: snapshot.latency_p99_ns,
          p999: snapshot.latency_p999_ns,
          p9999: snapshot.latency_p9999_ns,
          max: snapshot.latency_max_ns,
          mean: snapshot.latency_mean_ns,
        }].slice(-200)
        return next
      })
    }
  }, [snapshot, isPaused])

  useEffect(() => {
    if (snapshot) {
      const { 
        latency_p50_ns, latency_p99_ns, latency_p999_ns, 
        latency_p9999_ns, latency_max_ns, latency_mean_ns,
        hot_path_allocations,
        peak_allocations,
        hot_path_bytes,
      } = snapshot

      setLatestLatencies({
        p50: latency_p50_ns, p99: latency_p99_ns, p999: latency_p999_ns,
        p9999: latency_p9999_ns, max: latency_max_ns, mean: latency_mean_ns,
      })

      setAllocHistory(prev => {
        const next = [...prev, {
          time: Date.now(),
          current: hot_path_allocations,
          peak: peak_allocations,
        }].slice(-200)
        return next
      })
    }
  }, [snapshot, isPaused])

  const zeroAlloc = snapshot?.hot_path_allocations === 0

  return (
    <div className="card glass-strong p-6 relative overflow-hidden noise-overlay">
      <div className="flex items-center justify-between mb-6 relative z-10">
        <div className="flex items-center gap-2">
          <Zap className="w-5 h-5 text-[var(--accent-primary)]" />
          <h2 className="font-display text-lg font-semibold">Latency & Allocations</h2>
        </div>
        <div className="flex items-center gap-3">
          {zeroAlloc && (
            <>
              <Database className="w-3 h-3 text-[var(--success)]" />
              <span className="text-[11px] font-medium text-[var(--success)]">0 ALLOCS</span>
            </>
          )}
          {!zeroAlloc && (
            <>
              <Database className="w-3 h-3 text-[var(--danger)]" />
              <span className="text-[11px] font-medium text-[var(--danger)]">{snapshot?.hot_path_allocations || 0}</span>
            </>
          )}
        </div>
      </div>

      {/* Key Metrics */}
      <div className="grid grid-cols-3 gap-3 mb-6 relative z-10">
        <LatencyMetric
          label="P50"
          value={latestLatencies?.p50 ?? 0}
          icon={<TrendingUp className="w-4 h-4" />}
        />
        <LatencyMetric
          label="P99"
          value={latestLatencies?.p99 ?? 0}
          icon={<TrendingUp className="w-4 h-4" />}
        />
        <LatencyMetric
          label="P99.9"
          value={latestLatencies?.p999 ?? 0}
          icon={<TrendingUp className="w-4 h-4" />}
        />
      </div>

      {/* Latency Area Chart */}
      {latestLatencies && latencyHistory.length > 1 && (
        <div className="h-56 relative mb-6">
          <ResponsiveContainer width="100%" height="100%">
            <AreaChart data={latencyHistory} margin={{ top: 10, right: 10, left: 0, bottom: 0 }}>
              <defs>
                <linearGradient id="gradientP50" x1="0" y1="0" x2="0" y2="1">
                  <stop offset="0%" stopColor="var(--accent-primary)" stopOpacity={0.4} />
                  <stop offset="100%" stopColor="var(--accent-primary)" stopOpacity={0.05} />
                </linearGradient>
                <linearGradient id="gradientP99" x1="0" y1="0" x2="0" y2="1">
                  <stop offset="0%" stopColor="var(--warning)" stopOpacity={0.4} />
                  <stop offset="100%" stopColor="var(--warning)" stopOpacity={0.05} />
                </linearGradient>
                <linearGradient id="gradientP999" x1="0" y1="0" x2="0" y2="1">
                  <stop offset="0%" stopColor="var(--danger)" stopOpacity={0.4} />
                  <stop offset="100%" stopColor="var(--danger)" stopOpacity={0.05} />
                </linearGradient>
              </defs>
              
              <CartesianGrid strokeDasharray="3 3" stroke="var(--border-subtle)" />
              
              <XAxis 
                type="number" 
                dataKey="time" 
                tick={{ fill: 'var(--text-tertiary)', fontSize: 10, fontFamily: 'JetBrains Mono' }} 
                axisLine={false} 
                tickLine={false}
                tickMargin={8}
                tickFormatter={(v) => new Date(v).toLocaleTimeString()}
              />
              
              <YAxis 
                type="number" 
                tick={{ fill: 'var(--text-tertiary)', fontSize: 10, fontFamily: 'JetBrains Mono' }} 
                axisLine={false} 
                tickLine={false}
                tickFormatter={formatLatency}
                domain={['auto', 'auto']}
              />
              
              <Tooltip 
                contentStyle={{ 
                  backgroundColor: 'var(--bg-elevated)', 
                  border: '1px solid var(--border-default)',
                  borderRadius: '10px',
                  color: 'var(--text-primary)',
                  boxShadow: 'var(--shadow-xl)',
                  padding: '10px 12px',
                }}
                formatter={(value: number) => [formatLatency(value), '']}
              />
              
              <Legend 
                wrapperStyle={{ paddingTop: '8px' }} 
                verticalAlign="top"
              />
              
              <Area dataKey="p50" type="monotone" fill="url(#gradientP50)" stroke="var(--accent-primary)" strokeWidth={2} opacity={0.8} />
              <Area dataKey="p99" type="monotone" fill="url(#gradientP99)" stroke="var(--warning)" strokeWidth={1.5} opacity={0.6} />
              <Area dataKey="p999" type="monotone" fill="url(#gradientP999)" stroke="var(--danger)" strokeWidth={1} opacity={0.5} />
            </AreaChart>
          </ResponsiveContainer>
        </div>
      )}

      {/* Allocation Stats */}
      <div className="grid grid-cols-3 gap-3">
        <AllocMetric
          label="CURRENT"
          value={snapshot?.hot_path_allocations ?? 0}
          unit="allocs"
          icon={<Database className="w-4 h-4" />}
        />
        <AllocMetric
          label="PEAK"
          value={snapshot?.peak_allocations ?? 0}
          unit="allocs"
          icon={<TrendingUp className="w-4 h-4" />}
        />
        <AllocMetric
          label="BYTES"
          value={snapshot?.hot_path_bytes ?? 0}
          unit="B"
          icon={<Database className="w-4 h-4" />}
        />
      </div>

      {/* Realtime Stats */}
      {snapshot && (
        <div className="mt-4 pt-4 border-t border-[var(--border-subtle)] grid grid-cols-3 gap-3 text-center relative z-10">
          <StatItem
            label="NODES PROCESSED"
            value={snapshot.nodes_processed.toString()}
            icon={<Zap className="w-4 h-4 mx-auto mb-1" />}
            color="var(--accent-primary)"
          />
          <StatItem
            label="CUTOFF SKIPPED"
            value={snapshot.nodes_skipped_cutoff.toString()}
            icon={<Minus className="w-4 h-4 mx-auto mb-1 text-[var(--warning)]" />}
            color="var(--warning)"
          />
          <StatItem
            label="MAX HEIGHT"
            value={snapshot.max_height_reached.toString()}
            icon={<TrendingUp className="w-4 h-4 mx-auto mb-1" />}
            color="var(--accent-primary)"
          />
        </div>
      )}
    </div>
  )
}

interface LatencyMetricProps {
  label: string
  value: number
  icon: React.ReactNode
}

function LatencyMetric({ label, value, icon }: LatencyMetricProps) {
  return (
    <div className={cn('card p-3 relative overflow-hidden', 'text-center')}>
      <div className="flex items-center justify-center gap-2 mb-2">
        {icon}
        <span className="text-[11px] font-medium text-[var(--text-tertiary)] uppercase tracking-wider">{label}</span>
      </div>
      <div className={cn('font-mono text-[14px] tabular-nums', getLatencyColor(value))}>
        {formatLatency(value)}
      </div>
      <div className="text-[11px] text-[var(--text-tertiary)] mt-1 transition-all duration-500">
        {value < 1000 && '✅' } {value < 5000 && '✓' } {value < 10000 && '▲' } {value >= 10000 && '⚠'}
      </div>
    </div>
  )
}

interface AllocMetricProps {
  label: string
  value: number
  unit: string
  icon: React.ReactNode
}

function AllocMetric({ label, value, unit, icon }: AllocMetricProps) {
  const isZero = value === 0
  return (
    <div className={cn('card p-3 relative overflow-hidden text-center', isZero && 'border border-[var(--accent-primary)]')}>
      <div className="flex items-center justify-center gap-2 mb-1">
        {icon}
        <span className="text-[11px] font-medium text-[var(--text-tertiary)] uppercase tracking-wider">{label}</span>
      </div>
      <div className={cn('font-mono text-[14px] tabular-nums', isZero ? 'text-[var(--accent-primary)]' : 'text-[var(--text-primary)]')}>
        {formatNumber(value)}
        <span className="text-xs font-sans text-[var(--text-tertiary)] ml-1">{unit}</span>
      </div>
    </div>
  )
}

interface StatItemProps {
  label: string
  value: string
  icon: React.ReactNode
  color?: string
}

function StatItem({ label, value, icon, color = 'var(--text-tertiary)' }: StatItemProps) {
  return (
    <div className="card p-3">
      {icon}
      <div className="font-mono text-lg">{value}</div>
      <div className="text-xs text-[var(--text-tertiary)] mt-1">{label}</div>
    </div>
  )
}