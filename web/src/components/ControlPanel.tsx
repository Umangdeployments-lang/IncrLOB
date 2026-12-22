'use client'

import { cn, formatNumber } from '@/lib/utils'
import { TelemetrySnapshot } from '@/lib/types'
import { Play, Pause, RefreshCw, Trash2, Terminal, Send, Zap, Database, Settings, ChevronDown, CheckCircle, AlertCircle } from 'lucide-react'
import { useState, useRef, useEffect } from 'react'

interface ControlPanelProps {
  snapshot: TelemetrySnapshot | null
  status: 'connecting' | 'connected' | 'disconnected' | 'error'
  onSendCommand: (command: string) => void
  isPaused: boolean
  onPauseToggle: () => void
}

export function ControlPanel({ snapshot, status, onSendCommand, isPaused, onPauseToggle }: ControlPanelProps) {
  const [commandInput, setCommandInput] = useState('')
  const [commandHistory, setCommandHistory] = useState<string[]>([])
  const [showHistory, setShowHistory] = useState(false)
  const [recentCommands, setRecentCommands] = useState<string[]>([])
  const inputRef = useRef<HTMLInputElement>(null)
  const [toasts, setToasts] = useState<{id: string, message: string, type: 'success' | 'error' | 'info'}[]>([])

  useEffect(() => {
    const saved = localStorage.getItem('incrlob-command-history')
    if (saved) {
      try {
        setCommandHistory(JSON.parse(saved))
        setRecentCommands(JSON.parse(saved).slice(-10))
      } catch {}
    }
  }, [])

  const addToast = (message: string, type: 'success' | 'error' | 'info' = 'info') => {
    const id = Math.random().toString(36).substr(2, 9)
    setToasts(prev => [...prev, { id, message, type }])
    setTimeout(() => {
      setToasts(prev => prev.filter(t => t.id !== id))
    }, 3000)
  }

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault()
    if (!commandInput.trim()) return
    
    if (status !== 'connected') {
      addToast('Not connected to server', 'error')
      return
    }
    
    onSendCommand(commandInput.trim())
    addToast(`Sent: ${commandInput.trim()}`, 'success')
    
    const newHistory = [...commandHistory, commandInput.trim()].slice(-50)
    setCommandHistory(newHistory)
    setRecentCommands(newHistory.slice(-10))
    localStorage.setItem('incrlob-command-history', JSON.stringify(newHistory))
    setCommandInput('')
    setShowHistory(false)
    inputRef.current?.focus()
  }

  const handleQuickCommand = (cmd: string) => {
    if (status !== 'connected') {
      addToast('Not connected to server', 'error')
      return
    }
    onSendCommand(cmd)
    addToast(`Sent: ${cmd}`, 'success')
    const newHistory = [...commandHistory, cmd].slice(-50)
    setCommandHistory(newHistory)
    setRecentCommands(newHistory.slice(-10))
    localStorage.setItem('incrlob-command-history', JSON.stringify(newHistory))
  }

  const clearHistory = () => {
    setCommandHistory([])
    setRecentCommands([])
    localStorage.removeItem('incrlob-command-history')
    addToast('Command history cleared', 'info')
  }

  return (
    <div className="card glass-strong p-6 relative overflow-hidden noise-overlay">
      <div className="flex items-center justify-between mb-6">
        <div className="flex items-center gap-2">
          <Terminal className="w-5 h-5 text-[var(--accent-primary)]" />
          <h2 className="font-display text-lg font-semibold">Control Panel</h2>
        </div>
        <div className="flex items-center gap-2">
          <StatusBadge status={status} />
        </div>
      </div>

      {/* Engine Controls */}
      <div className="flex flex-wrap gap-2 mb-6">
        <button
          onClick={onPauseToggle}
          disabled={status !== 'connected'}
          className={cn(
            'btn btn-primary',
            isPaused ? 'bg-[var(--warning)] text-[var(--text-inverse)]' : ''
          )}
        >
          {isPaused ? <Play className="w-4 h-4" /> : <Pause className="w-4 h-4" />}
          {isPaused ? 'Resume' : 'Pause'} Engine
        </button>
        
        <button
          onClick={() => handleQuickCommand('reset')}
          disabled={status !== 'connected'}
          className="btn btn-secondary"
        >
          <RefreshCw className="w-4 h-4" />
          Reset
        </button>
        
        <button
          onClick={() => handleQuickCommand('snapshot')}
          disabled={status !== 'connected'}
          className="btn btn-secondary"
        >
          <Zap className="w-4 h-4" />
          Snapshot
        </button>
        
        <button
          onClick={() => handleQuickCommand('flush_allocs')}
          disabled={status !== 'connected'}
          className="btn btn-secondary"
        >
          <Database className="w-4 h-4" />
          Flush Allocs
        </button>
      </div>

      {/* Command Input */}
      <form onSubmit={handleSubmit} className="relative mb-4">
        <div className="relative">
          <Terminal className="absolute left-3 top-1/2 -translate-y-1/2 w-4 h-4 text-[var(--text-tertiary)]" />
          <input
            ref={inputRef}
            type="text"
            value={commandInput}
            onChange={(e) => setCommandInput(e.target.value)}
            onFocus={() => setShowHistory(true)}
            onBlur={() => setTimeout(() => setShowHistory(false), 200)}
            placeholder="Enter command (pause, resume, reset, config, snapshot...)"
            className={cn('input pl-10 pr-24', 'bg-[var(--bg-secondary)] border-[var(--border-subtle)]')}
            disabled={status !== 'connected'}
            autoComplete="off"
          />
          <div className="absolute right-2 top-1/2 -translate-y-1/2 flex items-center gap-1">
            <button
              type="submit"
              disabled={!commandInput.trim() || status !== 'connected'}
              className="btn btn-sm btn-primary"
              aria-label="Send command"
            >
              <Send className="w-4 h-4" />
            </button>
            <button
              type="button"
              onClick={() => setShowHistory(!showHistory)}
              className="btn btn-sm btn-ghost"
              aria-label={showHistory ? 'Hide history' : 'Show history'}
            >
              <ChevronDown className={cn('w-4 h-4', showHistory && 'rotate-180')} />
            </button>
          </div>
        </div>

        {/* Command History Dropdown */}
        {showHistory && recentCommands.length > 0 && (
          <div className="absolute bottom-full left-0 right-0 mb-2 glass-strong rounded-xl border border-[var(--border-default)] shadow-xl max-h-64 overflow-y-auto z-[var(--z-dropdown)] animate-in">
            <div className="flex items-center justify-between px-3 py-2 border-b border-[var(--border-subtle)]">
              <span className="text-[10px] font-medium text-[var(--text-tertiary)] uppercase tracking-wider">Recent Commands</span>
              <button
                type="button"
                onClick={clearHistory}
                className="text-[10px] text-[var(--text-tertiary)] hover:text-[var(--danger)] flex items-center gap-1"
              >
                <Trash2 className="w-3 h-3" />
                Clear
              </button>
            </div>
            <div className="p-1">
              {recentCommands.slice().reverse().map((cmd, i) => (
                <button
                  key={i}
                  type="button"
                  onClick={() => {
                    setCommandInput(cmd)
                    inputRef.current?.focus()
                    setShowHistory(false)
                  }}
                  className="w-full px-3 py-2 text-left text-[12px] font-mono text-[var(--text-secondary)] hover:bg-[var(--bg-tertiary)] rounded-lg transition-colors"
                >
                  {cmd}
                </button>
              ))}
            </div>
          </div>
        )}
      </form>

      {/* Quick Actions */}
      <div className="mb-6">
        <p className="text-[10px] font-medium text-[var(--text-tertiary)] uppercase tracking-wider mb-3">Quick Actions</p>
        <div className="flex flex-wrap gap-2">
          {[
            { label: 'Pause', cmd: 'pause', icon: <Pause className="w-3 h-3" />, variant: 'warning' },
            { label: 'Resume', cmd: 'resume', icon: <Play className="w-3 h-3" />, variant: 'success' },
            { label: 'Reset Engine', cmd: 'reset', icon: <RefreshCw className="w-3 h-3" />, variant: 'secondary' },
            { label: 'Take Snapshot', cmd: 'snapshot', icon: <Zap className="w-3 h-3" />, variant: 'primary' },
            { label: 'Flush Allocs', cmd: 'flush_allocs', icon: <Database className="w-3 h-3" />, variant: 'secondary' },
            { label: 'GC Collect', cmd: 'gc', icon: <Trash2 className="w-3 h-3" />, variant: 'secondary' },
          ].map((action) => (
            <button
              key={action.cmd}
              type="button"
              onClick={() => handleQuickCommand(action.cmd)}
              disabled={status !== 'connected'}
              className={cn('btn btn-sm flex items-center gap-1.5', 
                action.variant === 'primary' && 'btn-primary',
                action.variant === 'secondary' && 'btn-secondary',
                action.variant === 'success' && 'bg-[var(--success-muted)] text-[var(--success)] border-[var(--success)]',
                action.variant === 'warning' && 'bg-[var(--warning-muted)] text-[var(--warning)] border-[var(--warning)]'
              )}
            >
              {action.icon} {action.label}
            </button>
          ))}
        </div>
      </div>

      {/* System Info */}
      {snapshot && (
        <div className="grid grid-cols-2 md:grid-cols-4 gap-3 pt-4 border-t border-[var(--border-subtle)]">
          <InfoBox label="TICK RATE" value={`${Math.round(snapshot.tick_count / 100) || 0}/s`} icon={<Zap className="w-4 h-4" />} />
          <InfoBox label="DAG NODES" value={snapshot.feature_names.length.toString()} icon={<Terminal className="w-4 h-4" />} />
          <InfoBox label="ALLOCS" value={snapshot.hot_path_allocations === 0 ? '0 ✓' : snapshot.hot_path_allocations.toString()} 
            icon={<Database className="w-4 h-4" />} 
            color={snapshot.hot_path_allocations === 0 ? 'var(--success)' : 'var(--danger)'} 
          />
          <InfoBox label="CUTOFF %" value={`${((snapshot.nodes_skipped_cutoff / Math.max(1, snapshot.nodes_processed)) * 100).toFixed(1)}%`} icon={<Settings className="w-4 h-4" />} />
        </div>
      )}

      {/* Toasts */}
      <div className="fixed bottom-6 right-6 z-[var(--z-toast)] flex flex-col gap-2 pointer-events-none">
        {toasts.map((toast) => (
          <div 
            key={toast.id}
            className={cn(
              'pointer-events-auto glass-strong rounded-xl border p-3 shadow-xl animate-in flex items-center gap-2',
              toast.type === 'success' && 'border-[var(--success)]',
              toast.type === 'error' && 'border-[var(--danger)]',
              toast.type === 'info' && 'border-[var(--accent-primary)]'
            )}
          >
            {toast.type === 'success' && <CheckCircle className="w-4 h-4 text-[var(--success)]" />}
            {toast.type === 'error' && <AlertCircle className="w-4 h-4 text-[var(--danger)]" />}
            {toast.type === 'info' && <Zap className="w-4 h-4 text-[var(--accent-primary)]" />}
            <span className="text-sm">{toast.message}</span>
          </div>
        ))}
      </div>
    </div>
  )
}

