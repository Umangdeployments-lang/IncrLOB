//! Binary Replay System - Deterministic Tick Recording & Playback

use incrlob_core::events::{MarketEvent, EventType, Side, Exchange};
use incrlob_core::telemetry::now_ns;
use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::Path;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum ReplayError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Corrupt data: {0}")]
    Corrupt(String),
    #[error("Version mismatch: expected {expected}, got {found}")]
    VersionMismatch { expected: u32, found: u32 },
}

/// Binary format version
const REPLAY_VERSION: u32 = 1;
/// Magic bytes: "INCR"
const REPLAY_MAGIC: [u8; 4] = *b"INCR";

/// Binary tick record (matches MarketEvent layout for zero-copy)
#[repr(C, packed)]
#[derive(Debug, Clone, Copy)]
pub struct BinaryTick {
    pub exchange_ts_ns: u64,
    pub ingest_ts_ns: u64,
    pub order_id: u64,
    pub price_ticks: i64,
    pub qty_lots: u64,
    pub event_type: u8,
    pub side: u8,
    pub exchange: u8,
    pub symbol_id: u16,
    pub sequence: u64,
}

impl BinaryTick {
    pub const SIZE: usize = 64; // Same as MarketEvent

    pub fn from_event(event: &MarketEvent) -> Self {
        Self {
            exchange_ts_ns: event.exchange_ts_ns,
            ingest_ts_ns: event.ingest_ts_ns,
            order_id: event.order_id,
            price_ticks: event.price_ticks,
            qty_lots: event.qty_lots,
            event_type: event.event_type as u8,
            side: event.side as u8,
            exchange: event.exchange as u8,
            symbol_id: event.symbol_id,
            sequence: event.sequence,
        }
    }

    pub fn to_event(&self) -> MarketEvent {
        MarketEvent {
            exchange_ts_ns: self.exchange_ts_ns,
            ingest_ts_ns: self.ingest_ts_ns,
            order_id: self.order_id,
            price_ticks: self.price_ticks,
            qty_lots: self.qty_lots,
            event_type: match self.event_type {
                0 => EventType::Add,
                1 => EventType::Modify,
                2 => EventType::Cancel,
                3 => EventType::Trade,
                4 => EventType::Snapshot,
                _ => EventType::Add,
            },
            side: match self.side {
                0 => Side::Bid,
                1 => Side::Ask,
                _ => Side::Bid,
            },
            exchange: match self.exchange {
                0 => Exchange::Binance,
                1 => Exchange::Coinbase,
                _ => Exchange::Synthetic,
            },
            symbol_id: self.symbol_id,
            sequence: self.sequence,
            _padding: [0; 22],
        }
    }
}

/// Replay file header
#[repr(C, packed)]
#[derive(Debug, Clone, Copy)]
pub struct ReplayHeader {
    pub magic: [u8; 4],
    pub version: u32,
    pub symbol_id: u16,
    pub exchange: u8,
    pub tick_size_micros: u32, // For reference
    pub lot_size_micros: u32,
    pub start_ts_ns: u64,
    pub end_ts_ns: u64,
    pub tick_count: u64,
    pub reserved: [u8; 32],
}

impl ReplayHeader {
    pub const SIZE: usize = 64;

    pub fn new(symbol_id: u16, exchange: Exchange) -> Self {
        Self {
            magic: REPLAY_MAGIC,
            version: REPLAY_VERSION,
            symbol_id,
            exchange: exchange as u8,
            tick_size_micros: 10000, // 0.01 = 10000 micros
            lot_size_micros: 1000,   // 0.001 = 1000 micros
            start_ts_ns: 0,
            end_ts_ns: 0,
            tick_count: 0,
            reserved: [0; 32],
        }
    }

    pub fn validate(&self) -> Result<(), ReplayError> {
        if self.magic != REPLAY_MAGIC {
            return Err(ReplayError::Corrupt("Invalid magic bytes".to_string()));
        }
        if self.version != REPLAY_VERSION {
            return Err(ReplayError::VersionMismatch {
                expected: REPLAY_VERSION,
                found: self.version,
            });
        }
        Ok(())
    }
}

