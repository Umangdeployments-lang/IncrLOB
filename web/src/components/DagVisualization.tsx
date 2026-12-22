'use client'

import { cn, formatLatency, formatNumber, getLatencyColor } from '@/lib/utils'
import type { TelemetrySnapshot, DagNode, DagEdge } from '@/lib/types'
import { GitBranch, Zap, Eye, Minimize2, Maximize2, Microscope, Activity, Network } from 'lucide-react'
import { useState, useRef, useEffect, useCallback, useMemo } from 'react'

interface DagVisualizationProps {
  snapshot: TelemetrySnapshot | null
  isPaused: boolean
}

function generateNodeGraph(featureNames: string[]): DagNode[] {
  const nodes: DagNode[] = []
  const cols = 4
  const rows = Math.ceil(featureNames.length / cols)
  
  // Add input nodes (first 6)
  const inputNames = ['BEST_BID_PRICE', 'BEST_ASK_PRICE', 'BEST_BID_QTY', 'BEST_ASK_QTY', 'LAST_TRADE_PRICE', 'LAST_TRADE_QTY']
  inputNames.forEach((name, i) => {
    nodes.push({
      id: `input_${i}`,
      name,
      type: 'input',
      height: 0,
      value: 0,
      active: true,
      cutoffSkip: false,
      x: i * 180 + 100,
      y: 80,
    })
  })

  // Add feature nodes in grid
  featureNames.forEach((name, i) => {
    const col = i % cols
    const row = Math.floor(i / cols)
    
    const isStateful = ['ema', 'rolling', 'vwap'].some(kw => name.includes(kw))
    
    const active = Math.random() > 0.3
    const cutoffSkip = Math.random() > 0.7
    
    nodes.push({
      id: `feat_${i}`,
      name: name.length > 14 ? name.slice(0, 12) + '..' : name,
      type: isStateful ? 'stateful' : 'compute',
      height: row + 1,
      value: Math.random() * 100,
      active,
      cutoffSkip,
      x: 200 + col * 200,
      y: 160 + row * 60,
    })
  })

  // Add output nodes
  const lastIdx = featureNames.length
  nodes.push({
    id: `output_0`,
    name: 'mid_price',
    type: 'output',
    height: featureNames.length > 0 ? 1 : 0,
    value: Math.random() * 100,
    active: true,
    cutoffSkip: false,
    x: 200 + (featureNames.length % cols) * 200 + 50,
    y: 160 + Math.floor(featureNames.length / cols) * 60 + 50,
  })

  nodes.push({
    id: `output_1`,
    name: 'obi',
    type: 'output',
    height: featureNames.length > 0 ? 1 : 0,
    value: Math.random() * 100,
    active: true,
    cutoffSkip: false,
    x: 400 + (featureNames.length % cols) * 200,
    y: 160 + Math.floor(featureNames.length / cols) * 60 + 50,
  })

  return nodes
}

function generateEdges(nodes: DagNode[]): DagEdge[] {
  const edges: DagEdge[] = []
  const inputNodes = nodes.filter(n => n.type === 'input')
  const computeNodes = nodes.filter(n => n.type !== 'input')
  const outputNodes = nodes.filter(n => n.type === 'output')
  
  // Connect inputs to first layer
  computeNodes.slice(0, 4).forEach((node, i) => {
    const input = inputNodes[i % inputNodes.length]
    edges.push({
      from: input.id,
      to: node.id,
      path: generateBezierPath(input.x, input.y, node.x, node.y, -80),
      active: node.active,
    })
  })
  
  // Connect compute nodes in layers
  for (let i = 1; i < computeNodes.length; i++) {
    const from = computeNodes[i - 1]
    const to = computeNodes[i]
    if (from && to) {
      edges.push({
        from: from.id,
        to: to.id,
        path: generateBezierPath(from.x, from.y, to.x, to.y, -40),
        active: to.active,
      })
    }
  }
  
  // Connect to outputs
  computeNodes.slice(-2).forEach((node, i) => {
    const output = outputNodes[i] || { id: `output_${i}`, name: 'output', type: 'output', height: 0, value: 0, active: true, cutoffSkip: false, x: 0, y: 0 }
    edges.push({
      from: node.id,
      to: output.id,
      path: generateBezierPath(node.x, node.y, output.x, output.y, -40),
      active: output.active,
    })
  })
  
  return edges
}

function generateBezierPath(x1: number, y1: number, x2: number, y2: number, offsetY: number): string {
  const midX = (x1 + x2) / 2
  const cp1x = x1 + (x2 - x1) * 0.25
  const cp1y = y1 + offsetY
  const cp2x = x2 - (x2 - x1) * 0.25
  const cp2y = y2 - offsetY
  return `M ${x1} ${y1} C ${cp1x} ${cp1y} ${cp2x} ${cp2y} ${x2} ${y2}`
}

function highlightEdge(nodeId: string) {
  console.log('Highlighting node:', nodeId)
}

function resetEdge() {}

interface StatBoxProps {
  label: string
  value: string
  color?: string
}

