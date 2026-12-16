mod actuator;

pub use actuator::{Actuator, ActuatorError};

use esp_hal::i2c::master::{Config, I2c};
use esp_hal::peripherals::{GPIO8, GPIO9, I2C0};

pub struct Thingbot {
    pub actuator: Actuator,
}

impl Thingbot {
    pub fn new(i2c: I2C0<'static>, sda: GPIO8<'static>, scl: GPIO9<'static>) -> Result<Self, ActuatorError> {
        let i2c = I2c::new(i2c, Config::default())
            .expect("I2C config")
            .with_sda(sda)
            .with_scl(scl);
        Ok(Self {
            actuator: Actuator::new(i2c)?,
        })
    }
}
