use esp_hal::Blocking;
use esp_hal::i2c::master::{self, I2c};
use pwm_pca9685::{Address, Channel, Channel::*, Pca9685};

const MOTOR_CH: [[Channel; 2]; 4] = [[C2, C3], [C4, C5], [C6, C7], [C1, C0]];
const SERVO_CH: [Channel; 5] = [C12, C11, C10, C9, C8];
const LED_CH: [Channel; 2] = [C15, C13];
const BUZZER_CH: Channel = C14;

const PRESCALE: u8 = 121;
const PWM_PERIOD_US: i32 = 1_000_000 / 50;
const PWM_TICKS: i32 = 4096;
const PWM_MAX: i32 = PWM_TICKS - 1;

const SERVO_MIN_US: i32 = 500;
const SERVO_MAX_US: i32 = 2500;

const SPIN_STOP_US: i32 = 1500;
const SPIN_RANGE_US: i32 = 500;

#[derive(Debug)]
#[allow(dead_code, reason = "fields are read through Debug when a native logs the error")]
pub enum ActuatorError {
    BadId(i32),
    Pca(pwm_pca9685::Error<master::Error>),
}

impl From<pwm_pca9685::Error<master::Error>> for ActuatorError {
    fn from(e: pwm_pca9685::Error<master::Error>) -> Self {
        Self::Pca(e)
    }
}

pub struct Actuator {
    pca: Pca9685<I2c<'static, Blocking>>,
}

impl Actuator {
    pub fn new(i2c: I2c<'static, Blocking>) -> Result<Self, ActuatorError> {
        let mut pca = Pca9685::new(i2c, Address::default())?;
        pca.disable()?;
        pca.set_prescale(PRESCALE)?;
        pca.enable()?;
        Ok(Self { pca })
    }

    pub fn set_motor_speed(&mut self, id: i32, speed: i32) -> Result<(), ActuatorError> {
        let [a, b] = *device(&MOTOR_CH, id)?;

        let speed = speed.clamp(-100, 100);
        let duty = percent_to_ticks(speed.abs());
        self.set_pwm(a, if speed > 0 { duty } else { 0 })?;
        self.set_pwm(b, if speed < 0 { duty } else { 0 })
    }

    pub fn set_servo_angle(&mut self, id: i32, angle: i32) -> Result<(), ActuatorError> {
        let ch = *device(&SERVO_CH, id)?;
        let angle = angle.clamp(0, 180);
        self.set_pwm(
            ch,
            us_to_ticks(SERVO_MIN_US + angle * (SERVO_MAX_US - SERVO_MIN_US) / 180),
        )
    }

    pub fn set_servo_speed(&mut self, id: i32, speed: i32) -> Result<(), ActuatorError> {
        let ch = *device(&SERVO_CH, id)?;
        let speed = speed.clamp(-100, 100);
        self.set_pwm(ch, us_to_ticks(SPIN_STOP_US + speed * SPIN_RANGE_US / 100))
    }

    pub fn set_buzzer(&mut self, duty: i32) -> Result<(), ActuatorError> {
        self.set_pwm(BUZZER_CH, percent_to_ticks(duty.clamp(0, 100)))
    }

    pub fn set_led(&mut self, id: i32, brightness: i32) -> Result<(), ActuatorError> {
        let ch = *device(&LED_CH, id)?;
        self.set_pwm(ch, percent_to_ticks(brightness.clamp(0, 100)))
    }

    fn set_pwm(&mut self, ch: Channel, ticks: u16) -> Result<(), ActuatorError> {
        Ok(self.pca.set_channel_on_off(ch, 0, ticks)?)
    }
}

fn device<T>(table: &[T], id: i32) -> Result<&T, ActuatorError> {
    usize::try_from(id)
        .ok()
        .and_then(|i| table.get(i.checked_sub(1)?))
        .ok_or(ActuatorError::BadId(id))
}

fn percent_to_ticks(percent: i32) -> u16 {
    (percent * PWM_MAX / 100) as u16
}

fn us_to_ticks(us: i32) -> u16 {
    (us * PWM_TICKS / PWM_PERIOD_US) as u16
}
