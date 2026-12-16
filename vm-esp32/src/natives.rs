//! ThingBot natives, the `INVOKE_NATIVE` ids from `NATIVE_SPECIFIC_BASE`.

use log::error;
use vm_core::{Engine, ErrorKind, Natives};

use crate::act::{Act, ActError};

pub use ids::*;

#[allow(
    dead_code,
    reason = "every id is part of the runtime, the built-in program uses only some"
)]
mod ids {
    use vm_core::NATIVE_SPECIFIC_BASE;

    pub const MOTOR: i32 = NATIVE_SPECIFIC_BASE;
    pub const SERVO: i32 = NATIVE_SPECIFIC_BASE + 1;
    pub const SPIN: i32 = NATIVE_SPECIFIC_BASE + 2;
    pub const BUZZ: i32 = NATIVE_SPECIFIC_BASE + 3;
    pub const LED: i32 = NATIVE_SPECIFIC_BASE + 4;
}

/// No common natives yet; `specific` is indexed by id - `NATIVE_SPECIFIC_BASE`.
pub const NATIVES: Natives<Act> = Natives {
    common: &[],
    specific: &[motor, servo, spin, buzz, led],
};

fn check(res: Result<(), ActError>) -> Result<(), ErrorKind> {
    res.map_err(|e| {
        error!("act failed: {e:?}");
        ErrorKind::NativeFailed
    })
}

/// `( id speed -- )`
fn motor(e: &mut Engine, act: &mut Act) -> Result<(), ErrorKind> {
    let speed = e.pop()?;
    let id = e.pop()?;
    check(act.set_motor_speed(id, speed))
}

/// `( id angle -- )`
fn servo(e: &mut Engine, act: &mut Act) -> Result<(), ErrorKind> {
    let angle = e.pop()?;
    let id = e.pop()?;
    check(act.set_servo_angle(id, angle))
}

/// `( id speed -- )`
fn spin(e: &mut Engine, act: &mut Act) -> Result<(), ErrorKind> {
    let speed = e.pop()?;
    let id = e.pop()?;
    check(act.set_servo_speed(id, speed))
}

/// `( duty -- )`
fn buzz(e: &mut Engine, act: &mut Act) -> Result<(), ErrorKind> {
    let duty = e.pop()?;
    check(act.set_buzzer(duty))
}

/// `( id brightness -- )`
fn led(e: &mut Engine, act: &mut Act) -> Result<(), ErrorKind> {
    let brightness = e.pop()?;
    let id = e.pop()?;
    check(act.set_led(id, brightness))
}
