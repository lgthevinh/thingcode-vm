use std::thread;
use std::time::Duration;

use log::{error, info};
use vm_core::op::*;
use vm_core::{Natives, Status, Vm, program};

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    // multiply x = 10 by 5 until it is over 1000, see docs/example_programs/prog1.md
    #[rustfmt::skip]
    let prog = program![
        PSH, 10,    // 0:  x = 10
        GSTORE, 0,  // 2:  global[0] = x
        GLOAD, 0,   // 4:  loop: copy x to the stack
        PSH, 1000,
        GT,         // 8:  x > 1000
        JNZ, 20,    // 9:  done, jump to halt
        GLOAD, 0,   // 11: x * 5
        PSH, 5,
        MUL,
        GSTORE, 0,  // 16: global[0] = x
        JMP, 4,     // 18: loop
        HLT,        // 20
    ];

    // no common natives yet, and generic Linux has no board so no specific ones
    let mut vm = Vm::new(Natives {
        common: &[],
        specific: &[],
    });
    if let Err(e) = vm.load(prog) {
        error!("load failed: {e:?}");
        return;
    }

    loop {
        match vm.run(&mut ()) {
            Ok(Status::Waiting(ms)) => thread::sleep(Duration::from_millis(ms.into())),
            Ok(Status::Halted) => {
                info!(
                    "halt, pc {}, global[0] = {}",
                    vm.engine().pc() - 1,
                    vm.engine().globals()[0]
                );
                break;
            }
            Err(e) => {
                error!("{:?} at pc {}", e.kind, e.pc);
                break;
            }
        }
    }
}
