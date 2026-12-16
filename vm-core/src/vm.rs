use crate::engine::Engine;
use crate::error::{Error, ErrorKind};
use crate::runtime::Runtime;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Halted,
    Waiting(u32),
}

pub struct Vm<'p> {
    prog: &'p [u8],
    engine: Engine<'static>,
    halted: bool,
}

impl<'p> Vm<'p> {
    pub fn new(rt: &mut impl Runtime) -> Self {
        Self {
            prog: &[],
            engine: Engine::new(rt.allocate()),
            halted: true,
        }
    }

    pub fn load(&mut self, prog: &'p [u8]) -> Result<(), ErrorKind> {
        if !prog.len().is_multiple_of(4) {
            return Err(ErrorKind::BadProgram);
        }

        self.prog = prog;
        self.engine.reset();
        self.halted = false;
        Ok(())
    }

    pub fn run(&mut self, rt: &mut impl Runtime) -> Result<Status, Error> {
        while !self.halted {
            let pc = self.engine.pc();
            match self.engine.step(self.prog, rt) {
                Ok(None) => {}
                Ok(Some(Status::Halted)) => self.halted = true,
                Ok(Some(waiting)) => return Ok(waiting),
                Err(kind) => {
                    self.halted = true;
                    return Err(Error { pc, kind });
                }
            }
        }

        Ok(Status::Halted)
    }

    pub fn engine(&self) -> &Engine<'static> {
        &self.engine
    }
}