interface StatusBadgeProps {
  status: 'connecting' | 'connected' | 'disconnected' | 'error'
}

function StatusBadge({ status }: StatusBadgeProps) {
  const configs = {
    connected: { color: 'var(--success)', label: 'LIVE', icon: <Zap className="w-3 h-3" /> },
    connecting: { color: 'var(--warning)', label: 'CONNECTING...', icon: <RefreshCw className="w-3 h-3 animate-spin" /> },
    disconnected: { color: 'var(--danger)', label: 'OFFLINE', icon: <AlertCircle className="w-3 h-3" /> },
    error: { color: 'var(--danger)', label: 'ERROR', icon: <AlertCircle className="w-3 h-3" /> },
  }
  
  const config = configs[status]
  
  return (
    <div className={cn('flex items-center gap-1.5 px-2.5 py-1 rounded-full text-[10px] font-mono font-medium', `bg-[${config.color}]/15 text-[${config.color}]`)} style={{ backgroundColor: `${config.color}20` }}>
      {config.icon}
      {config.label}
    </div>
  )
}

interface InfoBoxProps {
  label: string
  value: string
  icon: React.ReactNode
  color?: string
}

function InfoBox({ label, value, icon, color = 'var(--text-primary)' }: InfoBoxProps) {
  return (
    <div className="bg-[var(--bg-tertiary)] rounded-lg p-3 flex items-center gap-2">
      <div className={cn('text-[var(--text-tertiary)]', color && `text-[${color}]`)}>{icon}</div>
      <div className="flex-1 min-w-0">
        <div className="text-[10px] font-medium text-[var(--text-tertiary)] uppercase tracking-wider">{label}</div>
        <div className={cn('font-mono text-sm tabular-nums', color && `text-[${color}]`)}>{value}</div>
      </div>
    </div>
  )
}