'use client'

import { useEffect, useState, useCallback, useRef } from 'react'
import { DashboardHeader } from '@/components/DashboardHeader'
import { OrderBookPanel } from '@/components/OrderBookPanel'
import { FeaturePanel } from '@/components/FeaturePanel'
import { LatencyPanel } from '@/components/LatencyPanel'
import { DagVisualization } from '@/components/DagVisualization'
import { ControlPanel } from '@/components/ControlPanel'
import { TelemetrySnapshot, WebSocketStatus } from '@/lib/types'
import { useWebSocket } from '@/hooks/useWebSocket'
import { HotkeyProvider, useHotkeys } from '@/hooks/useHotkeys'
import { CommandPalette } from '@/components/CommandPalette'
import { SettingsModal } from '@/components/SettingsModal'
import { ConnectionStatus } from '@/components/ConnectionStatus'

export function Dashboard() {
  const [snapshot, setSnapshot] = useState<TelemetrySnapshot | null>(null)
  const [status, setStatus] = useState<WebSocketStatus>('connecting')
  const [error, setError] = useState<string | null>(null)
  const [showCommandPalette, setShowCommandPalette] = useState(false)
  const [showSettings, setShowSettings] = useState(false)
  const [isPaused, setIsPaused] = useState(false)
  const [theme, setTheme] = useState<'dark' | 'light'>('dark')
  const reconnectCountRef = useRef(0)
  const lastSnapshotRef = useRef<TelemetrySnapshot | null>(null)

  const { lastMessage, sendMessage, readyState, reconnect } = useWebSocket(
    'ws://localhost:8080/ws',
    {
      onOpen: () => {
        setStatus('connected')
        reconnectCountRef.current = 0
      },
      onClose: () => {
        setStatus('disconnected')
        if (reconnectCountRef.current < 10) {
          reconnectCountRef.current++
          setTimeout(() => reconnect(), 2000 * Math.min(reconnectCountRef.current, 5))
        }
      },
      onError: () => {
        setError('WebSocket error: failed to connect')
        setStatus('error')
      },
      onMessage: (event) => {
        try {
          const data = JSON.parse(event.data) as TelemetrySnapshot
          setSnapshot(data)
          lastSnapshotRef.current = data
        } catch (e) {
          console.error('Failed to parse snapshot:', e)
        }
      },
      reconnectAttempts: 10,
      reconnectInterval: 2000,
    }
  )

  useEffect(() => {
    switch (readyState) {
      case WebSocket.OPEN:
        setStatus('connected')
        break
      case WebSocket.CONNECTING:
        setStatus('connecting')
        break
      default:
        setStatus('disconnected')
    }
  }, [readyState])

  // Keyboard shortcuts
  useHotkeys('cmd+k', () => setShowCommandPalette(true))
  useHotkeys('cmd+shift+p', () => setShowCommandPalette(true))
  useHotkeys('cmd+,', () => setShowSettings(true))
  useHotkeys('escape', () => {
    setShowCommandPalette(false)
    setShowSettings(false)
  })
  useHotkeys('space', (e) => {
    if ((e.target as HTMLElement).tagName !== 'INPUT' && (e.target as HTMLElement).tagName !== 'TEXTAREA') {
      e.preventDefault()
      setIsPaused(!isPaused)
    }
  })

  const handleReconnect = useCallback(() => {
    reconnectCountRef.current = 0
    reconnect()
  }, [reconnect])

  const handleClearError = useCallback(() => setError(null), [])

  const handleSendCommand = useCallback((command: string) => {
    sendMessage(command)
  }, [sendMessage])

  return (
    <HotkeyProvider>
      <div className="relative min-h-screen flex flex-col">
        {/* Connection Status Bar */}
        <ConnectionStatus 
          status={status} 
          onReconnect={handleReconnect}
          onDismiss={handleClearError}
          error={error}
        />

        {/* Header */}
        <DashboardHeader 
          status={status} 
          tickCount={snapshot?.tick_count || 0}
          isPaused={isPaused}
          onPauseToggle={() => setIsPaused(!isPaused)}
          onCommandPalette={() => setShowCommandPalette(true)}
          onSettings={() => setShowSettings(true)}
        />

        {/* Main Content */}
        <main className="flex-1 p-4 md:p-6 lg:p-8" style={{ willChange: 'transform' }}>
          {error && !status.includes('connected') && (
            <div className="mb-6 animate-slide-up" role="alert">
              <div className="glass-strong border-[var(--danger)] p-4 rounded-xl flex items-center justify-between">
                <div className="flex items-center gap-3">
                  <svg className="w-5 h-5 text-[var(--danger)] flex-shrink-0" fill="none" stroke="currentColor" viewBox="0 0 24 24">
                    <path strokeLinecap="round" strokeLinejoin="round" strokeWidth={2} d="M12 9v2m0 4h.01m-6.938 4h13.856c1.54 0 2.502-1.667 1.732-3L13.732 4c-.77-1.333-2.694-1.333-3.464 0L3.34 16c-.77 1.333.192 3 1.732 3z" />
                  </svg>
                  <div>
                    <p className="font-medium text-[var(--text-primary)]">Connection Issue</p>
                    <p className="text-sm text-[var(--text-secondary)]">{error}</p>
                  </div>
                </div>
                <button
                  onClick={handleReconnect}
                  className="btn btn-sm btn-primary"
                  aria-label="Retry connection"
                >
                  <svg className="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
                    <path strokeLinecap="round" strokeLinejoin="round" strokeWidth={2} d="M4 4v5h.582m15.356 2A8.001 8.001 0 004.582 9m0 0H9m11 11v-5h-.581m0 0a8.003 8.003 0 01-15.357-2m15.357 2H15" />
                  </svg>
                  Retry
                </button>
              </div>
            </div>
          )}

          <div className="grid grid-cols-1 lg:grid-cols-[1fr_380px] gap-4 md:gap-6 max-w-[1920px] mx-auto">
            {/* Left Column */}
            <div className="space-y-4 md:space-y-6 animate-in">
              <OrderBookPanel snapshot={snapshot} isPaused={isPaused} />
              <FeaturePanel snapshot={snapshot} isPaused={isPaused} />
            </div>

            {/* Right Column */}
            <div className="space-y-4 md:space-y-6 animate-in animate-in-delay-1">
              <div className="flex flex-col gap-4 md:gap-6">
                <LatencyPanel snapshot={snapshot} isPaused={isPaused} />
                <DagVisualization snapshot={snapshot} isPaused={isPaused} />
                <ControlPanel 
                  snapshot={snapshot} 
                  status={status}
                  onSendCommand={handleSendCommand}
                  isPaused={isPaused}
                  onPauseToggle={() => setIsPaused(!isPaused)}
                />
              </div>
            </div>
          </div>
        </main>

        {/* Footer */}
        <footer className="border-t border-[var(--border-subtle)] py-4 px-6">
          <div className="max-w-[1920px] mx-auto flex items-center justify-between text-sm">
            <div className="flex items-center gap-4 text-[var(--text-tertiary)]">
              <span className="font-mono">IncrLOB v0.1.0</span>
              <span className="hidden sm:inline">•</span>
              <span className="hidden sm:inline">Zero-Allocation Hot Path</span>
              <span className="hidden sm:inline">•</span>
              <span className="hidden sm:inline font-mono tabular-nums" id="footer-tick-count">
                {snapshot?.tick_count ? snapshot.tick_count.toLocaleString() : '0'} ticks
              </span>
            </div>
            <div className="flex items-center gap-4">
              <a 
                href="https://github.com/IncrLOB/incrlob" 
                target="_blank" 
                rel="noopener noreferrer"
                className="text-[var(--text-tertiary)] hover:text-[var(--accent-primary)] transition-colors flex items-center gap-1.5"
                aria-label="GitHub Repository"
              >
                <svg className="w-4 h-4" fill="currentColor" viewBox="0 0 24 24" aria-hidden="true">
                  <path d="M12 0C5.374 0 0 5.373 0 12c0 5.302 3.438 9.8 8.207 11.387.599.111.793-.261.793-.577v-2.234c-3.338.726-4.033-1.416-4.033-1.416-.546-1.387-1.333-1.756-1.333-1.756-1.089-.745.083-.729.083-.729 1.205.084 1.839 1.237 1.839 1.237 1.07 1.834 2.807 1.304 3.492.997.107-.775.418-1.305.762-1.604-2.665-.305-5.467-1.334-5.467-5.931 0-1.311.469-2.381 1.236-3.221-.124-.303-.535-1.524.117-3.176 0 0 1.008-.322 3.301 1.23A11.509 11.509 0 0112 5.803c1.02.005 2.047.138 3.006.404 2.291-1.552 3.297-1.23 3.297-1.23.653 1.653.242 2.874.118 3.176.77.84 1.235 1.911 1.235 3.221 0 4.609-2.807 5.624-5.479 5.921.43.372.823 1.102.823 2.222v3.293c0 .319.192.694.801.576C20.566 21.797 24 17.3 24 12c0-6.627-5.373-12-12-12z"/>
                </svg>
                GitHub
              </a>
              <a 
                href="https://docs.incrlob.io" 
                target="_blank" 
                rel="noopener noreferrer"
                className="text-[var(--text-tertiary)] hover:text-[var(--accent-primary)] transition-colors text-sm font-medium"
                aria-label="Documentation"
              >
                Docs
              </a>
            </div>
          </div>
        </footer>

        {/* Modals */}
        <CommandPalette 
          isOpen={showCommandPalette} 
          onClose={() => setShowCommandPalette(false)}
          snapshot={snapshot}
          status={status}
          isPaused={isPaused}
        />
        
        <SettingsModal 
          isOpen={showSettings} 
          onClose={() => setShowSettings(false)}
          theme={theme}
          onThemeChange={setTheme}
        />
      </div>
    </HotkeyProvider>
  )
}