'use client'

import { useEffect, useRef, useState, useCallback } from 'react'

interface UseWebSocketOptions {
  onOpen?: () => void
  onClose?: () => void
  onError?: (event: Event) => void
  onMessage?: (event: MessageEvent) => void
  reconnectAttempts?: number
  reconnectInterval?: number
  protocols?: string | string[]
}

interface UseWebSocketReturn {
  lastMessage: MessageEvent | null
  sendMessage: (message: string | object) => void
  readyState: number
  reconnect: () => void
  disconnect: () => void
}

export function useWebSocket(
  url: string,
  options: UseWebSocketOptions = {}
): UseWebSocketReturn {
  const {
    onOpen,
    onClose,
    onError,
    onMessage,
    reconnectAttempts = 10,
    reconnectInterval = 2000,
    protocols,
  } = options

  const [lastMessage, setLastMessage] = useState<MessageEvent | null>(null)
  const [readyState, setReadyState] = useState<number>(WebSocket.CONNECTING)
  const wsRef = useRef<WebSocket | null>(null)
  const reconnectCountRef = useRef(0)
  const reconnectTimeoutRef = useRef<NodeJS.Timeout | null>(null)
  const urlRef = useRef(url)
  const optionsRef = useRef(options)
  const isMountedRef = useRef(true)

  // Keep refs updated
  optionsRef.current = options
  urlRef.current = url

  const connect = useCallback(() => {
    if (!isMountedRef.current) return
    if (wsRef.current?.readyState === WebSocket.OPEN || wsRef.current?.readyState === WebSocket.CONNECTING) return

    try {
      const ws = new WebSocket(urlRef.current, protocols)
      wsRef.current = ws

      ws.onopen = (event) => {
        if (!isMountedRef.current) return
        setReadyState(WebSocket.OPEN)
        reconnectCountRef.current = 0
        onOpen?.()
      }

      ws.onclose = (event) => {
        if (!isMountedRef.current) return
        setReadyState(WebSocket.CLOSED)
        onClose?.()

        // Attempt reconnection
        if (reconnectCountRef.current < reconnectAttempts) {
          reconnectCountRef.current++
          const delay = reconnectInterval * Math.min(Math.pow(1.5, reconnectCountRef.current - 1), 30)
          reconnectTimeoutRef.current = setTimeout(() => {
            if (isMountedRef.current) connect()
          }, delay)
        }
      }

      ws.onerror = (event) => {
        if (!isMountedRef.current) return
        setReadyState(WebSocket.CLOSED)
        onError?.(event)
      }

      ws.onmessage = (event) => {
        if (!isMountedRef.current) return
        setLastMessage(event)
        onMessage?.(event)
      }
    } catch (e) {
      console.error('WebSocket connection failed:', e)
      if (isMountedRef.current) {
        setReadyState(WebSocket.CLOSED)
      }
    }
  }, [onOpen, onClose, onError, onMessage, reconnectAttempts, reconnectInterval, protocols])

  const sendMessage = useCallback((message: string | object) => {
    if (wsRef.current?.readyState === WebSocket.OPEN) {
      const data = typeof message === 'string' ? message : JSON.stringify(message)
      wsRef.current.send(data)
    }
  }, [])

  const reconnect = useCallback(() => {
    reconnectCountRef.current = 0
    if (wsRef.current) {
      wsRef.current.close()
    }
    connect()
  }, [connect])

  const disconnect = useCallback(() => {
    if (reconnectTimeoutRef.current) {
      clearTimeout(reconnectTimeoutRef.current)
    }
    if (wsRef.current) {
      wsRef.current.close()
      wsRef.current = null
    }
    setReadyState(WebSocket.CLOSED)
  }, [])

  useEffect(() => {
    isMountedRef.current = true
    connect()

    return () => {
      isMountedRef.current = false
      if (reconnectTimeoutRef.current) {
        clearTimeout(reconnectTimeoutRef.current)
      }
      if (wsRef.current) {
        wsRef.current.close()
      }
    }
  }, [connect])

  return { lastMessage, sendMessage, readyState, reconnect, disconnect }
}