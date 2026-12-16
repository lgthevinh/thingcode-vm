# Drive and Scan

Drives forward for 1 s on motors M1 and M2, stops, sweeps servo 1 from 0° to 180° in 30° steps, centers it at 90°, then beeps once.

## Pseudo code

```python
motor(1, 60)
motor(2, 60)
wait(1000)
stop()

angle = 0
while angle <= 180:
    servo(1, angle)
    wait(300)
    angle = angle + 30

servo(1, 90)
buzz(50)
wait(100)
buzz(0)
halt

def stop():
    motor(1, 0)
    motor(2, 0)
```

## Thingcode program

```
PSH, 1,                        // 0:  M1 forward at 60%
PSH, 60,
INVOKE_NATIVE, MOTOR,
PSH, 2,                        // 6:  M2 forward at 60%
PSH, 60,
INVOKE_NATIVE, MOTOR,
PSH, 1000,                     // 12: drive for 1 s
WAIT,
CALL, 67,                      // 15: stop both motors
PSH, 0,                        // 17: angle = 0, angle lives at mem[0..4]
PSH, 0,
MSTORE32,
PSH, 1,                        // 22: loop: servo 1 to angle
PSH, 0,
MLOAD32,
INVOKE_NATIVE, SERVO,
PSH, 300,                      // 29: let the servo reach it
WAIT,
PSH, 0,                        // 32: angle += 30
PSH, 0,
MLOAD32,
PSH, 30,
ADD,
MSTORE32,
PSH, 0,                        // 41: loop while angle <= 180
MLOAD32,
PSH, 180,
LTE,
JNZ, 22,
PSH, 1,                        // 49: center servo 1
PSH, 90,
INVOKE_NATIVE, SERVO,
PSH, 50,                       // 55: beep 100 ms
INVOKE_NATIVE, BUZZ,
PSH, 100,
WAIT,
PSH, 0,                        // 62: buzzer off
INVOKE_NATIVE, BUZZ,
HLT,                           // 66

// stop: both motors to 0 (coast)
PSH, 1,                        // 67
PSH, 0,
INVOKE_NATIVE, MOTOR,
PSH, 2,                        // 73
PSH, 0,
INVOKE_NATIVE, MOTOR,
RET,                           // 79
```

## How it works

- The stop routine lives after `HLT` at pc 67 and is reached only through `CALL`. `RET` returns to pc 17.
- `mem[0..4]` holds the angle. The loop runs for 0, 30, … 180 (7 positions), then exits when the angle reaches 210.
- If a motor turns the wrong way, swap its A/B pair in `MOTOR_CH` in `vm-thingbot/src/thingbot/actuator.rs`.

## Expected output

Not yet run on hardware. The VM should halt at pc 66 after about 3.2 s (1000 ms drive + 7 × 300 ms sweep + 100 ms beep).