function StatBox({ label, value, color = 'var(--text-tertiary)' }: StatBoxProps) {
  return (
    <div className="bg-[var(--bg-tertiary)] rounded-lg p-3 flex flex-col items-center">
      <div className="font-mono text-[11px] text-[var(--text-tertiary)] uppercase tracking-wider">{label}</div>
      <div className="font-mono text-xl font-bold">{value}</div>
    </div>
  )
}

export function DagVisualization({ snapshot, isPaused }: DagVisualizationProps) {
  const [expanded, setExpanded] = useState(false)
  const [layoutEngine, setLayoutEngine] = useState<'grid' | 'circular' | 'force' | 'none'>('grid')
  const nodeRefs = useRef<Map<string, SVGSVGElement>>(new Map())

  // Generate DAG nodes from feature names
  const dagNodes = useMemo(() => {
    if (!snapshot || snapshot.feature_names.length === 0) return []
    return generateNodeGraph(snapshot.feature_names)
  }, [snapshot])

  const dagEdges = useMemo(() => {
    if (!snapshot || snapshot.feature_names.length === 0) return []
    return generateEdges(dagNodes)
  }, [dagNodes])

  // Resize observer
  useEffect(() => {
    if (typeof window !== 'undefined') {
      const handleResize = () => {
        setLayoutEngine(prev => {
          const width = window.innerWidth
          return width < 640 ? 'grid' : width < 1024 ? 'circular' : 'force'
        })
      }
      handleResize()
      window.addEventListener('resize', handleResize)
      return () => window.removeEventListener('resize', handleResize)
    }
  }, [])

  return (
    <div className="relative">
      {/* Header */}
      <div className="flex items-center justify-between mb-6 animate-in">
        <div className="flex items-center gap-2">
          <Network className="w-5 h-5 text-[var(--accent-primary)]" />
          <h2 className="font-display text-lg font-semibold">
            DAG Execution Graph
            <span className="text-[11px] bg-[var(--accent-primary)]/20 text-[var(--accent-primary)] px-2 py-0.5 rounded font-mono ml-2">
              {dagNodes.length} nodes
            </span>
          </h2>
        </div>
        <div className="flex items-center gap-2 text-xs text-[var(--text-tertiary)]">
          {expanded ? (
            <>
              <Minimize2 className="w-4 h-4 hover:text-[var(--accent-primary)] transition-colors" />
              <span className="hidden sm:inline">Minimize</span>
            </>
          ) : (
            <>
              <Maximize2 className="w-4 h-4 hover:text-[var(--accent-primary)] transition-colors" />
              <span className="hidden sm:inline">Expand</span>
            </>
          )}
          <button
            onClick={() => setLayoutEngine(prev => {
              if (prev === 'grid') return 'circular'
              if (prev === 'circular') return 'force'
              return 'grid'
            })}
            className="px-2 py-1 rounded bg-[var(--bg-tertiary)] hover:bg-[var(--border-subtle)] transition-colors text-[10px]"
            aria-label="Change layout engine"
          >
            {layoutEngine}
          </button>
        </div>
      </div>

      {/* DAG Canvas */}
      <div className={cn(
        'relative aspect-[4/3] bg-[var(--bg-secondary)] rounded-lg overflow-hidden shadow-lg border border-[var(--border-subtle)]',
        expanded && 'lg:h-[600px]'
      )}>
        <svg 
          className="w-full h-full"
          viewBox="0 0 1200 800"
          preserveAspectRatio="xMidYMid meet"
        >
          {/* Background grid */}
          <g stroke="var(--border-subtle)" strokeWidth="1" opacity="0.3">
            {Array.from({ length: 20 }).map((_, i) => (
              <line key={i} x1={0} y1={i * 40} x2={1200} y2={i * 40} />
            ))}
            {Array.from({ length: 30 }).map((_, i) => (
              <line key={i} x1={i * 40} y1={0} x2={i * 40} y2={800} />
            ))}
          </g>

          {/* Edges */}
          {dagEdges.map((edge, i) => (
            <path
              key={`edge-${i}`}
              d={edge.path}
              stroke={edge.active ? 'var(--accent-primary)' : 'var(--border-subtle)'}
              strokeWidth={edge.active ? 2 : 1.5}
              strokeOpacity={1}
              fill="none"
              cursor="pointer"
              onMouseEnter={() => highlightEdge(edge.from)}
              onMouseLeave={resetEdge}
            />
          ))}

          {/* Nodes */}
          {dagNodes.map((node, i) => (
            <g key={`node-${node.id}`} transform={`translate(${node.x}, ${node.y})`}>
              <DagNode
                node={node}
                ref={svgRef => {
                  if (svgRef) nodeRefs.current.set(node.id, svgRef)
                }}
              />
            </g>
          ))}
        </svg>

        {/* Legend */}
        <div className="absolute bottom-3 left-3 right-3 px-3 py-2 text-xs glass-strong rounded-xl border border-[var(--border-subtle)]">
          <div className="flex items-center gap-2 text-[10px]">
            <span 
              className={cn('w-8 h-8 rounded flex items-center justify-center', 'bg-[var(--accent-primary)]/20', 'text-[var(--accent-primary)]')}
            >
              <Zap className="w-3 h-3" />
              Recomputed
            </span>
            <span 
              className={cn('w-8 h-8 rounded flex items-center justify-center', 'bg-[var(--chart-3)]/20', 'text-[var(--chart-3)]')}
            >
              <Eye className="w-3 h-3" />
              Cutoff Skip
            </span>
            <span 
              className={cn('w-8 h-8 rounded flex items-center justify-center', 'bg-[var(--border-subtle)]', 'text-[var(--text-tertiary)]')}
            >
              <Activity className="w-3 h-3" />
              Idle
            </span>
            <span 
              className={cn('w-8 h-8 rounded flex items-center justify-center', 'bg-[var(--border-default)]', 'text-[var(--text-tertiary)]')}
            >
              <Network className="w-3 h-3" />
              Input
            </span>
          </div>
        </div>
      </div>

      {/* Stats Panel */}
      {snapshot && (
        <div className="mt-4 grid grid-cols-4 gap-2 pt-4 border-t border-[var(--border-subtle)]">
          <StatBox label="TOTAL NODES" value={dagNodes.length.toString()} />
          <StatBox label="RECOMPUTED" value={snapshot.nodes_processed.toString()} color="var(--accent-primary)" />
          <StatBox label="CUTOFF SKIPPED" value={snapshot.nodes_skipped_cutoff.toString()} color="var(--warning)" />
          <StatBox label="MAX HEIGHT" value={snapshot.max_height_reached.toString()} />
        </div>
      )}

      {/* Control Buttons */}
      {!snapshot && (
        <div className="mt-4 text-center">
          <button
            onClick={() => console.log('DAG generation feature coming soon')}
            className="btn btn-sm btn-primary"
          >
            Generate DAG
          </button>
        </div>
      )}
    </div>
  )
}

