'use client'

import { useState } from 'react'

export function TestComponent() {
  const [count, setCount] = useState(0)
  
  return (
    <div className="p-4">
      <h1>Test Component</h1>
      <p>Count: {count}</p>
      <button onClick={() => setCount(c => c + 1)}>Increment</button>
    </div>
  )
}