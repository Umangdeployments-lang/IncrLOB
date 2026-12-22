import { clsx, type ClassValue } from 'clsx'
import { twMerge } from 'tailwind-merge'

export function cn(...inputs: ClassValue[]) {
  return twMerge(clsx(inputs))
}

export function formatNumber(num: number, decimals = 2, options?: { compact?: boolean; signed?: boolean }): string {
  if (!isFinite(num)) return '—'
  
  const sign = options?.signed && num > 0 ? '+' : ''
  
  if (options?.compact) {
    if (num >= 1e12) return `${sign}${(num / 1e12).toFixed(decimals)}T`
    if (num >= 1e9) return `${sign}${(num / 1e9).toFixed(decimals)}B`
    if (num >= 1e6) return `${sign}${(num / 1e6).toFixed(decimals)}M`
    if (num >= 1e3) return `${sign}${(num / 1e3).toFixed(decimals)}K`
    return `${sign}${num.toFixed(decimals)}`
  }
  
  return `${sign}${num.toLocaleString(undefined, { minimumFractionDigits: decimals, maximumFractionDigits: decimals })}`
}

export function formatLatency(ns: number): string {
  if (!isFinite(ns) || ns < 0) return '—'
  if (ns < 1000) return `${Math.round(ns)}ns`
  if (ns < 1_000_000) return `${(ns / 1000).toFixed(1)}µs`
  if (ns < 1_000_000_000) return `${(ns / 1_000_000).toFixed(2)}ms`
  return `${(ns / 1_000_000_000).toFixed(3)}s`
}

export function formatBytes(bytes: number): string {
  if (!isFinite(bytes) || bytes < 0) return '—'
  if (bytes < 1024) return `${bytes}B`
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)}KB`
  if (bytes < 1024 * 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)}MB`
  return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)}GB`
}

export function formatThroughput(eps: number): string {
  if (!isFinite(eps) || eps < 0) return '—'
  if (eps >= 1e6) return `${(eps / 1e6).toFixed(1)}M/s`
  if (eps >= 1e3) return `${(eps / 1e3).toFixed(1)}K/s`
  return `${Math.round(eps)}/s`
}

export function getLatencyColor(ns: number): string {
  if (!isFinite(ns) || ns < 0) return 'text-[var(--text-tertiary)]'
  if (ns < 500) return 'text-[var(--success)]'       // < 500ns - excellent
  if (ns < 1000) return 'text-[var(--success)]'     // < 1µs - excellent
  if (ns < 2000) return 'text-[var(--chart-2)]'     // < 2µs - good
  if (ns < 5000) return 'text-[var(--warning)]'     // < 5µs - warning
  if (ns < 10000) return 'text-[var(--chart-3)]'    // < 10µs - degraded
  return 'text-[var(--danger)]'                      // > 10µs - critical
}

export function getLatencyBgColor(ns: number): string {
  if (!isFinite(ns) || ns < 0) return 'bg-[var(--bg-tertiary)]'
  if (ns < 1000) return 'bg-[var(--success-muted)]'
  if (ns < 5000) return 'bg-[var(--warning-muted)]'
  return 'bg-[var(--danger-muted)]'
}

export function getStatusColor(status: string): string {
  switch (status) {
    case 'connected': return 'text-[var(--success)]'
    case 'connecting': return 'text-[var(--warning)]'
    case 'disconnected': return 'text-[var(--danger)]'
    case 'error': return 'text-[var(--danger)]'
    default: return 'text-[var(--text-tertiary)]'
  }
}

export function getStatusDotClass(status: string): string {
  switch (status) {
    case 'connected': return 'status-dot connected'
    case 'connecting': return 'status-dot connecting'
    case 'disconnected': return 'status-dot disconnected'
    case 'error': return 'status-dot error'
    default: return 'status-dot'
  }
}

export function getStatusLabel(status: string): string {
  switch (status) {
    case 'connected': return 'LIVE'
    case 'connecting': return 'CONNECTING...'
    case 'disconnected': return 'DISCONNECTED'
    case 'error': return 'ERROR'
    default: return 'UNKNOWN'
  }
}

export function clamp(value: number, min: number, max: number): number {
  return Math.max(min, Math.min(max, value))
}

export function lerp(a: number, b: number, t: number): number {
  return a + (b - a) * t
}

export function debounce<T extends (...args: unknown[]) => unknown>(
  fn: T,
  delay: number
): (...args: Parameters<T>) => void {
  let timeoutId: NodeJS.Timeout | null = null
  return (...args: Parameters<T>) => {
    if (timeoutId) clearTimeout(timeoutId)
    timeoutId = setTimeout(() => fn(...args), delay)
  }
}

export function throttle<T extends (...args: unknown[]) => unknown>(
  fn: T,
  limit: number
): (...args: Parameters<T>) => void {
  let inThrottle = false
  return (...args: Parameters<T>) => {
    if (!inThrottle) {
      fn(...args)
      inThrottle = true
      setTimeout(() => (inThrottle = false), limit)
    }
  }
}

export function generateId(): string {
  return `${Date.now()}-${Math.random().toString(36).substr(2, 9)}`
}

export function parseLatencyString(str: string): number {
  const match = str.match(/^([\d.]+)\s*(ns|µs|us|ms|s)?$/)
  if (!match) return 0
  const value = parseFloat(match[1])
  const unit = match[2] || 'ns'
  switch (unit) {
    case 'ns': return value
    case 'µs':
    case 'us': return value * 1_000
    case 'ms': return value * 1_000_000
    case 's': return value * 1_000_000_000
    default: return value
  }
}

export function getContrastColor(hexColor: string): string {
  // Remove # if present
  const hex = hexColor.replace('#', '')
  const r = parseInt(hex.substr(0, 2), 16)
  const g = parseInt(hex.substr(2, 2), 16)
  const b = parseInt(hex.substr(4, 2), 16)
  const luminance = (0.299 * r + 0.587 * g + 0.114 * b) / 255
  return luminance > 0.5 ? '#0d1117' : '#f0f6fc'
}

export function truncate(str: string, length: number): string {
  if (str.length <= length) return str
  return str.slice(0, length - 1) + '…'
}

export function classNames(...classes: (string | boolean | undefined | null)[]): string {
  return classes.filter(Boolean).join(' ')
}