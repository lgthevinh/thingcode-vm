use vm_core::{Context, ERR_AGAIN, Fault, Memory, PRINT_INT, PRINT_STR, READ_STR, Runtime, TARGET_LINUX};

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

    fn invoke(&mut self, id: i32, ctx: &mut Context) -> Result<(), Fault> {
        match id {
            PRINT_INT => println!("{}", ctx.pop()?),
            PRINT_STR => {
                let len = ctx.pop()?;
                let ptr = ctx.pop()?;
                println!("{}", String::from_utf8_lossy(ctx.mem(ptr, len)?));
            }
            READ_STR => {
                let len = ctx.pop()?;
                let ptr = ctx.pop()?;
                ctx.mem(ptr, len)?;
                ctx.push(ERR_AGAIN)?;
            }
            _ => return Err(Fault::BadNative(id)),
        }
        Ok(())
    }
}
