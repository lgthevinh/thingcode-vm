mod config;
mod error;

pub use config::Config;
pub use error::{EngineError, Fault};

use crate::op::*;
use crate::program::Context;
use crate::runtime::{NATIVE_ID_MAX, Runtime};
use Fault::*;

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

    pub fn exec(&self, ctx: &mut Context, rt: &mut impl Runtime) -> Result<Status, EngineError> {
        for _ in 0..self.config.instr_slice {
            if ctx.halted {
                break;
            }
            let pc = ctx.pc;
            match Self::step(ctx, rt) {
                Ok(None) => {}
                Ok(Some(Status::Halted)) => ctx.halted = true,
                Ok(Some(status)) => return Ok(status),
                Err(fault) => {
                    ctx.halted = true;
                    return Err(EngineError { pc, fault });
                }
            }
        }

        Ok(if ctx.halted { Status::Halted } else { Status::Yielded })
    }

    fn fetch(ctx: &mut Context) -> Result<i32, Fault> {
        let word = ctx
            .pc
            .checked_mul(4)
            .and_then(|at| ctx.prog.get(at..)?.first_chunk::<4>())
            .ok_or(PcOutOfRange)?;
        ctx.pc += 1;
        Ok(i32::from_le_bytes(*word))
    }

    fn binary(ctx: &mut Context, f: fn(i32, i32) -> Result<i32, Fault>) -> Result<(), Fault> {
        let b = ctx.pop()?;
        let a = ctx.pop()?;
        ctx.push(f(a, b)?)
    }

    fn step(ctx: &mut Context, rt: &mut impl Runtime) -> Result<Option<Status>, Fault> {
        let op = Self::fetch(ctx)?;
        log::debug!("pc {} op {} sp {}", ctx.pc - 1, op, ctx.sp);

        match op {
            HLT => return Ok(Some(Status::Halted)),
            PSH => {
                let val = Self::fetch(ctx)?;
                ctx.push(val)?;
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
                if ctx.pop()? != 0 {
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
            WAIT => return Ok(Some(Status::Waiting(ctx.pop()?.max(0) as u32))),
            INVOKE_STATIC => return Err(NotImplemented),
            INVOKE_NATIVE => {
                let id = Self::fetch(ctx)?;
                if !(0..=NATIVE_ID_MAX).contains(&id) {
                    return Err(BadNative(id));
                }
                rt.invoke(id, ctx)?;
            }
            MLOAD8 => {
                let addr = ctx.pop()?;
                let byte = ctx.mem(addr, 1)?[0];
                ctx.push(byte as i32)?;
            }
            MSTORE8 => {
                let byte = ctx.pop()?;
                let addr = ctx.pop()?;
                ctx.mem(addr, 1)?[0] = byte as u8;
            }
            MLOAD32 => {
                let addr = ctx.pop()?;
                let b = ctx.mem(addr, 4)?;
                let word = i32::from_le_bytes([b[0], b[1], b[2], b[3]]);
                ctx.push(word)?;
            }
            MSTORE32 => {
                let word = ctx.pop()?;
                let addr = ctx.pop()?;
                ctx.mem(addr, 4)?.copy_from_slice(&word.to_le_bytes());
            }
            _ => return Err(BadOpcode(op)),
        }

        Ok(None)
    }
}

fn target(to: i32) -> Result<usize, Fault> {
    usize::try_from(to).map_err(|_| PcOutOfRange)
}
