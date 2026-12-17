mod runtime;

use std::process::ExitCode;
use std::time::Duration;
use std::{env, fs, thread};

use log::{error, info};
use vm_core::{Config, Context, Engine, Image, Runtime, Status};

use crate::runtime::LinuxRuntime;

const INSTR_SLICE: u32 = 10_000;

fn main() -> ExitCode {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    let Some(path) = env::args().nth(1) else {
        error!("usage: vm-linux <program.tcb>");
        return ExitCode::FAILURE;
    };
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(e) => {
            error!("{path}: {e}");
            return ExitCode::FAILURE;
        }
    };

    let mut rt = LinuxRuntime;
    let engine = Engine::new(Config {
        instr_slice: INSTR_SLICE,
    });
    let memory = rt.allocate();
    let mut ctx = match Image::parse(&bytes).and_then(|image| Context::new(memory, &rt, &image)) {
        Ok(ctx) => ctx,
        Err(e) => {
            error!("{path}: {e}");
            return ExitCode::FAILURE;
        }
    };

    loop {
        match engine.exec(&mut ctx, &mut rt) {
            Ok(Status::Yielded) => {}
            Ok(Status::Waiting(ms)) => thread::sleep(Duration::from_millis(ms.into())),
            Ok(Status::Halted) => {
                info!("halt");
                return ExitCode::SUCCESS;
            }
            Err(e) => {
                error!("{e}");
                return ExitCode::FAILURE;
            }
        }
    }
}
