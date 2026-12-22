'use client'

import { cn } from '@/lib/utils'
import { TelemetrySnapshot } from '@/lib/types'
import { Search, X, Zap, Terminal, Database, Settings, RefreshCw, Play, Pause, ChevronRight } from 'lucide-react'
import { useEffect, useRef, useState, useCallback } from 'react'

interface CommandItem {
  id: string
  label: string
  description: string
  icon: React.ReactNode
  action: () => void
  shortcut?: string
  category: string
  enabled: boolean
}

interface CommandPaletteProps {
  isOpen: boolean
  onClose: () => void
  snapshot: TelemetrySnapshot | null
  status: 'connecting' | 'connected' | 'disconnected' | 'error'
  isPaused: boolean
}

export function CommandPalette({ isOpen, onClose, snapshot, status, isPaused }: CommandPaletteProps) {
  const [query, setQuery] = useState('')
  const [selectedIndex, setSelectedIndex] = useState(0)
  const inputRef = useRef<HTMLInputElement>(null)
  const listRef = useRef<HTMLDivElement>(null)

  const commands = useCallback((): CommandItem[] => {
    const isConnected = status === 'connected'
    return [
      {
        id: 'pause',
        label: 'Pause Engine',
        description: 'Stop processing new ticks',
        icon: <Pause className="w-4 h-4" />,
        action: () => window.dispatchEvent(new CustomEvent('cmd-pause')),
        shortcut: 'Space',
        category: 'Engine',
        enabled: isConnected && !isPaused,
      },
      {
        id: 'resume',
        label: 'Resume Engine',
        description: 'Continue processing ticks',
        icon: <Play className="w-4 h-4" />,
        action: () => window.dispatchEvent(new CustomEvent('cmd-resume')),
        shortcut: 'Space',
        category: 'Engine',
        enabled: isConnected && isPaused,
      },
      {
        id: 'reset',
        label: 'Reset Engine',
        description: 'Clear state and restart DAG',
        icon: <RefreshCw className="w-4 h-4" />,
        action: () => window.dispatchEvent(new CustomEvent('cmd-reset')),
        category: 'Engine',
        enabled: isConnected,
      },
      {
        id: 'snapshot',
        label: 'Take Snapshot',
        description: 'Capture current state to binary log',
        icon: <Zap className="w-4 h-4" />,
        action: () => window.dispatchEvent(new CustomEvent('cmd-snapshot')),
        category: 'Engine',
        enabled: isConnected,
      },
      {
        id: 'flush-allocs',
        label: 'Flush Allocations',
        description: 'Reset allocation counters',
        icon: <Database className="w-4 h-4" />,
        action: () => window.dispatchEvent(new CustomEvent('cmd-flush-allocs')),
        category: 'Memory',
        enabled: isConnected,
      },
      {
        id: 'gc',
        label: 'Force GC',
        description: 'Trigger garbage collection',
        icon: <Terminal className="w-4 h-4" />,
        action: () => window.dispatchEvent(new CustomEvent('cmd-gc')),
        category: 'Memory',
        enabled: isConnected,
      },
      {
        id: 'settings',
        label: 'Open Settings',
        description: 'Configure dashboard preferences',
        icon: <Settings className="w-4 h-4" />,
        action: () => window.dispatchEvent(new CustomEvent('cmd-settings')),
        shortcut: '⌘,',
        category: 'UI',
        enabled: true,
      },
      {
        id: 'fullscreen',
        label: 'Toggle Fullscreen',
        description: 'Enter/exit fullscreen mode',
        icon: <Zap className="w-4 h-4" />,
        action: () => {
          if (!document.fullscreenElement) {
            document.documentElement.requestFullscreen()
          } else {
            document.exitFullscreen()
          }
        },
        shortcut: 'F',
        category: 'UI',
        enabled: true,
      },
      {
        id: 'command-palette',
        label: 'Close Palette',
        description: 'Close this command palette',
        icon: <X className="w-4 h-4" />,
        action: onClose,
        shortcut: 'Esc',
        category: 'UI',
        enabled: true,
      },
    ]
  }, [status, snapshot, onClose])

  const filteredCommands = commands().filter(cmd => {
    const q = query.toLowerCase()
    return cmd.label.toLowerCase().includes(q) || 
           cmd.description.toLowerCase().includes(q) ||
           cmd.category.toLowerCase().includes(q) ||
           (cmd.shortcut && cmd.shortcut.toLowerCase().includes(q))
  })

  useEffect(() => {
    if (isOpen) {
      setQuery('')
      setSelectedIndex(0)
      setTimeout(() => inputRef.current?.focus(), 50)
    }
  }, [isOpen])

  useEffect(() => {
    if (!isOpen) return

    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        onClose()
      } else if (e.key === 'ArrowDown') {
        e.preventDefault()
        setSelectedIndex(prev => Math.min(prev + 1, filteredCommands.length - 1))
      } else if (e.key === 'ArrowUp') {
        e.preventDefault()
        setSelectedIndex(prev => Math.max(prev - 1, 0))
      } else if (e.key === 'Enter') {
        e.preventDefault()
        if (filteredCommands[selectedIndex]) {
          filteredCommands[selectedIndex].action()
          onClose()
        }
      }
    }

    window.addEventListener('keydown', handleKeyDown)
    return () => window.removeEventListener('keydown', handleKeyDown)
  }, [isOpen, filteredCommands, selectedIndex, onClose])

  useEffect(() => {
    if (listRef.current && filteredCommands[selectedIndex]) {
      const item = listRef.current.querySelector(`[data-index="${selectedIndex}"]`)
      item?.scrollIntoView({ block: 'nearest' })
    }
  }, [selectedIndex, filteredCommands])

  if (!isOpen) return null

  return (
    <div 
      className="fixed inset-0 z-[var(--z-modal)] flex items-start justify-center pt-16 animate-fade-in"
      onClick={onClose}
      role="dialog"
      aria-modal="true"
      aria-label="Command Palette"
    >
      <div className="absolute inset-0 bg-[var(--bg-primary)]/80 backdrop-blur-sm" />
      
      <div className="relative w-full max-w-2xl animate-slide-up glass-strong rounded-xl border border-[var(--border-default)] shadow-xl overflow-hidden">
        {/* Header */}
        <div className="flex items-center gap-3 p-4 border-b border-[var(--border-subtle)]">
          <div className="relative flex-1">
            <Search className="absolute left-3 top-1/2 -translate-y-1/2 w-5 h-5 text-[var(--text-tertiary)]" />
            <input
              ref={inputRef}
              type="text"
              value={query}
              onChange={(e) => {
                setQuery(e.target.value)
                setSelectedIndex(0)
              }}
              placeholder="Type a command..."
              className="w-full bg-transparent border-none outline-none text-lg text-[var(--text-primary)] placeholder-[var(--text-tertiary)] pl-12 pr-4 py-2 font-mono"
              autoFocus
            />
            <kbd className="absolute right-3 top-1/2 -translate-y-1/2 px-2 py-1 text-[10px] bg-[var(--bg-tertiary)] border border-[var(--border-subtle)] rounded text-[var(--text-tertiary)]">
              ⌘K
            </kbd>
          </div>
          <button
            onClick={onClose}
            className="btn btn-icon btn-ghost"
            aria-label="Close"
          >
            <X className="w-5 h-5" />
          </button>
        </div>

        {/* Results */}
        <div ref={listRef} className="max-h-96 overflow-y-auto p-2">
          {filteredCommands.length === 0 ? (
            <div className="px-4 py-8 text-center text-[var(--text-tertiary)]">
              <X className="w-8 h-8 mx-auto mb-2 opacity-50" />
              <p>No commands match "{query}"</p>
            </div>
          ) : (
            <>
              {groupByCategory(filteredCommands).map(([category, cmds]) => (
                <div key={category} className="px-3 py-2">
                  <div className="px-2 py-1 text-[10px] font-medium text-[var(--text-tertiary)] uppercase tracking-wider">
                    {category}
                  </div>
                  {cmds.map((cmd, i) => (
                    <button
                      key={cmd.id}
                      type="button"
                      onClick={() => {
                        cmd.action()
                        onClose()
                      }}
                      disabled={!cmd.enabled}
                      data-index={filteredCommands.findIndex(c => c.id === cmd.id)}
                      className={cn(
                        'w-full px-3 py-2.5 flex items-center gap-3 text-left rounded-lg transition-colors',
                        filteredCommands.findIndex(c => c.id === cmd.id) === selectedIndex
                          ? 'bg-[var(--accent-muted)] text-[var(--accent-primary)]'
                          : 'hover:bg-[var(--bg-tertiary)]',
                        !cmd.enabled && 'opacity-40 cursor-not-allowed'
                      )}
                    >
                      <div className={cn('flex-shrink-0 w-8 h-8 rounded-lg flex items-center justify-center', 
                        filteredCommands.findIndex(c => c.id === cmd.id) === selectedIndex
                          ? 'bg-[var(--accent-primary)] text-[var(--text-inverse)]'
                          : 'bg-[var(--bg-tertiary)] text-[var(--text-secondary)]'
                      )}>
                        {cmd.icon}
                      </div>
                      <div className="flex-1 min-w-0">
                        <div className="font-medium text-sm">{cmd.label}</div>
                        <div className="text-[11px] text-[var(--text-tertiary)] truncate">{cmd.description}</div>
                      </div>
                      {cmd.shortcut && (
                        <kbd className="px-2 py-1 text-[10px] bg-[var(--bg-tertiary)] border border-[var(--border-subtle)] rounded text-[var(--text-tertiary)] font-mono">
                          {cmd.shortcut}
                        </kbd>
                      )}
                    </button>
                  ))}
                </div>
              ))}
            </>
          )}
        </div>

        {/* Footer */}
        <div className="px-4 py-3 border-t border-[var(--border-subtle)] flex items-center justify-between text-[11px] text-[var(--text-tertiary)]">
          <span>{filteredCommands.length} command{filteredCommands.length !== 1 ? 's' : ''} available</span>
          <span className="font-mono">⌘K to close</span>
        </div>
      </div>
    </div>
  )
}

function groupByCategory(commands: CommandItem[]): [string, CommandItem[]][] {
  const groups = new Map<string, CommandItem[]>()
  commands.forEach(cmd => {
    const group = groups.get(cmd.category) || []
    group.push(cmd)
    groups.set(cmd.category, group)
  })
  return Array.from(groups.entries())
}