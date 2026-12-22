'use client'

import { cn, formatNumber } from '@/lib/utils'
import { TelemetrySnapshot } from '@/lib/types'
import { BarChart, Bar, XAxis, YAxis, CartesianGrid, Tooltip, ResponsiveContainer, Cell } from 'recharts'
import { Activity, Zap, Database, TrendingUp, TrendingDown } from 'lucide-react'
import { useMemo } from 'react'

interface FeaturePanelProps {
  snapshot: TelemetrySnapshot | null
  isPaused: boolean
}

export function FeaturePanel({ snapshot, isPaused }: FeaturePanelProps) {
  const features = useMemo(() => {
    if (!snapshot || snapshot.feature_values.length === 0) return []
    return snapshot.feature_names.map((name, i) => ({
      name,
      value: snapshot.feature_values[i],
      index: i,
    }))
  }, [snapshot])

  // Categorize features
  const coreFeatureNames = ['mid_price', 'spread', 'obi', 'obi_ema', 'trade_vwap_10', 'vwap_divergence', 'mid_ema', 'spread_ma', 'depth_ratio']
  const coreFeatures = features.filter(f => coreFeatureNames.includes(f.name))
  const extendedFeatures = features.filter(f => !coreFeatureNames.includes(f.name))

  if (!snapshot) {
    return (
      <div className="card glass-strong p-6 animate-pulse">
        <div className="flex items-center justify-between mb-6">
          <div className="flex items-center gap-2">
            <Activity className="w-5 h-5 text-[var(--accent-primary)] animate-spin" />
            <h2 className="font-display text-lg font-semibold">Feature Vector</h2>
          </div>
          <span className="text-[11px] text-[var(--text-tertiary)]">0 features</span>
        </div>
        <div className="space-y-2">
          {[1, 2, 3, 4, 5].map((i) => (
            <div key={i} className="h-10 skeleton rounded-lg" />
          ))}
        </div>
      </div>
    )
  }

  return (
    <div className="card glass-strong p-6 relative overflow-hidden noise-overlay">
      {/* Header */}
      <div className="flex items-center justify-between mb-6 relative z-10">
        <div className="flex items-center gap-2">
          <Zap className="w-5 h-5 text-[var(--accent-primary)]" />
          <h2 className="font-display text-lg font-semibold">Feature Vector</h2>
        </div>
        <div className="flex items-center gap-3">
          <span className="text-[11px] text-[var(--text-tertiary)] font-mono tabular-nums">
            {features.length} features
          </span>
          <ZeroAllocBadge allocs={snapshot.hot_path_allocations} />
        </div>
      </div>

      {/* Core Features Grid */}
      <div className="grid grid-cols-2 md:grid-cols-3 lg:grid-cols-4 gap-3 mb-6 relative z-10">
        {coreFeatures.map((feature) => (
          <FeatureCard key={feature.name} feature={feature} />
        ))}
        {coreFeatures.length === 0 && (
          <div className="col-span-full text-center py-8 text-[var(--text-tertiary)]">
            No core features defined
          </div>
        )}
      </div>

      {/* Extended Features */}
      {extendedFeatures.length > 0 && (
        <div className="relative z-10 mb-6">
          <div className="flex items-center justify-between mb-3">
            <h3 className="text-[10px] font-medium text-[var(--text-tertiary)] uppercase tracking-wider">
              Extended Features ({extendedFeatures.length})
            </h3>
          </div>
          <div className="grid grid-cols-2 md:grid-cols-3 gap-2">
            {extendedFeatures.map((feature) => (
              <CompactFeatureCard key={feature.name} feature={feature} />
            ))}
          </div>
        </div>
      )}

      {/* Bar Chart Visualization */}
      <div className="relative z-10 h-56 md:h-64">
        <ResponsiveContainer width="100%" height="100%">
          <BarChart data={features} layout="vertical" margin={{ top: 10, right: 10, left: 0, bottom: 0 }}>
            <CartesianGrid 
              strokeDasharray="4 4" 
              stroke="var(--border-subtle)" 
              vertical={false} 
              horizontal={false}
            />
            <XAxis 
              type="number" 
              tick={{ fill: 'var(--text-tertiary)', fontSize: 10, fontFamily: 'JetBrains Mono' }} 
              axisLine={false} 
              tickLine={false}
              tickFormatter={(v) => formatNumber(v, 2, { compact: true })}
            />
            <YAxis 
              type="category" 
              dataKey="name" 
              width={140} 
              tick={{ fill: 'var(--text-secondary)', fontSize: 10, fontFamily: 'Space Grotesk' }} 
              axisLine={false} 
              tickLine={false}
              tickMargin={8}
            />
            <Tooltip 
              contentStyle={{ 
                backgroundColor: 'var(--bg-elevated)', 
                border: '1px solid var(--border-default)',
                borderRadius: '10px',
                color: 'var(--text-primary)',
                boxShadow: 'var(--shadow-xl)',
                padding: '12px 16px',
              }}
              formatter={(value: number, name: string) => [formatNumber(value, 4), '']}
              labelFormatter={(name: string) => name.replace(/_/g, ' ').replace(/\b\w/g, l => l.toUpperCase())}
            />
            <Bar 
              dataKey="value" 
              radius={[0, 8, 8, 0]}
              maxBarSize={28}
            >
              {features.map((_, i) => (
                <Cell 
                  key={i} 
                  fill={getFeatureColor(i, features[i].name)} 
                />
              ))}
            </Bar>
          </BarChart>
        </ResponsiveContainer>
      </div>
    </div>
  )
}