/// Replay Writer - records live ticks to binary file
pub struct ReplayWriter {
    writer: BufWriter<File>,
    header: ReplayHeader,
    tick_count: u64,
    first_ts: Option<u64>,
}

impl ReplayWriter {
    pub fn create<P: AsRef<Path>>(path: P, symbol_id: u16, exchange: Exchange) -> Result<Self, ReplayError> {
        let file = File::create(path)?;
        let writer = BufWriter::new(file);
        let header = ReplayHeader::new(symbol_id, exchange);
        
        let mut s = Self {
            writer,
            header,
            tick_count: 0,
            first_ts: None,
        };
        
        // Write placeholder header
        s.write_header()?;
        Ok(s)
    }

    pub fn write_tick(&mut self, event: &MarketEvent) -> Result<(), ReplayError> {
        let tick = BinaryTick::from_event(event);
        
        if self.first_ts.is_none() {
            self.first_ts = Some(event.exchange_ts_ns);
            self.header.start_ts_ns = event.exchange_ts_ns;
        }
        self.header.end_ts_ns = event.exchange_ts_ns;
        self.tick_count += 1;
        
        self.writer.write_all(&Self::tick_to_bytes(&tick))?;
        Ok(())
    }

    pub fn flush(&mut self) -> Result<(), ReplayError> {
        self.writer.flush()?;
        Ok(())
    }

    pub fn finalize(mut self) -> Result<u64, ReplayError> {
        self.header.tick_count = self.tick_count;
        self.writer.seek(std::io::SeekFrom::Start(0))?;
        self.write_header()?;
        self.writer.flush()?;
        Ok(self.tick_count)
    }

    fn write_header(&mut self) -> Result<(), ReplayError> {
        let bytes = Self::header_to_bytes(&self.header);
        self.writer.write_all(&bytes)?;
        Ok(())
    }

    fn header_to_bytes(header: &ReplayHeader) -> [u8; 64] {
        unsafe { std::mem::transmute(*header) }
    }

    fn tick_to_bytes(tick: &BinaryTick) -> [u8; 64] {
        unsafe { std::mem::transmute(*tick) }
    }
}

/// Replay Reader - reads binary ticks for deterministic replay
pub struct ReplayReader {
    reader: BufReader<File>,
    header: ReplayHeader,
    ticks_read: u64,
}

impl ReplayReader {
    pub fn open<P: AsRef<Path>>(path: P) -> Result<Self, ReplayError> {
        let file = File::open(path)?;
        let mut reader = BufReader::new(file);
        
        // Read header
        let mut header_bytes = [0u8; 64];
        reader.read_exact(&mut header_bytes)?;
        let header: ReplayHeader = unsafe { std::mem::transmute(header_bytes) };
        header.validate()?;
        
        Ok(Self {
            reader,
            header,
            ticks_read: 0,
        })
    }

    pub fn header(&self) -> &ReplayHeader {
        &self.header
    }

    pub fn total_ticks(&self) -> u64 {
        self.header.tick_count
    }

    pub fn read_next(&mut self) -> Result<Option<MarketEvent>, ReplayError> {
        if self.ticks_read >= self.header.tick_count {
            return Ok(None);
        }

        let mut tick_bytes = [0u8; 64];
        match self.reader.read_exact(&mut tick_bytes) {
            Ok(_) => {
                let tick: BinaryTick = unsafe { std::mem::transmute(tick_bytes) };
                self.ticks_read += 1;
                Ok(Some(tick.to_event()))
            }
            Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => Ok(None),
            Err(e) => Err(ReplayError::Io(e)),
        }
    }

    pub fn read_all(&mut self) -> Result<Vec<MarketEvent>, ReplayError> {
        let mut events = Vec::with_capacity(self.header.tick_count as usize);
        while let Some(evt) = self.read_next()? {
            events.push(evt);
        }
        Ok(events)
    }

    pub fn reset(&mut self) -> Result<(), ReplayError> {
        self.reader.seek(std::io::SeekFrom::Start(ReplayHeader::SIZE as u64))?;
        self.ticks_read = 0;
        Ok(())
    }

