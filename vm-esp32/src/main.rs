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
use vm_core::{Engine, Status};

use act::Act;

esp_bootloader_esp_idf::esp_app_desc!();

#[allow(
    clippy::large_stack_frames,
    reason = "main holds the peripherals, I2C driver and runtime for the whole program"
)]
#[esp_rtos::main]
async fn main(_spawner: Spawner) -> ! {
    esp_println::logger::init_logger_from_env();

    let peripherals = esp_hal::init(esp_hal::Config::default().with_cpu_clock(CpuClock::max()));
    let timg0 = TimerGroup::new(peripherals.TIMG0);
    esp_rtos::start(timg0.timer0, peripherals.FROM_CPU_INTR0);

    let i2c = I2c::new(peripherals.I2C0, Config::default())
        .expect("I2C config")
        .with_sda(peripherals.GPIO8)
        .with_scl(peripherals.GPIO9);
    let mut act = Act::new(i2c).expect("PCA9685 init");

    let mut ctx = Engine::context(&mut act);

    loop {
        match Engine::run(&mut ctx, &mut act) {
            Ok(Status::Waiting(ms)) => Timer::after_millis(ms.into()).await,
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

    loop {
        core::future::pending::<()>().await;
    }
}
