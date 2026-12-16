mod define;
mod memory;

pub use define::{NATIVE_ID_MAX, NATIVE_SPECIFIC_BASE};
pub use memory::Memory;

use crate::engine::Context;
use crate::error::ErrorKind;

pub trait Runtime {
    fn allocate(&mut self) -> Memory<'static>;
    fn invoke(&mut self, id: i32, ctx: &mut Context) -> Result<(), ErrorKind>;
}
