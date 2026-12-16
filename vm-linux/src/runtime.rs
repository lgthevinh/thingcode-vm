use vm_core::{Context, ERR_AGAIN, Engine, ErrorKind, Memory, PRINT_INT, PRINT_STR, READ_STR, Runtime, TARGET_LINUX};

pub struct LinuxRuntime;

const STACK_LEN: usize = 256;
const CALL_DEPTH: usize = 64;
const MEM_LEN: usize = 4096;

impl Runtime for LinuxRuntime {
    const TARGET: u16 = TARGET_LINUX;

    fn allocate(&mut self) -> Memory<'static> {
        Memory {
            stack: vec![0; STACK_LEN].leak(),
            call_stack: vec![0; CALL_DEPTH].leak(),
            mem: vec![0; MEM_LEN].leak(),
        }
    }

    fn invoke(&mut self, id: i32, ctx: &mut Context) -> Result<(), ErrorKind> {
        match id {
            PRINT_INT => println!("{}", Engine::pop(ctx)?),
            PRINT_STR => {
                let len = Engine::pop(ctx)?;
                let ptr = Engine::pop(ctx)?;
                println!("{}", String::from_utf8_lossy(Engine::mem(ctx, ptr, len)?));
            }
            // No input source yet, so a line is never waiting
            READ_STR => {
                let len = Engine::pop(ctx)?;
                let ptr = Engine::pop(ctx)?;
                Engine::mem(ctx, ptr, len)?;
                Engine::push(ctx, ERR_AGAIN)?;
            }
            _ => return Err(ErrorKind::BadNative(id)),
        }
        Ok(())
    }
}
