#![no_std]
#![no_main]
#![deny(
    clippy::mem_forget,
    reason = "mem::forget is generally not safe to do with esp_hal types, especially those \
    holding buffers for the duration of a data transfer."
)]
#![deny(clippy::large_stack_frames)]

mod program;
mod runtime;
mod thingbot;

use embassy_executor::Spawner;
use embassy_time::Timer;
use esp_backtrace as _;
use esp_hal::clock::CpuClock;
use esp_hal::timer::timg::TimerGroup;
use log::{error, info};
use vm_core::{Config, Engine, Runtime, Status};

use runtime::ThingbotRuntime;
use thingbot::Thingbot;

esp_bootloader_esp_idf::esp_app_desc!();

const INSTR_SLICE: u32 = 10_000;

#[allow(
    clippy::large_stack_frames,
    reason = "main holds the peripherals and the runtime for the whole program"
)]
#[esp_rtos::main]
async fn main(_spawner: Spawner) -> ! {
    esp_println::logger::init_logger_from_env();

    let peripherals = esp_hal::init(esp_hal::Config::default().with_cpu_clock(CpuClock::max()));
    let timg0 = TimerGroup::new(peripherals.TIMG0);
    esp_rtos::start(timg0.timer0, peripherals.FROM_CPU_INTR0);

    let board = Thingbot::new(peripherals.I2C0, peripherals.GPIO8, peripherals.GPIO9).expect("ThingBot init");
    let mut rt = ThingbotRuntime::new(board);

    let engine = Engine::new(Config {
        instr_slice: INSTR_SLICE,
    });
    match program::load(peripherals.FLASH, rt.allocate(), &rt) {
        Ok(mut ctx) => {
            info!("program loaded");
            loop {
                match engine.exec(&mut ctx, &mut rt) {
                    Ok(Status::Yielded) => embassy_futures::yield_now().await,
                    Ok(Status::Waiting(ms)) => Timer::after_millis(ms.into()).await,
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
        Err(e) => error!("no program: {e:?}"),
    }

    loop {
        core::future::pending::<()>().await;
    }
}
