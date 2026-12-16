use core::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    BadOpcode(i32),
    PcOutOfRange,
    StackOverflow,
    StackUnderflow,
    DivByZero,
    CallOverflow,
    CallUnderflow,
    NotImplemented,
    BadNative(i32),
    BadMem { ptr: i32, len: i32 },
    NativeFailed,
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::BadOpcode(op) => write!(f, "bad opcode {op}"),
            Self::PcOutOfRange => write!(f, "pc is outside the program"),
            Self::StackOverflow => write!(f, "operand stack overflow"),
            Self::StackUnderflow => write!(f, "operand stack underflow"),
            Self::DivByZero => write!(f, "division by zero"),
            Self::CallOverflow => write!(f, "call stack overflow"),
            Self::CallUnderflow => write!(f, "return with an empty call stack"),
            Self::NotImplemented => write!(f, "opcode is not implemented"),
            Self::BadNative(id) => write!(f, "no native with id {id:#06x}"),
            Self::BadMem { ptr, len } => write!(f, "{len} bytes at address {ptr} are outside memory"),
            Self::NativeFailed => write!(f, "native failed"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EngineError {
    pub pc: usize,
    pub fault: Fault,
}

impl fmt::Display for EngineError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{} at pc {}", self.fault, self.pc)
    }
}
