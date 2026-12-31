//! Typed sampling ports: the Rust face of the APEX sampling-port services.
//!
//! The raw services in [`crate::apex`] take an address and a length, because
//! that is what a C application and the ARINC 653 header want. A Rust
//! partition should not build a pointer out of a local variable on every call,
//! so this module wraps one port in a value with the type of its message:
//!
//! ```ignore
//! let altitude = SamplingPort::<f32>::new(PORT_ALTITUDE);
//! altitude.write(35_000.0)?;
//! if let Some(value) = altitude.read()? { /* a fresh sample */ }
//! ```
//!
//! A sampling port carries the **latest** message: a reader that comes late
//! gets the last value and never a queue of old ones, and a port that nobody
//! wrote reads as `None` (the validity of the port is false).
//!
//! OSAVI gives a port a message of eight bytes, which is one plain word: the
//! kernel copies one `u64`. [`Message`] maps a Rust type to that word, so a
//! `f32` travels as its bit pattern and a `u32` as itself. A message larger
//! than a word is a struct that a partition packs into a `u64` (or a port for
//! each field, which is what the loop of the demonstration does).

use core::marker::PhantomData;

use crate::apex::{self, RETURN_CODE_TYPE};

/// The result of an APEX call: the value, or the return code that says why not.
pub type ApexResult<T> = Result<T, RETURN_CODE_TYPE>;

/// A value that fits the eight-byte message of a sampling port.
pub trait Message: Copy {
    /// The message as the word that the kernel carries.
    fn to_word(self) -> u64;
    /// The message back from the word that the kernel carried.
    fn from_word(word: u64) -> Self;
}

impl Message for u64 {
    fn to_word(self) -> u64 { self }
    fn from_word(word: u64) -> Self { word }
}

impl Message for u32 {
    fn to_word(self) -> u64 { u64::from(self) }
    fn from_word(word: u64) -> Self { word as u32 }
}

impl Message for i64 {
    fn to_word(self) -> u64 { self as u64 }
    fn from_word(word: u64) -> Self { word as i64 }
}

impl Message for f32 {
    fn to_word(self) -> u64 { u64::from(self.to_bits()) }
    fn from_word(word: u64) -> Self { f32::from_bits(word as u32) }
}

impl Message for f64 {
    fn to_word(self) -> u64 { self.to_bits() }
    fn from_word(word: u64) -> Self { f64::from_bits(word) }
}

impl Message for bool {
    fn to_word(self) -> u64 { u64::from(self) }
    fn from_word(word: u64) -> Self { word != 0 }
}

/// One sampling port, with the type of the message that it carries.
pub struct SamplingPort<T: Message> {
    id: u64,
    message: PhantomData<T>,
}

impl<T: Message> SamplingPort<T> {
    /// The port with this identifier, as the configuration names it.
    pub const fn new(id: u64) -> Self {
        SamplingPort { id, message: PhantomData }
    }

    /// The identifier of the port.
    pub const fn id(&self) -> u64 {
        self.id
    }

    /// Publishes a message: the next reader sees this value.
    pub fn write(&self, value: T) -> ApexResult<()> {
        let mut word = value.to_word();
        let mut rc = RETURN_CODE_TYPE::NO_ERROR;
        apex::WRITE_SAMPLING_MESSAGE(
            self.id,
            &mut word as *mut u64 as u64,
            8,
            &mut rc,
        );
        match rc {
            RETURN_CODE_TYPE::NO_ERROR => Ok(()),
            code => Err(code),
        }
    }

    /// Reads the latest message, or `None` when nobody wrote the port yet.
    pub fn read(&self) -> ApexResult<Option<T>> {
        let mut word: u64 = 0;
        let mut length: u64 = 0;
        let mut validity: u64 = 0;
        let mut rc = RETURN_CODE_TYPE::NO_ERROR;
        apex::READ_SAMPLING_MESSAGE(
            self.id,
            &mut word as *mut u64 as u64,
            &mut length,
            &mut validity,
            &mut rc,
        );
        match rc {
            RETURN_CODE_TYPE::NO_ERROR => Ok(if validity == 1 {
                Some(T::from_word(word))
            } else {
                None
            }),
            code => Err(code),
        }
    }

    /// Reads the latest message, or `default` when the port was never written.
    pub fn read_or(&self, default: T) -> T {
        match self.read() {
            Ok(Some(value)) => value,
            _ => default,
        }
    }
}
