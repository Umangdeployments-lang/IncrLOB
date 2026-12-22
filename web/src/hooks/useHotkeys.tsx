import { createContext, useContext, useEffect, useRef, useCallback, ReactNode } from 'react'

interface HotkeyAction {
  key: string
  handler: (event: KeyboardEvent) => void
  description?: string
  preventDefault?: boolean
}

const HotkeyContext = createContext<{
  register: (action: HotkeyAction) => void
  unregister: (key: string) => void
} | null>(null)

export function HotkeyProvider({ children }: { children: ReactNode }) {
  const actionsRef = useRef<Map<string, HotkeyAction>>(new Map())

  const register = useCallback((action: HotkeyAction) => {
    actionsRef.current.set(action.key.toLowerCase(), action)
  }, [])

  const unregister = useCallback((key: string) => {
    actionsRef.current.delete(key.toLowerCase())
  }, [])

  useEffect(() => {
    const handleKeyDown = (event: KeyboardEvent) => {
      // Don't trigger if typing in input/textarea
      const target = event.target as HTMLElement
      if (target.tagName === 'INPUT' || target.tagName === 'TEXTAREA' || target.isContentEditable) {
        // Still allow escape and cmd/ctrl shortcuts
        if (!['Escape', 'Meta', 'Control'].includes(event.key)) return
      }

      const keyParts: string[] = []
      if (event.metaKey || event.ctrlKey) keyParts.push('cmd')
      if (event.shiftKey) keyParts.push('shift')
      if (event.altKey) keyParts.push('alt')
      keyParts.push(event.key.toLowerCase())

      const key = keyParts.join('+')
      const action = actionsRef.current.get(key)

      if (action) {
        if (action.preventDefault !== false) {
          event.preventDefault()
        }
        action.handler(event)
      }
    }

    window.addEventListener('keydown', handleKeyDown)
    return () => window.removeEventListener('keydown', handleKeyDown)
  }, [])

  return (
    <HotkeyContext.Provider value={{ register, unregister }}>
      {children}
    </HotkeyContext.Provider>
  )
}

export function useHotkeys(key: string, handler: (event: KeyboardEvent) => void, options?: { description?: string; preventDefault?: boolean }) {
  const { register, unregister } = useContext(HotkeyContext)!
  const handlerRef = useRef(handler)
  handlerRef.current = handler

  useEffect(() => {
    const action: HotkeyAction = {
      key,
      handler: (e) => handlerRef.current(e),
      description: options?.description,
      preventDefault: options?.preventDefault,
    }
    register(action)
    return () => unregister(key)
  }, [key, register, unregister, options?.description, options?.preventDefault])
}