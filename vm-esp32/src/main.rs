#![no_std]
#![no_main]
#![deny(
    clippy::mem_forget,
    reason = "mem::forget is generally not safe to do with esp_hal types, especially those \
    holding buffers for the duration of a data transfer."
)]
#![deny(clippy::large_stack_frames)]

mod act;
mod natives;

use embassy_executor::Spawner;
use embassy_time::Timer;
use esp_backtrace as _;
use esp_hal::clock::CpuClock;
use esp_hal::i2c::master::{Config, I2c};
use esp_hal::timer::timg::TimerGroup;
use log::{error, info};
use vm_core::op::*;
use vm_core::{Status, Vm, program};

use act::Act;
use natives::*;

esp_bootloader_esp_idf::esp_app_desc!();

#[allow(
    clippy::large_stack_frames,
    reason = "the VM instance is about 6.4 KB and lives in main"
)]
#[esp_rtos::main]
async fn main(_spawner: Spawner) -> ! {
    esp_println::logger::init_logger_from_env();

    let peripherals = esp_hal::init(esp_hal::Config::default().with_cpu_clock(CpuClock::max()));
    let timg0 = TimerGroup::new(peripherals.TIMG0);
    esp_rtos::start(timg0.timer0, peripherals.FROM_CPU_INTR0);

    // I2C0 at 100 kHz with internal pull-ups, the C3 has a single I2C port
    let i2c = I2c::new(peripherals.I2C0, Config::default())
        .expect("I2C config")
        .with_sda(peripherals.GPIO8)
        .with_scl(peripherals.GPIO9);
    let mut act = Act::new(i2c).expect("PCA9685 init");

    // beep and blink LED 1 three times, see docs/example_programs/prog2.md
    #[rustfmt::skip]
    let prog = program![
        PSH, 3,                        // 0:  count = 3
        GSTORE, 0,                     // 2:  global[0] = count
        PSH, 1,                        // 4:  loop: LED 1 on
        PSH, 100,
        INVOKE_NATIVE, LED,
        PSH, 50,                       // 10: buzzer on, 50% duty
        INVOKE_NATIVE, BUZZ,
        PSH, 200,                      // 14: wait 200 ms
        WAIT,
        PSH, 1,                        // 17: LED 1 off
        PSH, 0,
        INVOKE_NATIVE, LED,
        PSH, 0,                        // 23: buzzer off, outputs hold their last value after HLT
        INVOKE_NATIVE, BUZZ,
        PSH, 200,                      // 27: wait 200 ms
        WAIT,
        GLOAD, 0,                      // 30: count - 1
        PSH, 1,
        SUB,
        GSTORE, 0,
        GLOAD, 0,                      // 37: loop while count != 0
        JNZ, 4,
        HLT,                           // 41
    ];

    let mut vm = Vm::new(NATIVES);
    vm.load(prog).expect("program length");

    loop {
        match vm.run(&mut act) {
            Ok(Status::Waiting(ms)) => Timer::after_millis(ms.into()).await,
            Ok(Status::Halted) => {
                info!("halt, pc {}", vm.engine().pc() - 1);
                break;
            }
            Err(e) => {
                error!("{:?} at pc {}", e.kind, e.pc);
                break;
            }
        }
    }

    // nothing left to run, park the task
    loop {
        core::future::pending::<()>().await;
    }
}
