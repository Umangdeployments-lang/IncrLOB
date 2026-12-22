'use client'

import { ToasterProvider } from '@/components/Toaster'
import { Dashboard } from '@/components/Dashboard'

export const dynamic = 'force-dynamic'

export default function Page() {
  return (
    <ToasterProvider>
      <Dashboard />
    </ToasterProvider>
  )
}