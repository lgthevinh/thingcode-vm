use log::error;
use static_cell::ConstStaticCell;
use vm_core::{Context, Engine, ErrorKind, Memory, NATIVE_SPECIFIC_BASE, Runtime};

use crate::act::{Act, ActError};

pub const MOTOR: i32 = NATIVE_SPECIFIC_BASE;
pub const SERVO: i32 = NATIVE_SPECIFIC_BASE + 1;
pub const SPIN: i32 = NATIVE_SPECIFIC_BASE + 2;
pub const BUZZ: i32 = NATIVE_SPECIFIC_BASE + 3;
pub const LED: i32 = NATIVE_SPECIFIC_BASE + 4;

const STACK_LEN: usize = 256;
const CALL_DEPTH: usize = 64;
const MEM_LEN: usize = 4096;

static STACK: ConstStaticCell<[i32; STACK_LEN]> = ConstStaticCell::new([0; STACK_LEN]);
static CALL_STACK: ConstStaticCell<[u32; CALL_DEPTH]> = ConstStaticCell::new([0; CALL_DEPTH]);
static MEM: ConstStaticCell<[u8; MEM_LEN]> = ConstStaticCell::new([0; MEM_LEN]);

impl Runtime for Act {
    fn allocate(&mut self) -> Memory<'static> {
        Memory {
            stack: STACK.take(),
            call_stack: CALL_STACK.take(),
            mem: MEM.take(),
        }
    }

    fn invoke(&mut self, id: i32, ctx: &mut Context) -> Result<(), ErrorKind> {
        match id {
            MOTOR => motor(ctx, self),
            SERVO => servo(ctx, self),
            SPIN => spin(ctx, self),
            BUZZ => buzz(ctx, self),
            LED => led(ctx, self),
            _ => Err(ErrorKind::BadNative(id)),
        }
    }
}

fn check(res: Result<(), ActError>) -> Result<(), ErrorKind> {
    res.map_err(|e| {
        error!("act failed: {e:?}");
        ErrorKind::NativeFailed
    })
}

fn motor(ctx: &mut Context, act: &mut Act) -> Result<(), ErrorKind> {
    let speed = Engine::pop(ctx)?;
    let id = Engine::pop(ctx)?;
    check(act.set_motor_speed(id, speed))
}

fn servo(ctx: &mut Context, act: &mut Act) -> Result<(), ErrorKind> {
    let angle = Engine::pop(ctx)?;
    let id = Engine::pop(ctx)?;
    check(act.set_servo_angle(id, angle))
}

fn spin(ctx: &mut Context, act: &mut Act) -> Result<(), ErrorKind> {
    let speed = Engine::pop(ctx)?;
    let id = Engine::pop(ctx)?;
    check(act.set_servo_speed(id, speed))
}

fn buzz(ctx: &mut Context, act: &mut Act) -> Result<(), ErrorKind> {
    let duty = Engine::pop(ctx)?;
    check(act.set_buzzer(duty))
}

fn led(ctx: &mut Context, act: &mut Act) -> Result<(), ErrorKind> {
    let brightness = Engine::pop(ctx)?;
    let id = Engine::pop(ctx)?;
    check(act.set_led(id, brightness))
}
