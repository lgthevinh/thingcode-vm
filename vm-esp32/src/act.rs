//! ThingBot actuators on the PCA9685: DC motors, servos, buzzer and LEDs.
//!
//! Device ids are 1-based and match the board labels (M1, SERVO_1, LED_1). Values outside their range are clamped.

use esp_hal::Blocking;
use esp_hal::i2c::master::{self, I2c};
use pwm_pca9685::{Address, Channel, Channel::*, Pca9685};

// PCA9685 channels indexed by id - 1, motors use an A/B pair
const MOTOR_CH: [[Channel; 2]; 4] = [[C2, C3], [C4, C5], [C6, C7], [C1, C0]];
const SERVO_CH: [Channel; 5] = [C12, C11, C10, C9, C8];
const LED_CH: [Channel; 2] = [C15, C13];
const BUZZER_CH: Channel = C14;

// one prescaler for all channels, 50 Hz is what servos need: 25 MHz / 4096 / 50 - 1
const PRESCALE: u8 = 121;
const PWM_PERIOD_US: i32 = 1_000_000 / 50;
const PWM_TICKS: i32 = 4096;
const PWM_MAX: i32 = PWM_TICKS - 1;

// 180 servo: 0..180 degrees maps to SERVO_MIN_US..SERVO_MAX_US
const SERVO_MIN_US: i32 = 500;
const SERVO_MAX_US: i32 = 2500;

// 360 servo: -100..100 maps to SPIN_STOP_US -/+ SPIN_RANGE_US, trim SPIN_STOP_US if it creeps at 0
const SPIN_STOP_US: i32 = 1500;
const SPIN_RANGE_US: i32 = 500;

#[derive(Debug)]
#[allow(dead_code, reason = "fields are read through Debug when a native logs the error")]
pub enum ActError {
    BadId(i32),
    Pca(pwm_pca9685::Error<master::Error>),
}

impl From<pwm_pca9685::Error<master::Error>> for ActError {
    fn from(e: pwm_pca9685::Error<master::Error>) -> Self {
        Self::Pca(e)
    }
}

/// PCA9685 actuator board, the ThingBot runtime that natives act on.
pub struct Act {
    pca: Pca9685<I2c<'static, Blocking>>,
}

impl Act {
    pub fn new(i2c: I2c<'static, Blocking>) -> Result<Self, ActError> {
        let mut pca = Pca9685::new(i2c, Address::default())?;
        // the PCA9685 keeps its state across ESP32 resets, so put it to sleep explicitly:
        // the driver assumes power-on state and the prescaler only accepts writes while asleep
        pca.disable()?;
        pca.set_prescale(PRESCALE)?;
        pca.enable()?;
        Ok(Self { pca })
    }

    pub fn set_motor_speed(&mut self, id: i32, speed: i32) -> Result<(), ActError> {
        let [a, b] = *device(&MOTOR_CH, id)?;

        // drive A for forward, B for reverse, both low at 0 to coast
        let speed = speed.clamp(-100, 100);
        let duty = percent_to_ticks(speed.abs());
        self.set_pwm(a, if speed > 0 { duty } else { 0 })?;
        self.set_pwm(b, if speed < 0 { duty } else { 0 })
    }

    pub fn set_servo_angle(&mut self, id: i32, angle: i32) -> Result<(), ActError> {
        let ch = *device(&SERVO_CH, id)?;
        let angle = angle.clamp(0, 180);
        self.set_pwm(
            ch,
            us_to_ticks(SERVO_MIN_US + angle * (SERVO_MAX_US - SERVO_MIN_US) / 180),
        )
    }

    pub fn set_servo_speed(&mut self, id: i32, speed: i32) -> Result<(), ActError> {
        let ch = *device(&SERVO_CH, id)?;
        let speed = speed.clamp(-100, 100);
        self.set_pwm(ch, us_to_ticks(SPIN_STOP_US + speed * SPIN_RANGE_US / 100))
    }

    pub fn set_buzzer(&mut self, duty: i32) -> Result<(), ActError> {
        self.set_pwm(BUZZER_CH, percent_to_ticks(duty.clamp(0, 100)))
    }

    pub fn set_led(&mut self, id: i32, brightness: i32) -> Result<(), ActError> {
        let ch = *device(&LED_CH, id)?;
        self.set_pwm(ch, percent_to_ticks(brightness.clamp(0, 100)))
    }

    /// Sets the duty in ticks, the pulse starts at tick 0.
    fn set_pwm(&mut self, ch: Channel, ticks: u16) -> Result<(), ActError> {
        Ok(self.pca.set_channel_on_off(ch, 0, ticks)?)
    }
}

/// Entry of a 1-based device id.
fn device<T>(table: &[T], id: i32) -> Result<&T, ActError> {
    usize::try_from(id)
        .ok()
        .and_then(|i| table.get(i.checked_sub(1)?))
        .ok_or(ActError::BadId(id))
}

fn percent_to_ticks(percent: i32) -> u16 {
    (percent * PWM_MAX / 100) as u16
}

fn us_to_ticks(us: i32) -> u16 {
    (us * PWM_TICKS / PWM_PERIOD_US) as u16
}
