//! Lock-Free SPSC Ring Buffer for Inter-Thread Communication

use std::sync::atomic::{AtomicUsize, Ordering};
use std::mem::MaybeUninit;

/// Configuration for ring buffer
#[derive(Debug, Clone, Copy)]
pub struct RingBufferConfig {
    pub capacity: usize,
    pub overwrite_on_full: bool,
}

impl Default for RingBufferConfig {
    fn default() -> Self {
        Self {
            capacity: 65536, // Power of 2 for fast modulo
            overwrite_on_full: false,
        }
    }
}

/// Lock-free Single-Producer Single-Consumer Ring Buffer
/// 
/// Uses atomic head/tail indices for wait-free operation.
/// Pre-allocates all slots to avoid allocations on hot path.
pub struct SpscRingBuffer<T> {
    buffer: Box<[MaybeUninit<T>]>,
    capacity: usize,
    mask: usize,
    head: AtomicUsize, // Producer writes at head
    tail: AtomicUsize, // Consumer reads from tail
    overwrite_on_full: bool,
}

impl<T> SpscRingBuffer<T> {
    /// Create a new ring buffer with power-of-2 capacity
    pub fn new(config: RingBufferConfig) -> Self {
        let capacity = config.capacity.next_power_of_two();
        let mask = capacity - 1;
        
        let buffer = (0..capacity)
            .map(|_| MaybeUninit::uninit())
            .collect::<Vec<_>>()
            .into_boxed_slice();
        
        Self {
            buffer,
            capacity,
            mask,
            head: AtomicUsize::new(0),
            tail: AtomicUsize::new(0),
            overwrite_on_full: config.overwrite_on_full,
        }
    }

    /// Try to push an item (producer only)
    /// Returns Err(item) if full and overwrite_on_full is false
    pub fn try_push(&self, item: T) -> Result<(), T> {
        let head = self.head.load(Ordering::Acquire);
        let tail = self.tail.load(Ordering::Acquire);
        
        if self.is_full(head, tail) {
            if self.overwrite_on_full {
                // Overwrite oldest (advance tail)
                let new_tail = (tail + 1) & self.mask;
                self.tail.store(new_tail, Ordering::Release);
            } else {
                return Err(item);
            }
        }
        
        let slot = head & self.mask;
        unsafe {
            self.buffer[slot].write(item);
        }
        self.head.store((head + 1) & self.mask, Ordering::Release);
        Ok(())
    }

    /// Push an item, blocking if full (producer only)
    pub fn push(&self, item: T) {
        loop {
            if let Err(item) = self.try_push(item) {
                // Spin wait
                std::hint::spin_loop();
                continue;
            }
            break;
        }
    }

    /// Try to pop an item (consumer only)
    /// Returns None if empty
    pub fn try_pop(&self) -> Option<T> {
        let tail = self.tail.load(Ordering::Acquire);
        let head = self.head.load(Ordering::Acquire);
        
        if tail == head {
            return None; // Empty
        }
        
        let slot = tail & self.mask;
        let item = unsafe { self.buffer[slot].assume_init_read() };
        self.tail.store((tail + 1) & self.mask, Ordering::Release);
        Some(item)
    }

    /// Pop an item, blocking if empty (consumer only)
    pub fn pop(&self) -> T {
        loop {
            if let Some(item) = self.try_pop() {
                return item;
            }
            std::hint::spin_loop();
        }
    }

    /// Check if buffer is full
    #[inline]
    fn is_full(&self, head: usize, tail: usize) -> bool {
        ((head + 1) & self.mask) == tail
    }

    /// Check if buffer is empty
    #[inline]
    pub fn is_empty(&self) -> bool {
        let head = self.head.load(Ordering::Acquire);
        let tail = self.tail.load(Ordering::Acquire);
        head == tail
    }

    /// Get current length
    #[inline]
    pub fn len(&self) -> usize {
        let head = self.head.load(Ordering::Acquire);
        let tail = self.tail.load(Ordering::Acquire);
        (head.wrapping_sub(tail)) & self.mask
    }

    /// Get capacity
    #[inline]
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// Get utilization ratio (0.0 to 1.0)
    pub fn utilization(&self) -> f64 {
        self.len() as f64 / self.capacity as f64
    }

    /// Reset buffer (must be called when no concurrent access)
    pub fn clear(&mut self) {
        self.head.store(0, Ordering::Relaxed);
        self.tail.store(0, Ordering::Relaxed);
    }
}

