use crate::engine::{Engine, Step};
use crate::error::{Error, ErrorKind};
use crate::native::Natives;

/// How `Vm::run` stopped without a fault.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// Stopped by `HLT`, or nothing loaded.
    Halted,
    /// Paused by `WAIT` for the given ms, the next `run` resumes.
    Waiting(u32),
}

/// One loaded program running on its own engine against a borrowed runtime.
pub struct Vm<'p, R: 'static> {
    prog: &'p [u8],
    natives: Natives<R>,
    engine: Engine,
    halted: bool,
}

impl<'p, R> Vm<'p, R> {
    pub const fn new(natives: Natives<R>) -> Self {
        Self {
            prog: &[],
            natives,
            engine: Engine::new(),
            halted: true,
        }
    }

    /// Loads a program of little-endian `i32` words and clears the engine.
    pub fn load(&mut self, prog: &'p [u8]) -> Result<(), ErrorKind> {
        if !prog.len().is_multiple_of(4) {
            return Err(ErrorKind::BadProgram);
        }

        self.prog = prog;
        self.engine.reset();
        self.halted = false;
        Ok(())
    }

    /// Runs until the program halts, waits or faults. A fault also halts it.
    pub fn run(&mut self, rt: &mut R) -> Result<Status, Error> {
        while !self.halted {
            let pc = self.engine.pc();
            match self.engine.step(self.prog, &self.natives, rt) {
                Ok(Step::Continue) => {}
                Ok(Step::Wait(ms)) => return Ok(Status::Waiting(ms)),
                Ok(Step::Halt) => self.halted = true,
                Err(kind) => {
                    self.halted = true;
                    return Err(Error { pc, kind });
                }
            }
        }

        Ok(Status::Halted)
    }

    pub fn engine(&self) -> &Engine {
        &self.engine
    }
}