function DagNode({ node, ref }: { node: DagNode; ref: React.Ref<SVGSVGElement> }) {
  const colors = {
    input: 'var(--border-default)',
    compute: 'var(--accent-primary)',
    stateful: 'var(--chart-5)',
    output: 'var(--success)',
  }

  const nodeColor = colors[node.type as keyof typeof colors] || 'var(--accent-primary)'
  const isActive = node.active && !node.cutoffSkip
  const isCutoff = node.cutoffSkip

  return (
    <svg ref={ref} className="w-24 h-20" viewBox="0 0 100 70">
      <defs>
        <filter id={`glow-${node.id}`} x="-50%" y="-50%" width="200%" height="200%">
          <feGaussianBlur stdDeviation="3" result="coloredBlur" />
          <feMerge>
            <feMergeNode in="coloredBlur" />
            <feMergeNode in="SourceGraphic" />
          </feMerge>
        </filter>
      </defs>
      
      {/* Node background */}
      <rect
        x="5"
        y="5"
        width="90"
        height="60"
        rx="8"
        fill={isActive ? nodeColor : 'var(--bg-tertiary)'}
        stroke={isActive ? nodeColor : 'var(--border-subtle)'}
        strokeWidth={isActive ? 2 : 1}
        opacity={isActive ? 1 : 0.5}
        filter={isActive ? `url(#glow-${node.id})` : 'none'}
      />
      
      {/* Node type indicator */}
      <circle
        cx="15"
        cy="15"
        r="6"
        fill={node.type === 'input' ? 'var(--border-default)' : node.type === 'output' ? 'var(--success)' : node.type === 'stateful' ? 'var(--chart-5)' : 'var(--accent-primary)'}
      />
      
      {/* Node name */}
      <text
        x="50"
        y="28"
        textAnchor="middle"
        fontFamily="JetBrains Mono, monospace"
        fontSize="9"
        fontWeight="600"
        fill="var(--text-primary)"
      >
        {node.name}
      </text>
      
      {/* Value */}
      <text
        x="50"
        y="42"
        textAnchor="middle"
        fontFamily="JetBrains Mono, monospace"
        fontSize="10"
        fill={isActive ? 'var(--text-inverse)' : 'var(--text-secondary)'}
      >
        {node.value.toFixed(1)}
      </text>
      
      {/* Height badge */}
      <text
        x="88"
        y="15"
        textAnchor="end"
        fontFamily="JetBrains Mono, monospace"
        fontSize="7"
        fill="var(--text-tertiary)"
      >
        H{node.height}
      </text>
      
      {/* Cutoff indicator */}
      {isCutoff && (
        <g>
          <circle cx="85" cy="55" r="8" fill="var(--chart-3)" opacity="0.3" />
          <text
            x="85"
            y="58"
            textAnchor="middle"
            fontFamily="JetBrains Mono, monospace"
            fontSize="7"
            fill="var(--chart-3)"
            fontWeight="bold"
          >
            ⊘
          </text>
        </g>
      )}
      
      {/* Active pulse */}
      {isActive && (
        <animate
          attributeName="opacity"
          values="1;0.5;1"
          dur="1.5s"
          repeatCount="indefinite"
        />
      )}
    </svg>
  )
}