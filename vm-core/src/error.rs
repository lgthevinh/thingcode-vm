/// Fault raised by loading or running a program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    /// Program length is not a multiple of 4 bytes.
    BadProgram,
    BadOpcode(i32),
    /// Fetch or jump target outside the program.
    PcOutOfRange,
    StackOverflow,
    StackUnderflow,
    BadGlobal(i32),
    DivByZero,
    CallOverflow,
    CallUnderflow,
    /// `INVOKE_STATIC`, reserved.
    NotImplemented,
    BadNative(i32),
    BadMem {
        ptr: i32,
        len: usize,
    },
    /// A native failed on the runtime side, e.g. a bad device id or an I2C error.
    NativeFailed,
}

/// Fault and the pc of the instruction that raised it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Error {
    pub pc: usize,
    pub kind: ErrorKind,
}
