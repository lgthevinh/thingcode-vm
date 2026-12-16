use crate::error::ErrorKind::{self, *};
use crate::op::*;
use crate::runtime::{Memory, NATIVE_ID_MAX, Runtime};
use crate::vm::Status;

pub struct Engine<'m> {
    pc: usize,
    sp: usize,
    call_sp: usize,
    stack: &'m mut [i32],
    call_stack: &'m mut [u32],
    mem: &'m mut [u8],
}

impl<'m> Engine<'m> {
    pub fn new(memory: Memory<'m>) -> Self {
        Self {
            pc: 0,
            sp: 0,
            call_sp: 0,
            stack: memory.stack,
            call_stack: memory.call_stack,
            mem: memory.mem,
        }
    }

    pub fn reset(&mut self) {
        self.pc = 0;
        self.sp = 0;
        self.call_sp = 0;
        self.mem.fill(0);
    }

    pub fn pc(&self) -> usize {
        self.pc
    }

    pub fn stack(&self) -> &[i32] {
        &self.stack[..self.sp]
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

    fn binary(&mut self, f: fn(i32, i32) -> Result<i32, ErrorKind>) -> Result<(), ErrorKind> {
        let b = self.pop()?;
        let a = self.pop()?;
        self.push(f(a, b)?)
    }

    pub fn step(&mut self, prog: &[u8], rt: &mut impl Runtime) -> Result<Option<Status>, ErrorKind> {
        let op = self.fetch(prog)?;
        log::debug!("pc {} op {} sp {}", self.pc - 1, op, self.sp);

        match op {
            HLT => return Ok(Some(Status::Halted)),
            PSH => {
                let val = self.fetch(prog)?;
                self.push(val)?;
            }
            ADD => self.binary(|a, b| Ok(a.wrapping_add(b)))?,
            SUB => self.binary(|a, b| Ok(a.wrapping_sub(b)))?,
            MUL => self.binary(|a, b| Ok(a.wrapping_mul(b)))?,
            DIV => self.binary(|a, b| if b == 0 { Err(DivByZero) } else { Ok(a.wrapping_div(b)) })?,
            MOD => self.binary(|a, b| if b == 0 { Err(DivByZero) } else { Ok(a.wrapping_rem(b)) })?,
            GT => self.binary(|a, b| Ok((a > b) as i32))?,
            GTE => self.binary(|a, b| Ok((a >= b) as i32))?,
            LT => self.binary(|a, b| Ok((a < b) as i32))?,
            LTE => self.binary(|a, b| Ok((a <= b) as i32))?,
            EQ => self.binary(|a, b| Ok((a == b) as i32))?,
            NEQ => self.binary(|a, b| Ok((a != b) as i32))?,
            JMP => self.pc = target(self.fetch(prog)?)?,
            JNZ => {
                let to = target(self.fetch(prog)?)?;
                if self.pop()? != 0 {
                    self.pc = to;
                }
            }
            CALL => {
                let to = target(self.fetch(prog)?)?;
                let ret = u32::try_from(self.pc).map_err(|_| PcOutOfRange)?;
                *self.call_stack.get_mut(self.call_sp).ok_or(CallOverflow)? = ret;
                self.call_sp += 1;
                self.pc = to;
            }
            RET => {
                self.call_sp = self.call_sp.checked_sub(1).ok_or(CallUnderflow)?;
                self.pc = self.call_stack[self.call_sp] as usize;
            }
            WAIT => return Ok(Some(Status::Waiting(self.pop()?.max(0) as u32))),
            INVOKE_STATIC => return Err(NotImplemented),
            INVOKE_NATIVE => {
                let id = self.fetch(prog)?;
                if !(0..=NATIVE_ID_MAX).contains(&id) {
                    return Err(BadNative(id));
                }
                rt.invoke(id, self)?;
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

        Ok(None)
    }
}

fn target(to: i32) -> Result<usize, ErrorKind> {
    usize::try_from(to).map_err(|_| PcOutOfRange)
}
