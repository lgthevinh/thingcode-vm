use log::{error, info};
use static_cell::ConstStaticCell;
use vm_core::{
    Context, ERR_AGAIN, Engine, ErrorKind, Memory, NATIVE_SPECIFIC_BASE, PRINT_INT, PRINT_STR, READ_STR, Runtime,
    TARGET_THINGBOT,
};

use crate::thingbot::{Actuator, ActuatorError, Thingbot};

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

pub struct ThingbotRuntime {
    board: Thingbot,
}

impl ThingbotRuntime {
    pub fn new(board: Thingbot) -> Self {
        Self { board }
    }
}

impl Runtime for ThingbotRuntime {
    const TARGET: u16 = TARGET_THINGBOT;

    fn allocate(&mut self) -> Memory<'static> {
        Memory {
            stack: STACK.take(),
            call_stack: CALL_STACK.take(),
            mem: MEM.take(),
        }
    }

    fn invoke(&mut self, id: i32, ctx: &mut Context) -> Result<(), ErrorKind> {
        match id {
            PRINT_INT => print_int(ctx),
            PRINT_STR => print_str(ctx),
            READ_STR => read_str(ctx),
            MOTOR => motor(ctx, &mut self.board.actuator),
            SERVO => servo(ctx, &mut self.board.actuator),
            SPIN => spin(ctx, &mut self.board.actuator),
            BUZZ => buzz(ctx, &mut self.board.actuator),
            LED => led(ctx, &mut self.board.actuator),
            _ => Err(ErrorKind::BadNative(id)),
        }
    }
}

fn print_int(ctx: &mut Context) -> Result<(), ErrorKind> {
    info!("{}", Engine::pop(ctx)?);
    Ok(())
}

fn print_str(ctx: &mut Context) -> Result<(), ErrorKind> {
    let len = Engine::pop(ctx)?;
    let ptr = Engine::pop(ctx)?;
    let bytes = Engine::mem(ctx, ptr, len)?;
    match core::str::from_utf8(bytes) {
        Ok(line) => info!("{line}"),
        Err(_) => info!("{bytes:?}"),
    }
    Ok(())
}

// No input source on ThingBot yet, so a line is never waiting
fn read_str(ctx: &mut Context) -> Result<(), ErrorKind> {
    let len = Engine::pop(ctx)?;
    let ptr = Engine::pop(ctx)?;
    Engine::mem(ctx, ptr, len)?;
    Engine::push(ctx, ERR_AGAIN)
}

fn check(res: Result<(), ActuatorError>) -> Result<(), ErrorKind> {
    res.map_err(|e| {
        error!("actuator failed: {e:?}");
        ErrorKind::NativeFailed
    })
}

fn motor(ctx: &mut Context, actuator: &mut Actuator) -> Result<(), ErrorKind> {
    let speed = Engine::pop(ctx)?;
    let id = Engine::pop(ctx)?;
    check(actuator.set_motor_speed(id, speed))
}

fn servo(ctx: &mut Context, actuator: &mut Actuator) -> Result<(), ErrorKind> {
    let angle = Engine::pop(ctx)?;
    let id = Engine::pop(ctx)?;
    check(actuator.set_servo_angle(id, angle))
}

fn spin(ctx: &mut Context, actuator: &mut Actuator) -> Result<(), ErrorKind> {
    let speed = Engine::pop(ctx)?;
    let id = Engine::pop(ctx)?;
    check(actuator.set_servo_speed(id, speed))
}

fn buzz(ctx: &mut Context, actuator: &mut Actuator) -> Result<(), ErrorKind> {
    let duty = Engine::pop(ctx)?;
    check(actuator.set_buzzer(duty))
}

fn led(ctx: &mut Context, actuator: &mut Actuator) -> Result<(), ErrorKind> {
    let brightness = Engine::pop(ctx)?;
    let id = Engine::pop(ctx)?;
    check(actuator.set_led(id, brightness))
}
