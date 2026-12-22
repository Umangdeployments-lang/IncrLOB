'use client'

import { cn, getStatusColor, getStatusLabel } from '@/lib/utils'
import { Wifi, WifiOff, AlertCircle, CheckCircle, RefreshCw, X } from 'lucide-react'

interface ConnectionStatusProps {
  status: 'connecting' | 'connected' | 'disconnected' | 'error'
  onReconnect: () => void
  onDismiss: () => void
  error: string | null
}

export function ConnectionStatus({ status, onReconnect, onDismiss, error }: ConnectionStatusProps) {
  if (status === 'connected' && !error) return null

  const icons = {
    connecting: <RefreshCw className="w-4 h-4 animate-spin" />,
    connected: <CheckCircle className="w-4 h-4" />,
    disconnected: <WifiOff className="w-4 h-4" />,
    error: <AlertCircle className="w-4 h-4" />,
  }

  const messages = {
    connecting: 'Establishing WebSocket connection...',
    connected: 'Connected to live feed',
    disconnected: 'Connection lost. Attempting to reconnect...',
    error: error || 'Connection error occurred',
  }

  return (
    <div 
      className={cn(
        'fixed top-0 left-0 right-0 z-[var(--z-toast)] animate-slide-down',
        status === 'error' && 'bg-[var(--danger-muted)] border-b border-[var(--danger)]',
        status === 'disconnected' && 'bg-[var(--warning-muted)] border-b border-[var(--warning)]',
        status === 'connecting' && 'bg-[var(--info-muted)] border-b border-[var(--info)]'
      )}
      role="alert"
      aria-live="polite"
    >
      <div className="max-w-[1920px] mx-auto px-4 py-2 flex items-center justify-between">
        <div className="flex items-center gap-3">
          <div className={cn('flex-shrink-0', getStatusColor(status))}>
            {icons[status]}
          </div>
          <div>
            <p className="font-medium text-sm">{getStatusLabel(status)}</p>
            <p className="text-[12px] text-[var(--text-secondary)]">{messages[status]}</p>
          </div>
        </div>
        <div className="flex items-center gap-2">
          {status !== 'connected' && (
            <button
              onClick={onReconnect}
              className="btn btn-sm btn-primary"
            >
              <RefreshCw className="w-3 h-3" />
              Retry
            </button>
          )}
          <button
            onClick={onDismiss}
            className="btn btn-sm btn-ghost"
            aria-label="Dismiss"
          >
            <X className="w-3 h-3" />
          </button>
        </div>
      </div>
    </div>
  )
}