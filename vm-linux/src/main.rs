mod runtime;

use std::thread;
use std::time::Duration;

use log::{error, info};
use vm_core::{Context, Engine, Runtime, Status};

use crate::runtime::LinuxRuntime;

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    let mut rt = LinuxRuntime;
    let mut ctx = Context::new(rt.allocate());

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
