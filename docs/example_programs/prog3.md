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

```rust
let prog = program![
    PSH, 1,                        // 0:  M1 forward at 60%
    PSH, 60,
    INVOKE_NATIVE, MOTOR,
    PSH, 2,                        // 6:  M2 forward at 60%
    PSH, 60,
    INVOKE_NATIVE, MOTOR,
    PSH, 1000,                     // 12: drive for 1 s
    WAIT,
    CALL, 62,                      // 15: stop both motors
    PSH, 0,                        // 17: angle = 0
    GSTORE, 0,
    PSH, 1,                        // 21: loop: servo 1 to angle
    GLOAD, 0,
    INVOKE_NATIVE, SERVO,
    PSH, 300,                      // 27: let the servo reach it
    WAIT,
    GLOAD, 0,                      // 30: angle += 30
    PSH, 30,
    ADD,
    GSTORE, 0,
    GLOAD, 0,                      // 37: loop while angle <= 180
    PSH, 180,
    LTE,
    JNZ, 21,
    PSH, 1,                        // 44: center servo 1
    PSH, 90,
    INVOKE_NATIVE, SERVO,
    PSH, 50,                       // 50: beep 100 ms
    INVOKE_NATIVE, BUZZ,
    PSH, 100,
    WAIT,
    PSH, 0,                        // 57: buzzer off
    INVOKE_NATIVE, BUZZ,
    HLT,                           // 61

    // stop: both motors to 0 (coast)
    PSH, 1,                        // 62
    PSH, 0,
    INVOKE_NATIVE, MOTOR,
    PSH, 2,                        // 68
    PSH, 0,
    INVOKE_NATIVE, MOTOR,
    RET,                           // 74
];
```

## How it works

- The stop routine lives after `HLT` at pc 62 and is reached only through `CALL`. `RET` returns to pc 17.
- `global[0]` holds the angle. The loop runs for 0, 30, … 180 (7 positions), then exits when the angle reaches 210.
- If a motor turns the wrong way, swap its A/B pair in `MOTOR_CH` in `act.rs`.

## Expected output

Not yet run on hardware. The VM should halt after about 3.2 s (1000 ms drive + 7 × 300 ms sweep + 100 ms beep):

The host logs `halt, pc 61`. The native calls and waits are checked against a mock runtime in `vm-core/tests/vm.rs`.
