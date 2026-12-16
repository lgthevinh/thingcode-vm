mod config;
mod error;

pub use config::Config;
pub use error::{Error, ErrorKind};

use crate::op::*;
use crate::program::{Context, Image, ImageError};
use crate::runtime::{NATIVE_ID_MAX, Runtime, TARGET_ANY};
use ErrorKind::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Halted,
    Waiting(u32),
    Yielded,
}

pub struct Engine {
    config: Config,
}

impl Engine {
    pub fn new(config: Config) -> Self {
        Self { config }
    }

    pub fn load<'p, R: Runtime>(ctx: &mut Context<'p>, _rt: &R, image: &Image<'p>) -> Result<(), ImageError> {
        if image.target != TARGET_ANY && image.target != R::TARGET {
            return Err(ImageError::WrongTarget(image.target));
        }
        let have = ctx.memory.mem.len();
        if image.mem_len as usize > have {
            return Err(ImageError::MemTooSmall {
                need: image.mem_len,
                have,
            });
        }

        ctx.prog = image.code;
        ctx.pc = 0;
        ctx.sp = 0;
        ctx.call_sp = 0;
        ctx.memory.mem.fill(0);
        // parse keeps data within mem_len, which fits in mem
        ctx.memory.mem[..image.data.len()].copy_from_slice(image.data);
        ctx.halted = false;
        Ok(())
    }

    pub fn run(&self, ctx: &mut Context, rt: &mut impl Runtime) -> Result<Status, Error> {
        for _ in 0..self.config.instr_slice {
            if ctx.halted {
                break;
            }
            let pc = ctx.pc;
            match Self::step(ctx, rt) {
                Ok(None) => {}
                Ok(Some(Status::Halted)) => ctx.halted = true,
                Ok(Some(status)) => return Ok(status),
                Err(kind) => {
                    ctx.halted = true;
                    return Err(Error { pc, kind });
                }
            }
        }

        Ok(if ctx.halted { Status::Halted } else { Status::Yielded })
    }

    pub fn push(ctx: &mut Context, val: i32) -> Result<(), ErrorKind> {
        *ctx.memory.stack.get_mut(ctx.sp).ok_or(StackOverflow)? = val;
        ctx.sp += 1;
        Ok(())
    }

    pub fn pop(ctx: &mut Context) -> Result<i32, ErrorKind> {
        ctx.sp = ctx.sp.checked_sub(1).ok_or(StackUnderflow)?;
        Ok(ctx.memory.stack[ctx.sp])
    }

    pub fn mem<'c>(ctx: &'c mut Context, ptr: i32, len: i32) -> Result<&'c mut [u8], ErrorKind> {
        usize::try_from(ptr)
            .ok()
            .zip(usize::try_from(len).ok())
            .and_then(|(p, n)| ctx.memory.mem.get_mut(p..p.checked_add(n)?))
            .ok_or(BadMem { ptr, len })
    }

    fn fetch(ctx: &mut Context) -> Result<i32, ErrorKind> {
        let word = ctx
            .pc
            .checked_mul(4)
            .and_then(|at| ctx.prog.get(at..)?.first_chunk::<4>())
            .ok_or(PcOutOfRange)?;
        ctx.pc += 1;
        Ok(i32::from_le_bytes(*word))
    }

    fn binary(ctx: &mut Context, f: fn(i32, i32) -> Result<i32, ErrorKind>) -> Result<(), ErrorKind> {
        let b = Self::pop(ctx)?;
        let a = Self::pop(ctx)?;
        Self::push(ctx, f(a, b)?)
    }

    fn step(ctx: &mut Context, rt: &mut impl Runtime) -> Result<Option<Status>, ErrorKind> {
        let op = Self::fetch(ctx)?;
        log::debug!("pc {} op {} sp {}", ctx.pc - 1, op, ctx.sp);

        match op {
            HLT => return Ok(Some(Status::Halted)),
            PSH => {
                let val = Self::fetch(ctx)?;
                Self::push(ctx, val)?;
            }
            ADD => Self::binary(ctx, |a, b| Ok(a.wrapping_add(b)))?,
            SUB => Self::binary(ctx, |a, b| Ok(a.wrapping_sub(b)))?,
            MUL => Self::binary(ctx, |a, b| Ok(a.wrapping_mul(b)))?,
            DIV => Self::binary(ctx, |a, b| if b == 0 { Err(DivByZero) } else { Ok(a.wrapping_div(b)) })?,
            MOD => Self::binary(ctx, |a, b| if b == 0 { Err(DivByZero) } else { Ok(a.wrapping_rem(b)) })?,
            GT => Self::binary(ctx, |a, b| Ok((a > b) as i32))?,
            GTE => Self::binary(ctx, |a, b| Ok((a >= b) as i32))?,
            LT => Self::binary(ctx, |a, b| Ok((a < b) as i32))?,
            LTE => Self::binary(ctx, |a, b| Ok((a <= b) as i32))?,
            EQ => Self::binary(ctx, |a, b| Ok((a == b) as i32))?,
            NEQ => Self::binary(ctx, |a, b| Ok((a != b) as i32))?,
            JMP => ctx.pc = target(Self::fetch(ctx)?)?,
            JNZ => {
                let to = target(Self::fetch(ctx)?)?;
                if Self::pop(ctx)? != 0 {
                    ctx.pc = to;
                }
            }
            CALL => {
                let to = target(Self::fetch(ctx)?)?;
                let ret = u32::try_from(ctx.pc).map_err(|_| PcOutOfRange)?;
                *ctx.memory.call_stack.get_mut(ctx.call_sp).ok_or(CallOverflow)? = ret;
                ctx.call_sp += 1;
                ctx.pc = to;
            }
            RET => {
                ctx.call_sp = ctx.call_sp.checked_sub(1).ok_or(CallUnderflow)?;
                ctx.pc = ctx.memory.call_stack[ctx.call_sp] as usize;
            }
            WAIT => return Ok(Some(Status::Waiting(Self::pop(ctx)?.max(0) as u32))),
            INVOKE_STATIC => return Err(NotImplemented),
            INVOKE_NATIVE => {
                let id = Self::fetch(ctx)?;
                if !(0..=NATIVE_ID_MAX).contains(&id) {
                    return Err(BadNative(id));
                }
                rt.invoke(id, ctx)?;
            }
            MLOAD8 => {
                let addr = Self::pop(ctx)?;
                let byte = Self::mem(ctx, addr, 1)?[0];
                Self::push(ctx, byte as i32)?;
            }
            MSTORE8 => {
                let byte = Self::pop(ctx)?;
                let addr = Self::pop(ctx)?;
                Self::mem(ctx, addr, 1)?[0] = byte as u8;
            }
            MLOAD32 => {
                let addr = Self::pop(ctx)?;
                let b = Self::mem(ctx, addr, 4)?;
                let word = i32::from_le_bytes([b[0], b[1], b[2], b[3]]);
                Self::push(ctx, word)?;
            }
            MSTORE32 => {
                let word = Self::pop(ctx)?;
                let addr = Self::pop(ctx)?;
                Self::mem(ctx, addr, 4)?.copy_from_slice(&word.to_le_bytes());
            }
            _ => return Err(BadOpcode(op)),
        }

        Ok(None)
    }
}

fn target(to: i32) -> Result<usize, ErrorKind> {
    usize::try_from(to).map_err(|_| PcOutOfRange)
}
