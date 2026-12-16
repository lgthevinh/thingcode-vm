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

```
PSH, 0,                        // 0:  count = 3, count lives at mem[0..4]
PSH, 3,
MSTORE32,
PSH, 1,                        // 5:  loop: LED 1 on
PSH, 100,
INVOKE_NATIVE, LED,
PSH, 50,                       // 11: buzzer on, 50% duty
INVOKE_NATIVE, BUZZ,
PSH, 200,                      // 15: wait 200 ms
WAIT,
PSH, 1,                        // 18: LED 1 off
PSH, 0,
INVOKE_NATIVE, LED,
PSH, 0,                        // 24: buzzer off, outputs hold their last value after HLT
INVOKE_NATIVE, BUZZ,
PSH, 200,                      // 28: wait 200 ms
WAIT,
PSH, 0,                        // 31: count = count - 1
PSH, 0,
MLOAD32,
PSH, 1,
SUB,
MSTORE32,
PSH, 0,                        // 40: loop while count != 0
MLOAD32,
JNZ, 5,
HLT,                           // 45
```

## How it works

- `mem[0..4]` holds the loop counter. `JNZ` pops the condition, so the counter is loaded again after `MSTORE32` to test it.
- The PCA9685 keeps its last output after `HLT`, so the buzzer and LED are turned off before the program ends.

## Expected output

The VM halts at pc 45, about 1.2 s after start (6 × 200 ms).
