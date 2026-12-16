use crate::engine::Engine;
use crate::error::ErrorKind;

/// First id of the runtime-specific native range.
pub const NATIVE_SPECIFIC_BASE: i32 = 0x8000;
/// Largest native id.
pub const NATIVE_ID_MAX: i32 = 0xFFFF;

/// Runtime function called by `INVOKE_NATIVE`, pops its arguments from the engine stack.
pub type NativeFn<R> = fn(&mut Engine, &mut R) -> Result<(), ErrorKind>;

/// Native tables of a runtime: `common[i]` is id `i`, `specific[i]` is id `NATIVE_SPECIFIC_BASE + i`.
pub struct Natives<R: 'static> {
    pub common: &'static [NativeFn<R>],
    pub specific: &'static [NativeFn<R>],
}

impl<R> Natives<R> {
    pub(crate) fn find(&self, id: i32) -> Option<NativeFn<R>> {
        if !(0..=NATIVE_ID_MAX).contains(&id) {
            return None;
        }

        let (table, idx) = if id >= NATIVE_SPECIFIC_BASE {
            (self.specific, id - NATIVE_SPECIFIC_BASE)
        } else {
            (self.common, id)
        };
        table.get(idx as usize).copied()
    }
}