/// Split into producer and consumer ends for thread safety
pub struct Producer<T> {
    buffer: *const SpscRingBuffer<T>,
}

pub struct Consumer<T> {
    buffer: *const SpscRingBuffer<T>,
}

impl<T> SpscRingBuffer<T> {
    pub fn split(&self) -> (Producer<T>, Consumer<T>) {
        let ptr = self as *const SpscRingBuffer<T>;
        (Producer { buffer: ptr }, Consumer { buffer: ptr })
    }
}

impl<T> Producer<T> {
    #[inline]
    pub fn try_push(&self, item: T) -> Result<(), T> {
        unsafe { (*self.buffer).try_push(item) }
    }

    #[inline]
    pub fn push(&self, item: T) {
        unsafe { (*self.buffer).push(item) }
    }
}

impl<T> Consumer<T> {
    #[inline]
    pub fn try_pop(&self) -> Option<T> {
        unsafe { (*self.buffer).try_pop() }
    }

    #[inline]
    pub fn pop(&self) -> T {
        unsafe { (*self.buffer).pop() }
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        unsafe { (*self.buffer).is_empty() }
    }

    #[inline]
    pub fn len(&self) -> usize {
        unsafe { (*self.buffer).len() }
    }
}

unsafe impl<T: Send> Send for Producer<T> {}
unsafe impl<T: Send> Send for Consumer<T> {}
unsafe impl<T: Send> Sync for Producer<T> {}
unsafe impl<T: Send> Sync for Consumer<T> {}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;

    #[test]
    fn test_spsc_basic() {
        let buffer = SpscRingBuffer::new(RingBufferConfig::default());
        
        buffer.push(1);
        buffer.push(2);
        buffer.push(3);
        
        assert_eq!(buffer.len(), 3);
        assert_eq!(buffer.try_pop(), Some(1));
        assert_eq!(buffer.try_pop(), Some(2));
        assert_eq!(buffer.try_pop(), Some(3));
        assert_eq!(buffer.try_pop(), None);
    }

    #[test]
    fn test_spsc_split() {
        let buffer = SpscRingBuffer::new(RingBufferConfig::default());
        let (producer, consumer) = buffer.split();
        
        producer.push(10);
        producer.push(20);
        
        assert_eq!(consumer.try_pop(), Some(10));
        assert_eq!(consumer.try_pop(), Some(20));
        assert_eq!(consumer.try_pop(), None);
    }

    #[test]
    fn test_spsc_threaded() {
        let buffer = SpscRingBuffer::new(RingBufferConfig { capacity: 1024, ..Default::default() });
        let (producer, consumer) = buffer.split();
        
        let producer_thread = thread::spawn(move || {
            for i in 0..10000 {
                producer.push(i);
            }
        });
        
        let mut received = Vec::new();
        while received.len() < 10000 {
            if let Some(v) = consumer.try_pop() {
                received.push(v);
            }
        }
        
        producer_thread.join().unwrap();
        assert_eq!(received.len(), 10000);
        assert_eq!(received[0], 0);
        assert_eq!(received[9999], 9999);
    }

    #[test]
    fn test_spsc_overwrite() {
        let config = RingBufferConfig {
            capacity: 4,
            overwrite_on_full: true,
        };
        let buffer = SpscRingBuffer::new(config);
        
        buffer.push(1);
        buffer.push(2);
        buffer.push(3);
        buffer.push(4); // Fills buffer
        buffer.push(5); // Overwrites oldest (1)
        
        assert_eq!(buffer.len(), 4);
        assert_eq!(buffer.try_pop(), Some(2)); // 1 was overwritten
        assert_eq!(buffer.try_pop(), Some(3));
        assert_eq!(buffer.try_pop(), Some(4));
        assert_eq!(buffer.try_pop(), Some(5));
    }

    #[test]
    fn test_spsc_utilization() {
        let buffer = SpscRingBuffer::new(RingBufferConfig { capacity: 100, ..Default::default() });
        
        assert_eq!(buffer.utilization(), 0.0);
        
        for i in 0..50 {
            buffer.push(i);
        }
        assert!((buffer.utilization() - 0.5).abs() < 0.01);
        
        for _ in 0..50 {
            buffer.try_pop();
        }
        assert_eq!(buffer.utilization(), 0.0);
    }
}