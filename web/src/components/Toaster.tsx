'use client'

import { createContext, useContext, useState, useCallback, ReactNode } from 'react'
import { cn } from '@/lib/utils'
import { X, CheckCircle, AlertCircle, Info, Loader2 } from 'lucide-react'

interface Toast {
  id: string
  message: string
  type: 'success' | 'error' | 'info' | 'loading'
  duration?: number
  action?: { label: string; onClick: () => void }
}

interface ToasterContextValue {
  toast: (message: string, options?: Partial<Toast>) => string
  dismiss: (id: string) => void
  success: (message: string, options?: Partial<Toast>) => string
  error: (message: string, options?: Partial<Toast>) => string
  info: (message: string, options?: Partial<Toast>) => string
  loading: (message: string, options?: Partial<Toast>) => string
  promise: <T>(promise: Promise<T>, messages: { loading: string; success: string; error: string }) => Promise<T>
}

const ToasterContext = createContext<ToasterContextValue | null>(null)

export function ToasterProvider({ children }: { children: ReactNode }) {
  const [toasts, setToasts] = useState<Toast[]>([])

  const addToast = useCallback((message: string, options: Partial<Toast> = {}) => {
    const id = Math.random().toString(36).substr(2, 9)
    const toast: Toast = { id, message, ...options } as Toast
    setToasts(prev => [...prev, toast])
    
    if (options.duration !== 0 && options.type !== 'loading') {
      setTimeout(() => {
        setToasts(prev => prev.filter(t => t.id !== id))
      }, options.duration || 4000)
    }
    
    return id
  }, [])

  const dismiss = useCallback((id: string) => {
    setToasts(prev => prev.filter(t => t.id !== id))
  }, [])

  const promise = useCallback(async (
    promise: Promise<any>,
    messages: { loading: string; success: string; error: string }
  ): Promise<any> => {
    const id = addToast(messages.loading, { type: 'loading', duration: 0 })
    try {
      const result = await promise
      dismiss(id)
      addToast(messages.success, { type: 'success' })
      return result
    } catch (e) {
      dismiss(id)
      addToast(messages.error, { type: 'error' })
      throw e
    }
  }, [addToast, dismiss])

  const value: ToasterContextValue = {
    toast: addToast,
    dismiss,
    success: (msg, opts) => addToast(msg, { ...opts, type: 'success' }),
    error: (msg, opts) => addToast(msg, { ...opts, type: 'error' }),
    info: (msg, opts) => addToast(msg, { ...opts, type: 'info' }),
    loading: (msg, opts) => addToast(msg, { ...opts, type: 'loading', duration: 0 }),
    promise,
  }

  return (
    <ToasterContext.Provider value={value}>
      {children}
      <ToasterContainer toasts={toasts} onDismiss={dismiss} />
    </ToasterContext.Provider>
  )
}

export function useToaster() {
  const context = useContext(ToasterContext)
  if (!context) {
    throw new Error('useToaster must be used within a ToasterProvider')
  }
  return context
}

function ToasterContainer({ toasts, onDismiss }: { toasts: Toast[]; onDismiss: (id: string) => void }) {
  return (
    <div className="fixed bottom-6 right-6 z-[var(--z-toast)] flex flex-col gap-2 pointer-events-none">
      {toasts.map((toast) => (
        <ToastItem key={toast.id} toast={toast} onDismiss={onDismiss} />
      ))}
    </div>
  )
}

function ToastItem({ toast, onDismiss }: { toast: Toast; onDismiss: (id: string) => void }) {
  const icons = {
    success: <CheckCircle className="w-5 h-5 text-[var(--success)]" />,
    error: <AlertCircle className="w-5 h-5 text-[var(--danger)]" />,
    info: <Info className="w-5 h-5 text-[var(--accent-primary)]" />,
    loading: <Loader2 className="w-5 h-5 text-[var(--warning)] animate-spin" />,
  }

  const borders = {
    success: 'border-[var(--success)]',
    error: 'border-[var(--danger)]',
    info: 'border-[var(--accent-primary)]',
    loading: 'border-[var(--warning)]',
  }

  return (
    <div 
      className={cn(
        'pointer-events-auto glass-strong rounded-xl p-4 shadow-xl animate-slide-up flex items-start gap-3 min-w-[280px] max-w-md',
        borders[toast.type]
      )}
      role="alert"
      aria-live="polite"
    >
      <div className="flex-shrink-0 mt-0.5">{icons[toast.type]}</div>
      <div className="flex-1 min-w-0">
        <p className="text-sm text-[var(--text-primary)]">{toast.message}</p>
        {toast.action && (
          <button
            onClick={() => {
              toast.action!.onClick()
              onDismiss(toast.id)
            }}
            className="mt-2 text-sm font-medium text-[var(--accent-primary)] hover:underline"
          >
            {toast.action.label}
          </button>
        )}
      </div>
      <button
        onClick={() => onDismiss(toast.id)}
        className="flex-shrink-0 text-[var(--text-tertiary)] hover:text-[var(--text-primary)] p-1 rounded transition-colors"
        aria-label="Dismiss"
      >
        <X className="w-4 h-4" />
      </button>
    </div>
  )
}

// Standalone Toaster component for use outside provider
export function Toaster() {
  // This is a no-op - use ToasterProvider at app root
  return null
}