    /// Replay at specified speed (1.0 = real-time, >1.0 = faster)
    pub fn replay_at_speed<F>(&mut self, speed: f64, mut callback: F) -> Result<(), ReplayError>
    where
        F: FnMut(&MarketEvent) -> Result<(), ReplayError>,
    {
        let mut prev_ts = None;
        let start_real = std::time::Instant::now();
        
        while let Some(evt) = self.read_next()? {
            if let Some(prev) = prev_ts {
                let dt_ns = evt.exchange_ts_ns.saturating_sub(prev);
                let dt_scaled = (dt_ns as f64 / speed) as u64;
                
                let target = start_real + std::time::Duration::from_nanos(dt_scaled);
                while std::time::Instant::now() < target {
                    std::hint::spin_loop();
                }
            }
            prev_ts = Some(evt.exchange_ts_ns);
            callback(&evt)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use incrlob_core::events::{MarketEvent, EventType, Side, Exchange};
    use tempfile::NamedTempFile;

    #[test]
    fn test_replay_write_read() {
        let tmp = NamedTempFile::new().unwrap();
        let path = tmp.path();
        
        // Write
        let mut writer = ReplayWriter::create(path, 0, Exchange::Binance).unwrap();
        
        for i in 0..100 {
            let evt = MarketEvent::new(
                1000000 * i,
                i,
                5000000 + i as i64,
                1000,
                EventType::Add,
                if i % 2 == 0 { Side::Bid } else { Side::Ask },
                Exchange::Binance,
                0,
                i,
            );
            writer.write_tick(&evt).unwrap();
        }
        
        let count = writer.finalize().unwrap();
        assert_eq!(count, 100);
        
        // Read
        let mut reader = ReplayReader::open(path).unwrap();
        assert_eq!(reader.total_ticks(), 100);
        
        let events = reader.read_all().unwrap();
        assert_eq!(events.len(), 100);
        
        for (i, evt) in events.iter().enumerate() {
            assert_eq!(evt.order_id, i as u64);
            assert_eq!(evt.sequence, i as u64);
        }
    }

    #[test]
    fn test_binary_tick_conversion() {
        let evt = MarketEvent::new(
            1234567890,
            42,
            5000000,
            1000,
            EventType::Trade,
            Side::Ask,
            Exchange::Coinbase,
            1,
            100,
        );
        
        let tick = BinaryTick::from_event(&evt);
        let evt2 = tick.to_event();
        
        assert_eq!(evt.exchange_ts_ns, evt2.exchange_ts_ns);
        assert_eq!(evt.order_id, evt2.order_id);
        assert_eq!(evt.price_ticks, evt2.price_ticks);
        assert_eq!(evt.qty_lots, evt2.qty_lots);
        assert_eq!(evt.event_type, evt2.event_type);
        assert_eq!(evt.side, evt2.side);
        assert_eq!(evt.exchange, evt2.exchange);
        assert_eq!(evt.symbol_id, evt2.symbol_id);
        assert_eq!(evt.sequence, evt2.sequence);
    }

    #[test]
    fn test_replay_reset() {
        let tmp = NamedTempFile::new().unwrap();
        let path = tmp.path();
        
        let mut writer = ReplayWriter::create(path, 0, Exchange::Binance).unwrap();
        for i in 0..10 {
            let evt = MarketEvent::synthetic(5000000, 1000, EventType::Add, Side::Bid);
            writer.write_tick(&evt).unwrap();
        }
        writer.finalize().unwrap();
        
        let mut reader = ReplayReader::open(path).unwrap();
        let events1 = reader.read_all().unwrap();
        assert_eq!(events1.len(), 10);
        
        reader.reset().unwrap();
        let events2 = reader.read_all().unwrap();
        assert_eq!(events2.len(), 10);
        
        // Verify identical
        for (a, b) in events1.iter().zip(events2.iter()) {
            assert_eq!(a.order_id, b.order_id);
            assert_eq!(a.sequence, b.sequence);
        }
    }
}