use crate::runtime::Memory;

pub struct Context<'p> {
    pub prog: &'p [u8],
    pub pc: usize,
    pub sp: usize,
    pub call_sp: usize,
    pub memory: Memory<'static>,
    pub halted: bool,
}

impl Context<'_> {
    pub fn new(memory: Memory<'static>) -> Self {
        Self {
            prog: &[],
            pc: 0,
            sp: 0,
            call_sp: 0,
            memory,
            halted: true,
        }
    }
}
