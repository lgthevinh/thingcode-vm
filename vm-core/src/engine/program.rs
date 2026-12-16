use crate::runtime::Memory;

pub struct Context<'p> {
    pub prog: &'p [u8],
    pub pc: usize,
    pub sp: usize,
    pub call_sp: usize,
    pub memory: Memory<'static>,
    pub halted: bool,
}
