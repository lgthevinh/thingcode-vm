//! Thingcode stack VM: engine, opcodes, natives and the `Vm` instance.

#![no_std]

mod engine;
mod error;
mod native;
pub mod op;
mod vm;

pub use engine::{CALL_DEPTH, Engine, GLOBAL_SLOTS, MEM_LEN, STACK_LEN};
pub use error::{Error, ErrorKind};
pub use native::{NATIVE_ID_MAX, NATIVE_SPECIFIC_BASE, NativeFn, Natives};
pub use vm::{Status, Vm};

/// Encodes Thingcode words into a `&'static [u8]` program for `Vm::load`.
#[macro_export]
macro_rules! program {
    ($($word:expr),* $(,)?) => {{
        const WORDS: &[i32] = &[$($word),*];
        const BYTES: [u8; WORDS.len() * 4] = $crate::encode(WORDS);
        &BYTES
    }};
}

/// Encodes words as little-endian bytes, `N` must be `4 * words.len()`.
#[doc(hidden)]
pub const fn encode<const N: usize>(words: &[i32]) -> [u8; N] {
    let mut out = [0; N];
    let mut i = 0;
    while i < words.len() {
        let b = words[i].to_le_bytes();
        out[4 * i] = b[0];
        out[4 * i + 1] = b[1];
        out[4 * i + 2] = b[2];
        out[4 * i + 3] = b[3];
        i += 1;
    }
    out
}
