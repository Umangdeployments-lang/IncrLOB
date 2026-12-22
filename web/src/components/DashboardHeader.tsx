'use client'

import { cn, formatNumber, getStatusColor, getStatusLabel, getStatusDotClass } from '@/lib/utils'
import { Zap, Activity, Database, Wifi, ChevronDown, Keyboard, Settings, Pause, Play, Maximize2, Monitor } from 'lucide-react'
import { useState, useRef, useEffect } from 'react'

interface DashboardHeaderProps {
  status: 'connecting' | 'connected' | 'disconnected' | 'error'
  tickCount: number
  isPaused: boolean
  onPauseToggle: () => void
  onCommandPalette: () => void
  onSettings: () => void
}

export function DashboardHeader({ 
  status, 
  tickCount, 
  isPaused, 
  onPauseToggle, 
  onCommandPalette, 
  onSettings 
}: DashboardHeaderProps) {
  const [isFullscreen, setIsFullscreen] = useState(false)
  const [showShortcuts, setShowShortcuts] = useState(false)
  const dropdownRef = useRef<HTMLDivElement>(null)

  const toggleFullscreen = () => {
    if (!document.fullscreenElement) {
      document.documentElement.requestFullscreen().catch(console.error)
      setIsFullscreen(true)
    } else {
      document.exitFullscreen().catch(console.error)
      setIsFullscreen(false)
    }
  }

  useEffect(() => {
    const handleFullscreenChange = () => {
      setIsFullscreen(!!document.fullscreenElement)
    }
    document.addEventListener('fullscreenchange', handleFullscreenChange)
    return () => document.removeEventListener('fullscreenchange', handleFullscreenChange)
  }, [])

  useEffect(() => {
    const handleClickOutside = (event: MouseEvent) => {
      if (dropdownRef.current && !dropdownRef.current.contains(event.target as Node)) {
        setShowShortcuts(false)
      }
    }
    document.addEventListener('mousedown', handleClickOutside)
    return () => document.removeEventListener('mousedown', handleClickOutside)
  }, [])

  return (
    <header className="sticky top-0 z-[var(--z-sticky)] glass-strong border-b border-[var(--border-subtle)]">
      <div className="max-w-[1920px] mx-auto px-4 md:px-6 lg:px-8">
        <div className="flex items-center justify-between h-14 md:h-16 gap-4">
          {/* Left: Brand & Title */}
          <div className="flex items-center gap-3 md:gap-4 flex-shrink-0">
            <div className="relative flex items-center gap-2">
              <div className="w-8 h-8 rounded-lg bg-gradient-to-br from-[var(--accent-primary)] to-[var(--accent-secondary)] flex items-center justify-center">
                <Zap className="w-5 h-5 text-[var(--text-inverse)]" />
              </div>
              <div className="hidden sm:block">
                <h1 className="font-display text-xl font-bold text-[var(--text-primary)] tracking-tight">IncrLOB</h1>
                <p className="text-[11px] text-[var(--text-tertiary)] font-medium uppercase tracking-wider">Incremental Feature Compiler</p>
              </div>
            </div>
            
            {/* Status Pills */}
            <div className="hidden md:flex items-center gap-2 ml-2 pl-2 border-l border-[var(--border-subtle)]">
              <div className={cn('flex items-center gap-1.5 px-2.5 py-1 rounded-full', getStatusDotClass(status))}>
                <span className={cn('font-mono text-[11px] font-medium', getStatusColor(status))}>
                  {getStatusLabel(status)}
                </span>
              </div>
              
              <div className="flex items-center gap-1.5 px-2.5 py-1 rounded-full bg-[var(--bg-tertiary)] border border-[var(--border-subtle)]">
                <Monitor className="w-3.5 h-3.5 text-[var(--text-tertiary)]" />
                <span className="font-mono text-[11px] tabular-nums text-[var(--text-secondary)]">
                  {formatNumber(tickCount, 0, { compact: true })}
                </span>
                <span className="text-[11px] text-[var(--text-tertiary)]">ticks</span>
              </div>
            </div>
          </div>

          {/* Center: Empty for balance */}

          {/* Right: Controls */}
          <div className="flex items-center gap-2">
            {/* Pause/Resume */}
            <button
              onClick={onPauseToggle}
              className={cn(
                'btn btn-icon relative',
                isPaused ? 'bg-[var(--warning-muted)] text-[var(--warning)]' : 'bg-[var(--success-muted)] text-[var(--success)]'
              )}
              aria-label={isPaused ? 'Resume (Space)' : 'Pause (Space)'}
              aria-pressed={isPaused}
            >
              {isPaused ? (
                <Play className="w-4 h-4" />
              ) : (
                <Pause className="w-4 h-4" />
              )}
              <span className="absolute -top-1 -right-1 w-2 h-2 rounded-full bg-current opacity-50" />
            </button>

            {/* Command Palette */}
            <button
              onClick={onCommandPalette}
              className="btn btn-icon btn-ghost"
              aria-label="Command Palette (⌘K)"
            >
              <Keyboard className="w-4 h-4" />
              <span className="sr-only">Command Palette</span>
            </button>

            {/* Shortcuts Dropdown */}
            <div className="relative" ref={dropdownRef}>
              <button
                onClick={() => setShowShortcuts(!showShortcuts)}
                className="btn btn-icon btn-ghost"
                aria-label="Keyboard Shortcuts"
                aria-expanded={showShortcuts}
              >
                <Keyboard className="w-4 h-4" />
              </button>
              {showShortcuts && (
                <div className="absolute right-0 top-full mt-2 w-56 glass-strong rounded-xl shadow-xl border border-[var(--border-default)] py-2 animate-in z-[var(--z-dropdown)]">
                  <div className="px-3 py-2 border-b border-[var(--border-subtle)]">
                    <p className="font-medium text-[11px] text-[var(--text-tertiary)] uppercase tracking-wider">Shortcuts</p>
                  </div>
                  <div className="p-2 space-y-1">
                    {[
                      { key: '⌘K', desc: 'Command Palette' },
                      { key: '⌘⇧P', desc: 'Command Palette' },
                      { key: 'Space', desc: 'Pause/Resume' },
                      { key: '⌘,', desc: 'Settings' },
                      { key: 'Esc', desc: 'Close Modals' },
                      { key: 'F', desc: 'Toggle Fullscreen' },
                    ].map((item) => (
                      <div key={item.key} className="flex items-center justify-between px-2 py-1.5 text-[12px]">
                        <span className="text-[var(--text-secondary)]">{item.desc}</span>
                        <kbd className="font-mono px-2 py-0.5 rounded bg-[var(--bg-tertiary)] border border-[var(--border-subtle)] text-[var(--text-primary)] text-[11px]">
                          {item.key}
                        </kbd>
                      </div>
                    ))}
                  </div>
                </div>
              )}
            </div>

            {/* Fullscreen Toggle */}
            <button
              onClick={toggleFullscreen}
              className="btn btn-icon btn-ghost"
              aria-label={isFullscreen ? 'Exit Fullscreen (F)' : 'Enter Fullscreen (F)'}
            >
              <Maximize2 className="w-4 h-4" />
            </button>

            {/* Settings */}
            <button
              onClick={onSettings}
              className="btn btn-icon btn-ghost"
              aria-label="Settings (⌘,)"
            >
              <Settings className="w-4 h-4" />
            </button>
          </div>
        </div>
      </div>
    </header>
  )
}