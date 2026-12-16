pub struct Memory<'m> {
    pub stack: &'m mut [i32],
    pub call_stack: &'m mut [u32],
    pub mem: &'m mut [u8],
}
