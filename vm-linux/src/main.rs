mod runtime;

use std::thread;
use std::time::Duration;

use log::{error, info};
use vm_core::{Config, Context, Engine, Runtime, Status};

use crate::runtime::LinuxRuntime;

const INSTR_SLICE: u32 = 10_000;

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    let mut rt = LinuxRuntime;
    let engine = Engine::new(Config {
        instr_slice: INSTR_SLICE,
    });
    let mut ctx = Context::new(rt.allocate());

    loop {
        match engine.run(&mut ctx, &mut rt) {
            Ok(Status::Yielded) => {}
            Ok(Status::Waiting(ms)) => thread::sleep(Duration::from_millis(ms.into())),
            Ok(Status::Halted) => {
                info!("halt");
                break;
            }
            Err(e) => {
                error!("{e}");
                break;
            }
        }
    }
}
