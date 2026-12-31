//! The frame of the hardware-in-the-loop link, byte for byte the frame of the
//! `avio-hil` project (`docs/link.md` there):
//!
//! ```text
//!  0  u8  0xA6   magic
//!  1  u8  0x53   magic
//!  2  u8  1      version
//!  3  u8  kind   1 = state
//!  4  u32 seq    sender's frame counter
//!  8  u32 t_us   sender's time in microseconds
//! 12  u8  count  signals, at most 8
//! 13  u8  0      reserved
//! 14  4*count   f32 signals, little-endian
//! ..  u16 flags  reserved, 0
//! ..  u16 crc    CRC-16/CCITT-FALSE over every byte before it
//! ```
//!
//! The board of the Sophron demonstration speaks the same frame, and the plant
//! of the bench is the same plant: what changes between the two boards is the
//! wire (a virtual COM port there, the mini UART here) and the operating
//! system that holds the task to its period.

/// The first byte of the magic of a frame.
pub const MAGIC_0: u8 = 0xA6;
/// The second byte of the magic of a frame.
pub const MAGIC_1: u8 = 0x53;
/// The version of the layout of a frame.
pub const VERSION: u8 = 1;
/// The kind of a frame that carries a state: both directions use it.
pub const KIND_STATE: u8 = 1;
/// The signals that a frame can carry.
pub const MAX_SIGNALS: usize = 8;
/// The bytes before the signals.
pub const HEADER_LEN: usize = 14;
/// The longest frame: header, signals and the two words after them.
pub const LEN_MAX: usize = HEADER_LEN + 4 * MAX_SIGNALS + 4;

/// The length of a frame that carries `count` signals.
pub const fn frame_len(count: usize) -> usize {
    HEADER_LEN + 4 * count + 4
}

/// CRC-16/CCITT-FALSE: polynomial 0x1021, initial value 0xFFFF, no reflection
/// and no final XOR. The check vector `123456789` gives `0x29B1`.
pub fn crc16(data: &[u8]) -> u16 {
    let mut crc: u16 = 0xFFFF;
    for byte in data {
        crc ^= u16::from(*byte) << 8;
        for _ in 0..8 {
            crc = if crc & 0x8000 != 0 {
                (crc << 1) ^ 0x1021
            } else {
                crc << 1
            };
        }
    }
    crc
}

/// One frame of the link.
#[derive(Copy, Clone)]
pub struct Frame {
    /// The sender's frame counter.
    pub seq: u32,
    /// The sender's time, in microseconds.
    pub t_us: u32,
    /// The kind of the frame.
    pub kind: u8,
    /// The signals of the frame.
    pub values: [f32; MAX_SIGNALS],
    /// How many of `values` are valid.
    pub count: u8,
}

impl Frame {
    /// An empty frame of the given kind.
    pub const fn new(seq: u32, t_us: u32, kind: u8) -> Self {
        Frame { seq, t_us, kind, values: [0.0; MAX_SIGNALS], count: 0 }
    }

    /// Adds a signal, and tells whether the frame had room for it.
    pub fn push(&mut self, value: f32) -> bool {
        let index = self.count as usize;
        if index >= MAX_SIGNALS {
            return false;
        }
        self.values[index] = value;
        self.count += 1;
        true
    }

    /// Writes the frame into `out`, and gives its length.
    pub fn encode(&self, out: &mut [u8; LEN_MAX]) -> Option<usize> {
        let count = self.count as usize;
        if count > MAX_SIGNALS {
            return None;
        }
        let length = frame_len(count);
        out[0] = MAGIC_0;
        out[1] = MAGIC_1;
        out[2] = VERSION;
        out[3] = self.kind;
        out[4..8].copy_from_slice(&self.seq.to_le_bytes());
        out[8..12].copy_from_slice(&self.t_us.to_le_bytes());
        out[12] = self.count;
        out[13] = 0;
        for (index, value) in self.values[..count].iter().enumerate() {
            let offset = HEADER_LEN + 4 * index;
            out[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
        }
        let flags = length - 4;
        out[flags..flags + 2].copy_from_slice(&0u16.to_le_bytes());
        let crc = crc16(&out[..length - 2]);
        out[length - 2..length].copy_from_slice(&crc.to_le_bytes());
        Some(length)
    }

    /// Reads a frame from the bytes of exactly one frame.
    pub fn decode(bytes: &[u8]) -> Option<Frame> {
        if bytes.len() < HEADER_LEN + 4 {
            return None;
        }
        if bytes[0] != MAGIC_0 || bytes[1] != MAGIC_1 || bytes[2] != VERSION {
            return None;
        }
        let count = usize::from(bytes[12]);
        if count > MAX_SIGNALS || bytes.len() != frame_len(count) {
            return None;
        }
        let length = frame_len(count);
        let crc = u16::from_le_bytes([bytes[length - 2], bytes[length - 1]]);
        if crc != crc16(&bytes[..length - 2]) {
            return None;
        }
        let mut frame = Frame::new(
            u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]),
            u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]),
            bytes[3],
        );
        for index in 0..count {
            let offset = HEADER_LEN + 4 * index;
            frame.values[index] = f32::from_le_bytes([
                bytes[offset],
                bytes[offset + 1],
                bytes[offset + 2],
                bytes[offset + 3],
            ]);
        }
        frame.count = bytes[12];
        Some(frame)
    }
}

/// The decoder of a stream of bytes: it holds the tail of a frame until the
/// rest arrives, and resynchronises on the next magic after a fault.
pub struct Decoder {
    buffer: [u8; LEN_MAX],
    length: usize,
    /// The frames that passed their CRC.
    pub frames: u32,
    /// The frames that failed their CRC.
    pub crc_errors: u32,
    /// The bytes that the decoder dropped to find a magic again.
    pub resyncs: u32,
}

impl Decoder {
    /// An empty decoder.
    pub const fn new() -> Self {
        Decoder { buffer: [0; LEN_MAX], length: 0, frames: 0, crc_errors: 0, resyncs: 0 }
    }

    /// Adds one byte, and gives the whole frame that it completed.
    pub fn push(&mut self, byte: u8) -> Option<Frame> {
        if self.length >= LEN_MAX {
            // The buffer cannot hold another byte, so the head is not a frame.
            self.drop_front(1);
        }
        self.buffer[self.length] = byte;
        self.length += 1;

        loop {
            // A line that starts in the middle of a frame has no other way back in step.
            while self.length > 0 && self.buffer[0] != MAGIC_0 {
                self.drop_front(1);
                self.resyncs += 1;
            }
            if self.length < HEADER_LEN {
                return None;
            }
            if self.buffer[1] != MAGIC_1 || self.buffer[2] != VERSION {
                self.drop_front(1);
                self.resyncs += 1;
                continue;
            }
            let count = usize::from(self.buffer[12]);
            if count > MAX_SIGNALS {
                self.drop_front(1);
                self.resyncs += 1;
                continue;
            }
            let length = frame_len(count);
            if self.length < length {
                return None;
            }
            match Frame::decode(&self.buffer[..length]) {
                Some(frame) => {
                    self.drop_front(length);
                    self.frames += 1;
                    return Some(frame);
                }
                None => {
                    self.drop_front(1);
                    self.crc_errors += 1;
                    self.resyncs += 1;
                }
            }
        }
    }

    fn drop_front(&mut self, count: usize) {
        if count >= self.length {
            self.length = 0;
            return;
        }
        self.buffer.copy_within(count..self.length, 0);
        self.length -= count;
    }
}
