#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    BadProgram,
    BadOpcode(i32),
    PcOutOfRange,
    StackOverflow,
    StackUnderflow,
    DivByZero,
    CallOverflow,
    CallUnderflow,
    NotImplemented,
    BadNative(i32),
    BadMem { ptr: i32, len: usize },
    NativeFailed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Error {
    pub pc: usize,
    pub kind: ErrorKind,
}
