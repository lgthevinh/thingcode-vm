# Multiply Until Over 1000

Starts with `x = 10` and multiplies it by 5 until it is greater than 1000. No hardware is used, so it runs on the VM alone.

## Pseudo code

```python
x = 10
while x <= 1000:
    x = x * 5
halt
```

## Thingcode program

```
PSH, 0,     // 0:  x = 10, x lives at mem[0..4]
PSH, 10,
MSTORE32,
PSH, 0,     // 5:  loop: load x
MLOAD32,
PSH, 1000,
GT,         // 10: compare a (x) with b (1000)
JNZ, 24,    // 11: if not zero, jump to the end
PSH, 0,     // 13: address of x, pushed before the value MSTORE32 stores
PSH, 0,
MLOAD32,
PSH, 5,
MUL,        // 20: x * 5
MSTORE32,   // 21: x = x * 5
JMP, 5,     // 22: jump to prog[5]
PSH, 0,     // 24: leave x on the stack
MLOAD32,
HLT,        // 27
```

## How it works

- `x` goes 10 → 50 → 250 → 1250. At 1250, `GT` pushes `1`, and `JNZ` jumps to the end.
- `MSTORE32` pops the word, then the address, so the address of `x` is pushed before the value is computed.
- Linear memory is only cleared by the next `Context::new`, so `mem[0..4]` still holds `1250` after the program halts.

## Expected output

Halts at pc 27 with `1250` on the stack, checked in `vm-core/tests/vm.rs`. With `RUST_LOG=debug`, each step is traced as `pc N op N sp N`.
