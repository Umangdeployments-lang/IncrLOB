'use client'

import { cn } from '@/lib/utils'
import { X, Moon, Sun, Monitor, Zap, Database, Bell, Keyboard, Palette, Save, RefreshCw, Settings as SettingsIcon } from 'lucide-react'
import { useState, useEffect } from 'react'

interface SettingsModalProps {
  isOpen: boolean
  onClose: () => void
  theme: 'dark' | 'light'
  onThemeChange: (theme: 'dark' | 'light') => void
}

export function SettingsModal({ isOpen, onClose, theme, onThemeChange }: SettingsModalProps) {
  const [settings, setSettings] = useState({
    theme: theme,
    updateInterval: 50,
    maxHistoryPoints: 200,
    showGrid: true,
    enableSounds: false,
    compactMode: false,
    wsUrl: 'ws://localhost:8080/ws',
    httpUrl: 'http://localhost:8081',
  })

  useEffect(() => {
    const saved = localStorage.getItem('incrlob-settings')
    if (saved) {
      try {
        setSettings(prev => ({ ...prev, ...JSON.parse(saved) }))
      } catch {}
    }
    setSettings(prev => ({ ...prev, theme }))
  }, [theme])

  const handleSave = () => {
    localStorage.setItem('incrlob-settings', JSON.stringify(settings))
    onThemeChange(settings.theme)
    onClose()
  }

  const handleReset = () => {
    const defaults = {
      theme: 'dark' as const,
      updateInterval: 50,
      maxHistoryPoints: 200,
      showGrid: true,
      enableSounds: false,
      compactMode: false,
      wsUrl: 'ws://localhost:8080/ws',
      httpUrl: 'http://localhost:8081',
    }
    setSettings(defaults)
    localStorage.setItem('incrlob-settings', JSON.stringify(defaults))
    onThemeChange('dark')
  }

  useEffect(() => {
    if (!isOpen) return
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose()
    }
    window.addEventListener('keydown', handleKeyDown)
    return () => window.removeEventListener('keydown', handleKeyDown)
  }, [isOpen, onClose])

  if (!isOpen) return null

  return (
    <div 
      className="fixed inset-0 z-[var(--z-modal)] flex items-center justify-center animate-fade-in"
      onClick={onClose}
      role="dialog"
      aria-modal="true"
      aria-label="Settings"
    >
      <div className="absolute inset-0 bg-[var(--bg-primary)]/80 backdrop-blur-sm" />
      
      <div className="relative w-full max-w-md animate-slide-up glass-strong rounded-xl border border-[var(--border-default)] shadow-xl overflow-hidden">
        {/* Header */}
        <div className="flex items-center justify-between p-4 border-b border-[var(--border-subtle)]">
          <div className="flex items-center gap-2">
            <div className="w-8 h-8 rounded-lg bg-[var(--accent-primary)]/20 flex items-center justify-center">
              <SettingsIcon className="w-4 h-4 text-[var(--accent-primary)]" />
            </div>
            <h2 className="font-display text-lg font-semibold">Settings</h2>
          </div>
          <button
            onClick={onClose}
            className="btn btn-icon btn-ghost"
            aria-label="Close"
          >
            <X className="w-5 h-5" />
          </button>
        </div>

        {/* Content */}
        <div className="p-4 max-h-[60vh] overflow-y-auto space-y-6">
          {/* Appearance */}
          <section>
            <h3 className="text-[10px] font-medium text-[var(--text-tertiary)] uppercase tracking-wider mb-4 flex items-center gap-2">
              <Palette className="w-4 h-4" />
              Appearance
            </h3>
            <div className="space-y-3">
              <SettingRow
                label="Theme"
                description="Color scheme for the dashboard"
              >
                <div className="flex gap-2">
                  {['dark', 'light'].map((t) => (
                    <button
                      key={t}
                      type="button"
                      onClick={() => setSettings(s => ({ ...s, theme: t as 'dark' | 'light' }))}
                      className={cn(
                        'flex-1 py-2.5 px-3 rounded-lg border-2 transition-all font-medium text-sm',
                        settings.theme === t
                          ? 'border-[var(--accent-primary)] bg-[var(--accent-muted)] text-[var(--accent-primary)]'
                          : 'border-[var(--border-subtle)] bg-[var(--bg-tertiary)] text-[var(--text-secondary)] hover:border-[var(--border-emphasis)]'
                      )}
                    >
                      {t === 'dark' ? <Moon className="w-4 h-4 mx-auto mb-1" /> : <Sun className="w-4 h-4 mx-auto mb-1" />}
                      <span className="block text-center capitalize">{t}</span>
                    </button>
                  ))}
                </div>
              </SettingRow>

              <SettingRow
                label="Compact Mode"
                description="Reduce spacing for dense information display"
              >
                <label className="relative inline-flex items-center cursor-pointer">
                  <input
                    type="checkbox"
                    checked={settings.compactMode}
                    onChange={(e) => setSettings(s => ({ ...s, compactMode: e.target.checked }))}
                    className="sr-only peer"
                  />
                  <div className={cn(
                    'w-10 h-6 rounded-full transition-colors',
                    settings.compactMode ? 'bg-[var(--accent-primary)]' : 'bg-[var(--border-emphasis)]'
                  )}>
                    <div className={cn(
                      'w-5 h-5 rounded-full bg-white transform transition-transform',
                      settings.compactMode ? 'translate-x-5' : 'translate-x-0.5'
                    )} />
                  </div>
                </label>
              </SettingRow>

              <SettingRow
                label="Show Grid"
                description="Display background grid pattern"
              >
                <label className="relative inline-flex items-center cursor-pointer">
                  <input
                    type="checkbox"
                    checked={settings.showGrid}
                    onChange={(e) => setSettings(s => ({ ...s, showGrid: e.target.checked }))}
                    className="sr-only peer"
                  />
                  <div className={cn(
                    'w-10 h-6 rounded-full transition-colors',
                    settings.showGrid ? 'bg-[var(--accent-primary)]' : 'bg-[var(--border-emphasis)]'
                  )}>
                    <div className={cn(
                      'w-5 h-5 rounded-full bg-white transform transition-transform',
                      settings.showGrid ? 'translate-x-5' : 'translate-x-0.5'
                    )} />
                  </div>
                </label>
              </SettingRow>
            </div>
          </section>

          {/* Data & Performance */}
          <section>
            <h3 className="text-[10px] font-medium text-[var(--text-tertiary)] uppercase tracking-wider mb-4 flex items-center gap-2">
              <Zap className="w-4 h-4" />
              Data & Performance
            </h3>
            <div className="space-y-3">
              <SettingRow
                label="Update Interval"
                description="WebSocket message frequency (ms)"
              >
                <select
                  value={settings.updateInterval}
                  onChange={(e) => setSettings(s => ({ ...s, updateInterval: Number(e.target.value) }))}
                  className="input w-auto min-w-[120px]"
                >
                  <option value={16}>16ms (60Hz)</option>
                  <option value={50}>50ms (20Hz)</option>
                  <option value={100}>100ms (10Hz)</option>
                  <option value={200}>200ms (5Hz)</option>
                  <option value={500}>500ms (2Hz)</option>
                  <option value={1000}>1000ms (1Hz)</option>
                </select>
              </SettingRow>

              <SettingRow
                label="Max History Points"
                description="Data points retained in charts"
              >
                <select
                  value={settings.maxHistoryPoints}
                  onChange={(e) => setSettings(s => ({ ...s, maxHistoryPoints: Number(e.target.value) }))}
                  className="input w-auto min-w-[120px]"
                >
                  <option value={50}>50</option>
                  <option value={100}>100</option>
                  <option value={200}>200</option>
                  <option value={500}>500</option>
                  <option value={1000}>1000</option>
                </select>
              </SettingRow>

              <SettingRow
                label="Sound Notifications"
                description="Play sounds for alerts and events"
              >
                <label className="relative inline-flex items-center cursor-pointer">
                  <input
                    type="checkbox"
                    checked={settings.enableSounds}
                    onChange={(e) => setSettings(s => ({ ...s, enableSounds: e.target.checked }))}
                    className="sr-only peer"
                  />
                  <div className={cn(
                    'w-10 h-6 rounded-full transition-colors',
                    settings.enableSounds ? 'bg-[var(--accent-primary)]' : 'bg-[var(--border-emphasis)]'
                  )}>
                    <div className={cn(
                      'w-5 h-5 rounded-full bg-white transform transition-transform',
                      settings.enableSounds ? 'translate-x-5' : 'translate-x-0.5'
                    )} />
                  </div>
                </label>
              </SettingRow>
            </div>
          </section>

          {/* Connections */}
          <section>
            <h3 className="text-[10px] font-medium text-[var(--text-tertiary)] uppercase tracking-wider mb-4 flex items-center gap-2">
              <Database className="w-4 h-4" />
              Connections
            </h3>
            <div className="space-y-3">
              <SettingRow
                label="WebSocket URL"
                description="Real-time telemetry endpoint"
              >
                <input
                  type="text"
                  value={settings.wsUrl}
                  onChange={(e) => setSettings(s => ({ ...s, wsUrl: e.target.value }))}
                  className="input w-full max-w-xs font-mono text-sm"
                  placeholder="ws://localhost:8080/ws"
                />
              </SettingRow>

              <SettingRow
                label="HTTP API URL"
                description="REST endpoints for queries"
              >
                <input
                  type="text"
                  value={settings.httpUrl}
                  onChange={(e) => setSettings(s => ({ ...s, httpUrl: e.target.value }))}
                  className="input w-full max-w-xs font-mono text-sm"
                  placeholder="http://localhost:8081"
                />
              </SettingRow>
            </div>
          </section>

          {/* Keyboard Shortcuts Reference */}
          <section>
            <h3 className="text-[10px] font-medium text-[var(--text-tertiary)] uppercase tracking-wider mb-4 flex items-center gap-2">
              <Keyboard className="w-4 h-4" />
              Keyboard Shortcuts
            </h3>
            <div className="space-y-2">
              {[
                ['⌘K', 'Open Command Palette'],
                ['⌘⇧P', 'Open Command Palette'],
                ['Space', 'Pause/Resume Engine'],
                ['⌘,', 'Open Settings'],
                ['Esc', 'Close Modals/Palette'],
                ['F', 'Toggle Fullscreen'],
              ].map(([key, desc]) => (
                <div key={key} className="flex items-center justify-between py-2">
                  <kbd className="font-mono px-2 py-1 bg-[var(--bg-tertiary)] border border-[var(--border-subtle)] rounded text-[11px] text-[var(--text-primary)]">
                    {key}
                  </kbd>
                  <span className="text-[12px] text-[var(--text-secondary)]">{desc}</span>
                </div>
              ))}
            </div>
          </section>
        </div>

        {/* Footer */}
        <div className="p-4 border-t border-[var(--border-subtle)] flex items-center justify-end gap-2">
          <button
            onClick={handleReset}
            className="btn btn-sm btn-ghost"
          >
            <RefreshCw className="w-4 h-4" />
            Reset Defaults
          </button>
          <button
            onClick={handleSave}
            className="btn btn-sm btn-primary"
          >
            <Save className="w-4 h-4" />
            Save Settings
          </button>
        </div>
      </div>
    </div>
  )
}

interface SettingRowProps {
  label: string
  description: string
  children: React.ReactNode
}

function SettingRow({ label, description, children }: SettingRowProps) {
  return (
    <div className="flex items-start gap-4">
      <div className="flex-1 min-w-0">
        <label className="font-medium text-sm text-[var(--text-primary)]">{label}</label>
        <p className="text-[12px] text-[var(--text-tertiary)] mt-0.5">{description}</p>
      </div>
      <div className="flex-shrink-0 mt-0.5">
        {children}
      </div>
    </div>
  )
}