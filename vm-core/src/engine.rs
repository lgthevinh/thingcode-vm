use crate::error::ErrorKind::{self, *};
use crate::native::Natives;
use crate::op::*;

/// Global slots, 1 KB.
pub const GLOBAL_SLOTS: usize = 256;
/// Operand stack slots.
pub const STACK_LEN: usize = 256;
/// Maximum nested calls.
pub const CALL_DEPTH: usize = 64;
/// Linear memory bytes.
pub const MEM_LEN: usize = 4096;

/// Outcome of one instruction.
pub(crate) enum Step {
    Continue,
    Halt,
    Wait(u32),
}

/// Interpreter and execution state of one program, knows nothing about the board.
pub struct Engine {
    pc: usize,
    stack: [i32; STACK_LEN],
    sp: usize,
    calls: [usize; CALL_DEPTH],
    call_sp: usize,
    globals: [i32; GLOBAL_SLOTS],
    mem: [u8; MEM_LEN],
}

impl Engine {
    pub const fn new() -> Self {
        Self {
            pc: 0,
            stack: [0; STACK_LEN],
            sp: 0,
            calls: [0; CALL_DEPTH],
            call_sp: 0,
            globals: [0; GLOBAL_SLOTS],
            mem: [0; MEM_LEN],
        }
    }

    /// Clears registers, globals and memory for a new program.
    pub(crate) fn reset(&mut self) {
        self.pc = 0;
        self.sp = 0;
        self.call_sp = 0;
        self.globals.fill(0);
        self.mem.fill(0);
    }

    /// Word index of the next instruction.
    pub fn pc(&self) -> usize {
        self.pc
    }

    /// Operand stack, top last.
    pub fn stack(&self) -> &[i32] {
        &self.stack[..self.sp]
    }

    pub fn globals(&self) -> &[i32; GLOBAL_SLOTS] {
        &self.globals
    }

    pub fn push(&mut self, val: i32) -> Result<(), ErrorKind> {
        *self.stack.get_mut(self.sp).ok_or(StackOverflow)? = val;
        self.sp += 1;
        Ok(())
    }

    pub fn pop(&mut self) -> Result<i32, ErrorKind> {
        self.sp = self.sp.checked_sub(1).ok_or(StackUnderflow)?;
        Ok(self.stack[self.sp])
    }

    /// Bounds-checked `mem[ptr .. ptr + len]`.
    pub fn mem(&mut self, ptr: i32, len: usize) -> Result<&mut [u8], ErrorKind> {
        usize::try_from(ptr)
            .ok()
            .and_then(|p| self.mem.get_mut(p..p.checked_add(len)?))
            .ok_or(BadMem { ptr, len })
    }

    fn fetch(&mut self, prog: &[u8]) -> Result<i32, ErrorKind> {
        let word = self
            .pc
            .checked_mul(4)
            .and_then(|at| prog.get(at..)?.first_chunk::<4>())
            .ok_or(PcOutOfRange)?;
        self.pc += 1;
        Ok(i32::from_le_bytes(*word))
    }

    fn global(&mut self, idx: i32) -> Result<&mut i32, ErrorKind> {
        usize::try_from(idx)
            .ok()
            .and_then(|i| self.globals.get_mut(i))
            .ok_or(BadGlobal(idx))
    }

    /// Pops `b` then `a` and pushes `f(a, b)`.
    fn binary(&mut self, f: fn(i32, i32) -> Result<i32, ErrorKind>) -> Result<(), ErrorKind> {
        let b = self.pop()?;
        let a = self.pop()?;
        self.push(f(a, b)?)
    }

    pub(crate) fn step<R>(&mut self, prog: &[u8], natives: &Natives<R>, rt: &mut R) -> Result<Step, ErrorKind> {
        let op = self.fetch(prog)?;
        log::debug!("pc {} op {} sp {}", self.pc - 1, op, self.sp);

        match op {
            HLT => return Ok(Step::Halt),
            PSH => {
                let val = self.fetch(prog)?;
                self.push(val)?;
            }
            // ADD, SUB and MUL wrap on overflow
            ADD => self.binary(|a, b| Ok(a.wrapping_add(b)))?,
            SUB => self.binary(|a, b| Ok(a.wrapping_sub(b)))?,
            MUL => self.binary(|a, b| Ok(a.wrapping_mul(b)))?,
            // wrapping_div/rem give MIN / -1 = MIN and MIN % -1 = 0 instead of overflowing
            DIV => self.binary(|a, b| if b == 0 { Err(DivByZero) } else { Ok(a.wrapping_div(b)) })?,
            MOD => self.binary(|a, b| if b == 0 { Err(DivByZero) } else { Ok(a.wrapping_rem(b)) })?,
            GT => self.binary(|a, b| Ok((a > b) as i32))?,
            GTE => self.binary(|a, b| Ok((a >= b) as i32))?,
            LT => self.binary(|a, b| Ok((a < b) as i32))?,
            LTE => self.binary(|a, b| Ok((a <= b) as i32))?,
            EQ => self.binary(|a, b| Ok((a == b) as i32))?,
            NEQ => self.binary(|a, b| Ok((a != b) as i32))?,
            GLOAD => {
                let idx = self.fetch(prog)?;
                let val = *self.global(idx)?;
                self.push(val)?;
            }
            GSTORE => {
                let idx = self.fetch(prog)?;
                let val = self.pop()?;
                *self.global(idx)? = val;
            }
            JMP => self.pc = target(self.fetch(prog)?)?,
            JNZ => {
                let to = target(self.fetch(prog)?)?;
                if self.pop()? != 0 {
                    self.pc = to;
                }
            }
            CALL => {
                let to = target(self.fetch(prog)?)?;
                // pc already points past the operand, which is the return address
                *self.calls.get_mut(self.call_sp).ok_or(CallOverflow)? = self.pc;
                self.call_sp += 1;
                self.pc = to;
            }
            RET => {
                self.call_sp = self.call_sp.checked_sub(1).ok_or(CallUnderflow)?;
                self.pc = self.calls[self.call_sp];
            }
            // the pause is handed to the host so the engine does not depend on a timer
            WAIT => return Ok(Step::Wait(self.pop()?.max(0) as u32)),
            INVOKE_STATIC => return Err(NotImplemented),
            INVOKE_NATIVE => {
                let id = self.fetch(prog)?;
                let native = natives.find(id).ok_or(BadNative(id))?;
                native(self, rt)?;
            }
            MLOAD8 => {
                let addr = self.pop()?;
                let byte = self.mem(addr, 1)?[0];
                self.push(byte as i32)?;
            }
            MSTORE8 => {
                let byte = self.pop()?;
                let addr = self.pop()?;
                self.mem(addr, 1)?[0] = byte as u8;
            }
            MLOAD32 => {
                let addr = self.pop()?;
                let b = self.mem(addr, 4)?;
                let word = i32::from_le_bytes([b[0], b[1], b[2], b[3]]);
                self.push(word)?;
            }
            MSTORE32 => {
                let word = self.pop()?;
                let addr = self.pop()?;
                self.mem(addr, 4)?.copy_from_slice(&word.to_le_bytes());
            }
            _ => return Err(BadOpcode(op)),
        }

        Ok(Step::Continue)
    }
}

impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}

/// Jump or call target as a word index, past-the-end targets fail on the next fetch.
fn target(to: i32) -> Result<usize, ErrorKind> {
    usize::try_from(to).map_err(|_| PcOutOfRange)
}