function getFeatureColor(index: number, name: string): string {
  const colors = [
    'var(--accent-primary)',
    'var(--chart-2)',
    'var(--chart-3)',
    'var(--chart-4)',
    'var(--chart-5)',
    'var(--chart-6)',
  ]
  
  // Special colors for specific features
  if (name.includes('ema') || name.includes('rolling') || name.includes('vwap')) {
    return 'var(--chart-5)'
  }
  if (name.includes('obi') || name.includes('imbalance')) {
    return 'var(--chart-3)'
  }
  if (name.includes('spread')) {
    return 'var(--chart-4)'
  }
  if (name.includes('mid') || name.includes('price')) {
    return 'var(--accent-primary)'
  }
  
  return colors[index % colors.length]
}

interface ZeroAllocBadgeProps {
  allocs: number
}

function ZeroAllocBadge({ allocs }: ZeroAllocBadgeProps) {
  const isZero = allocs === 0
  return (
    <div className={cn(
      'flex items-center gap-1.5 px-2.5 py-1 rounded-full text-[10px] font-mono font-medium',
      isZero 
        ? 'bg-[var(--success-muted)] text-[var(--success)]' 
        : 'bg-[var(--danger-muted)] text-[var(--danger)]'
    )}>
      <Database className="w-3 h-3" />
      {isZero ? '0 ALLOCS' : `${allocs} allocs`}
    </div>
  )
}

interface FeatureCardProps {
  feature: { name: string; value: number; index: number }
}

function FeatureCard({ feature }: FeatureCardProps) {
  const displayName = feature.name
    .replace(/_/g, ' ')
    .replace(/\b\w/g, l => l.toUpperCase())
  
  const absValue = Math.abs(feature.value)
  const isPositive = feature.value > 0
  const isNegative = feature.value < 0
  const color = isPositive ? 'var(--success)' : isNegative ? 'var(--danger)' : 'var(--accent-primary)'

  return (
    <div className="card p-3 relative overflow-hidden group transition-all duration-200 hover:border-[var(--border-emphasis)] hover:shadow-lg">
      <div className="absolute inset-0 bg-gradient-to-br from-[var(--accent-primary)]/5 to-transparent opacity-0 group-hover:opacity-100 transition-opacity" />
      
      <div className="relative flex items-baseline justify-between mb-2">
        <span className="text-[10px] font-medium text-[var(--text-tertiary)] truncate pr-2 max-w-[120px]">{displayName}</span>
        <span className={cn('font-mono text-sm tabular-nums font-medium flex-shrink-0', color)}>
          {feature.value >= 0 ? '+' : ''}{feature.value.toFixed(4)}
        </span>
      </div>
      
      <div className="relative h-2 bg-[var(--bg-tertiary)] rounded-full overflow-hidden">
        <div 
          className="h-full rounded-full transition-all duration-500 ease-out"
          style={{ 
            width: `${Math.min(absValue * 100, 100)}%`,
            background: `linear-gradient(90deg, ${color}, ${color}dd)`
          }}
        />
      </div>
      
      <div className="absolute bottom-0 right-0 w-16 h-16 bg-gradient-to-tl from-transparent to-[var(--accent-primary)]/10 opacity-0 group-hover:opacity-100 transition-opacity rounded-bl-xl" />
    </div>
  )
}

interface CompactFeatureCardProps {
  feature: { name: string; value: number; index: number }
}

function CompactFeatureCard({ feature }: CompactFeatureCardProps) {
  const displayName = feature.name
    .replace(/_/g, ' ')
    .replace(/\b\w/g, l => l.toUpperCase())
  
  const isPositive = feature.value > 0
  const isNegative = feature.value < 0

  return (
    <div className="card p-2.5 flex items-center justify-between hover:border-[var(--border-emphasis)] transition-colors">
      <span className="text-[10px] text-[var(--text-tertiary)] truncate pr-2 max-w-[100px]">{displayName}</span>
      <span className={cn(
        'font-mono text-sm tabular-nums font-medium flex-shrink-0',
        isPositive && 'text-[var(--success)]',
        isNegative && 'text-[var(--danger)]'
      )}>
        {feature.value.toFixed(4)}
      </span>
    </div>
  )
}