# Beep and Blink

Beeps the buzzer and blinks LED 1 three times, 200 ms on and 200 ms off.

## Pseudo code

```python
repeat 3 times:
    led(1, 100)
    buzz(50)
    wait(200)
    led(1, 0)
    buzz(0)
    wait(200)
halt
```

## Thingcode program

```rust
let prog = program![
    PSH, 3,                        // 0:  count = 3
    GSTORE, 0,                     // 2:  global[0] = count
    PSH, 1,                        // 4:  loop: LED 1 on
    PSH, 100,
    INVOKE_NATIVE, LED,
    PSH, 50,                       // 10: buzzer on, 50% duty
    INVOKE_NATIVE, BUZZ,
    PSH, 200,                      // 14: wait 200 ms
    WAIT,
    PSH, 1,                        // 17: LED 1 off
    PSH, 0,
    INVOKE_NATIVE, LED,
    PSH, 0,                        // 23: buzzer off, outputs hold their last value after HLT
    INVOKE_NATIVE, BUZZ,
    PSH, 200,                      // 27: wait 200 ms
    WAIT,
    GLOAD, 0,                      // 30: count - 1
    PSH, 1,
    SUB,
    GSTORE, 0,
    GLOAD, 0,                      // 37: loop while count != 0
    JNZ, 4,
    HLT,                           // 41
];
```

## How it works

- `global[0]` holds the loop counter. `JNZ` pops the condition, so the counter is loaded again after `GSTORE` to test it.
- The PCA9685 keeps its last output after `HLT`, so the buzzer and LED are turned off before the program ends.

## Expected output

The VM halts about 1.2 s after start (6 × 200 ms):

`vm-esp32` runs this program and logs `halt, pc 41`. It is also checked against a mock runtime in `vm-core/tests/vm.rs`.
