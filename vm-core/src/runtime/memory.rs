pub struct Memory<'m> {
    pub stack: &'m mut [i32],
    pub call_stack: &'m mut [u32],
    pub mem: &'m mut [u8],
}

impl Memory<'_> {
    pub fn reborrow(&mut self) -> Memory<'_> {
        Memory {
            stack: self.stack,
            call_stack: self.call_stack,
            mem: self.mem,
        }
    }
}
