use vm_core::{Context, ErrorKind, Memory, Runtime};

pub struct LinuxRuntime;

const STACK_LEN: usize = 256;
const CALL_DEPTH: usize = 64;
const MEM_LEN: usize = 4096;

impl Runtime for LinuxRuntime {
    fn allocate(&mut self) -> Memory<'static> {
        Memory {
            stack: vec![0; STACK_LEN].leak(),
            call_stack: vec![0; CALL_DEPTH].leak(),
            mem: vec![0; MEM_LEN].leak(),
        }
    }

    fn invoke(&mut self, id: i32, _: &mut Context) -> Result<(), ErrorKind> {
        Err(ErrorKind::BadNative(id))
    }
}
