mod define;
mod memory;

pub use define::{
    ERR_AGAIN, NATIVE_ID_MAX, NATIVE_SPECIFIC_BASE, PRINT_INT, PRINT_STR, READ_STR, TARGET_ANY, TARGET_DESKTOP,
    TARGET_LINUX, TARGET_THINGBOT,
};
pub use memory::Memory;

use crate::engine::ErrorKind;
use crate::program::Context;

pub trait Runtime {
    const TARGET: u16;

    fn allocate(&mut self) -> Memory<'static>;
    fn invoke(&mut self, id: i32, ctx: &mut Context) -> Result<(), ErrorKind>;
}
