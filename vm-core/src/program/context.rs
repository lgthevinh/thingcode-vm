use super::error::ImageError;
use super::image::Image;
use crate::engine::Fault;
use crate::runtime::{Memory, Runtime, TARGET_ANY};

pub struct Context<'p> {
    pub prog: &'p [u8],
    pub pc: usize,
    pub sp: usize,
    pub call_sp: usize,
    pub memory: Memory<'p>,
    pub halted: bool,
}

impl<'p> Context<'p> {
    pub fn new<R: Runtime>(memory: Memory<'p>, _rt: &R, image: &Image<'p>) -> Result<Self, ImageError> {
        if image.target != TARGET_ANY && image.target != R::TARGET {
            return Err(ImageError::WrongTarget(image.target));
        }
        let have = memory.mem.len();
        if image.mem_len as usize > have {
            return Err(ImageError::MemTooSmall {
                need: image.mem_len,
                have,
            });
        }

        memory.mem.fill(0);
        memory.mem[..image.data.len()].copy_from_slice(image.data);
        Ok(Self {
            prog: image.code,
            pc: 0,
            sp: 0,
            call_sp: 0,
            memory,
            halted: false,
        })
    }

    pub fn push(&mut self, val: i32) -> Result<(), Fault> {
        *self.memory.stack.get_mut(self.sp).ok_or(Fault::StackOverflow)? = val;
        self.sp += 1;
        Ok(())
    }

    pub fn pop(&mut self) -> Result<i32, Fault> {
        self.sp = self.sp.checked_sub(1).ok_or(Fault::StackUnderflow)?;
        Ok(self.memory.stack[self.sp])
    }

    pub fn mem(&mut self, ptr: i32, len: i32) -> Result<&mut [u8], Fault> {
        usize::try_from(ptr)
            .ok()
            .zip(usize::try_from(len).ok())
            .and_then(|(p, n)| self.memory.mem.get_mut(p..p.checked_add(n)?))
            .ok_or(Fault::BadMem { ptr, len })
    }
}
