use std::thread;
use std::time::Duration;

use log::{error, info};
use vm_core::{Context, Engine, ErrorKind, Memory, Runtime, Status};

const STACK_LEN: usize = 256;
const CALL_DEPTH: usize = 64;
const MEM_LEN: usize = 4096;

struct Linux;

impl Runtime for Linux {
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

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    let mut rt = Linux;
    let mut ctx = Engine::context(&mut rt);

    loop {
        match Engine::run(&mut ctx, &mut rt) {
            Ok(Status::Waiting(ms)) => thread::sleep(Duration::from_millis(ms.into())),
            Ok(Status::Halted) => {
                info!("halt");
                break;
            }
            Err(e) => {
                error!("{:?} at pc {}", e.kind, e.pc);
                break;
            }
        }
    }
}
