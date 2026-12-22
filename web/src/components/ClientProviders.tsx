'use client'

import { HotkeyProvider } from '@/hooks/useHotkeys'
import { ToasterProvider } from '@/components/Toaster'
import { Dashboard } from '@/components/Dashboard'

export function ClientProviders() {
  return (
    <HotkeyProvider>
      <ToasterProvider>
        <Dashboard />
      </ToasterProvider>
    </HotkeyProvider>
  )
}