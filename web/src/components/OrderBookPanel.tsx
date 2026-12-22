'use client'

import { useState, useEffect } from 'react'

export function OrderBookPanel({ snapshot, isPaused }: { snapshot: any; isPaused: boolean }) {
  const [test, setTest] = useState(0)
  
  useEffect(() => {
    console.log('test')
  }, [])
  
  if (!snapshot) {
    return <div>Loading...</div>
  }
  
  return (
    <div className="p-4">
      <h2>Order Book</h2>
      <p>Bid: {snapshot.bid_price}</p>
    </div>
  )
}