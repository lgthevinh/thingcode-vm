# Virtual machine Specifications

Stack-based VM that runs Thingcode programs. It is split in three parts:

- The **Engine** interprets the program.
- The **Runtime** is the board environment that natives act on.
- The **Vm** ties a program, an engine and the native tables together. One `Vm` is one *instance*: one program running on its own engine.

The core crate `vm-core` is `no_std`, has no hardware dependencies, and is tested on the host. Each platform is a **host** crate that embeds it and provides the runtime and its natives, called with `INVOKE_NATIVE`: `vm-esp32` for ThingBot (ESP32-C3) and `vm-linux` for generic Linux. Opcode semantics are specified in [opcode.md](opcode.md).

## Table of Contents

- [Architecture](#architecture)
  - [Vm](#vm)
  - [Engine](#engine)
  - [Runtime](#runtime)
  - [Word](#word)
  - [Thingcode program](#thingcode-program)
  - [Registers](#registers)
  - [Operand stack](#operand-stack)
  - [Globals](#globals)
  - [Call stack](#call-stack)
  - [Linear memory](#linear-memory)
- [Source layout](#source-layout)
- [Lifecycle](#lifecycle)
  - [Vm::new](#vmnew)
  - [Vm::load](#vmload)
  - [Vm::run](#vmrun)
- [Execution loop](#execution-loop)
- [Dispatch](#dispatch)
- [Natives](#natives)
  - [Id ranges](#id-ranges)
  - [Tables](#tables)
- [Memory](#memory)
  - [ESP32-C3](#esp32-c3)
  - [VM footprint](#vm-footprint)
- [Errors and halting](#errors-and-halting)
- [Limitations](#limitations)

## Architecture

```
Vm<'p, R> ──owns──▶ prog: &'p [u8], Engine, Natives<R>

vm.run(&mut runtime) ──▶ engine.step(prog, natives, runtime)
                              └─ INVOKE_NATIVE id ──▶ native(&mut engine, &mut runtime)
```

### Vm

`Vm<'p, R>` (`vm-core/src/vm.rs`) is the instance. It holds the program, the engine and the native tables of runtime type `R`, and exposes `new`, `load`, `run` and `engine`.

```rust
pub struct Vm<'p, R: 'static> {
    prog: &'p [u8],
    natives: Natives<R>,
    engine: Engine,
    halted: bool,
}
```

The runtime is not owned: `run` borrows it for each call, so several instances can share one board later.

### Engine

`Engine` (`vm-core/src/engine.rs`) is the interpreter and the execution state of one program. It holds the registers, the operand stack, the call stack, the globals and linear memory, and executes one instruction per step. Natives reach it through `push`, `pop` and `mem`. It knows nothing about the board.

```rust
pub struct Engine {
    pc: usize,                     // word index of the next instruction
    stack: [i32; STACK_LEN],       // operand stack
    sp: usize,                     // number of values on the operand stack
    calls: [usize; CALL_DEPTH],    // return addresses
    call_sp: usize,                // number of active calls
    globals: [i32; GLOBAL_SLOTS],  // global slots
    mem: [u8; MEM_LEN],            // linear memory
}
```

| Constant       | Value | Meaning              |
|----------------|------:|----------------------|
| `STACK_LEN`    | 256   | Operand stack slots  |
| `GLOBAL_SLOTS` | 256   | Global slots, 1 KB   |
| `CALL_DEPTH`   | 64    | Maximum nested calls |
| `MEM_LEN`      | 4096  | Linear memory bytes  |

### Runtime

The runtime is the board environment that natives act on, and the context passed to every native. `vm-core` only knows it as the type parameter `R` and never reads it. Each host defines it:

| Host       | Runtime | Holds                      |
|------------|---------|----------------------------|
| `vm-esp32` | `Act`   | The PCA9685 on I2C0        |
| `vm-linux` | `()`    | Nothing, there is no board |

The host creates the hardware, builds the runtime and passes `&mut runtime` to every `run`. The VM never creates or frees hardware resources.

### Word

The only data type is the 32-bit signed `i32`. Program words, stack entries and globals are all `i32`. Comparisons produce `1` or `0`, and `JNZ` treats any non-zero value as true.

### Thingcode program

A Thingcode program is a byte slice of little-endian `i32` words, addressed by word index. Each opcode takes one word, and its operand, if it has one, takes the next word. There is no header: the slice length is the program length, and must be a multiple of 4. Jump and call targets are word indices.

In Rust, the `program!` macro encodes words into a `&'static [u8]` at compile time:

```rust
use vm_core::op::*;

let prog = program![
    PSH, 2,   // word 0-1
    PSH, 3,   // word 2-3
    ADD,      // word 4
    HLT,      // word 5
];
```

### Registers

Held by the engine.

| Register  | Holds                                 |
|-----------|---------------------------------------|
| `pc`      | Word index of the next instruction    |
| `sp`      | Number of values on the operand stack |
| `call_sp` | Number of active calls                |

### Operand stack

`stack` holds the values that opcodes work on. A push writes `stack[sp]` and increments `sp`; a pop decrements `sp` and reads `stack[sp]`. Arithmetic, comparison opcodes and natives pop their inputs and push their result. Pushing onto a full stack or popping an empty one is an error.

### Globals

`globals` is a single flat array of 256 slots (1 KB), accessed by index with `GLOAD` and `GSTORE`. The index is bounds-checked.

- **Global to the program:** there are no per-call frames, so a callee writing `global[idx]` overwrites the caller's value.
- **Cleared on load:** `Vm::load` sets every slot to `0`.

### Call stack

`calls` holds return addresses only: no arguments, globals or saved `sp`. `CALL` pushes the index of the word after its operand and jumps; `RET` pops it back into `pc`. Overflow and underflow are checked. Arguments and return values pass through the operand stack.

### Linear memory

`mem` is a byte array of `MEM_LEN` (4096) bytes, the WASM model: flat, with no paging or address translation. Every access is bounds-checked, so a program cannot reach anything outside it.

- Programs access it with `MLOAD8`, `MSTORE8`, `MLOAD32` and `MSTORE32` (see [opcode.md](opcode.md#memory)). Constant data, such as names and UUIDs, is written with the same opcodes.
- Natives get buffers from it as `ptr len` pairs, through `Engine::mem`:

  ```rust
  pub fn mem(&mut self, ptr: i32, len: usize) -> Result<&mut [u8], ErrorKind>;
  ```

  It returns `mem[ptr .. ptr + len]` when that range fits in memory, otherwise `ErrorKind::BadMem`.
- Words are 32-bit little-endian, and addresses need no alignment.
- **Cleared on load:** `Vm::load` sets every byte to `0`, so a program never sees the previous program's buffers.

## Source layout

```
Cargo.toml             workspace: vm-core, vm-linux
vm-core/
  src/  lib.rs  vm.rs  engine.rs  native.rs  op.rs  error.rs
  tests/vm.rs
vm-linux/
  src/main.rs
vm-esp32/              not in the workspace, built from its own directory
  .cargo/config.toml   riscv32imc-unknown-none-elf, espflash runner
  src/  main.rs  natives.rs  act.rs
```

| Module                     | Role                                                                     |
|----------------------------|--------------------------------------------------------------------------|
| `vm-core/src/lib.rs`       | Public API, `program!` macro                                             |
| `vm-core/src/vm.rs`        | `Vm` instance: `new`, `load`, `run`; `Status`                            |
| `vm-core/src/engine.rs`    | `Engine` state, fetch/push/pop/mem, `step` with one `match` arm per opcode |
| `vm-core/src/op.rs`        | Opcode constants                                                         |
| `vm-core/src/native.rs`    | `NativeFn`, `Natives`, native id ranges                                  |
| `vm-core/src/error.rs`     | `Error`, `ErrorKind`                                                     |
| `vm-core/tests/vm.rs`      | Opcode, error and example program tests                                  |
| `vm-linux/src/main.rs`     | Linux host: runs a built-in program, `WAIT` with `thread::sleep`         |
| `vm-esp32/src/main.rs`     | ThingBot host: esp-hal and embassy setup, I2C, async run loop            |
| `vm-esp32/src/natives.rs`  | ThingBot native ids and table                                            |
| `vm-esp32/src/act.rs`      | Actuators on the PCA9685, the ThingBot runtime                           |

`vm-core` depends only on `log`. The dependency runs one way, from the hosts to `vm-core`.

`vm-esp32` is excluded from the workspace because Cargo reads `.cargo/config.toml` from the directory it runs in: a workspace-wide config would force the ESP32 target onto `vm-core` and `vm-linux`.

## Lifecycle

```rust
let mut vm = Vm::new(NATIVES);
vm.load(prog)?;

loop {
    match vm.run(&mut runtime) {
        Ok(Status::Waiting(ms)) => Timer::after_millis(ms.into()).await,
        Ok(Status::Halted) => break,
        Err(e) => break, // e.kind at e.pc
    }
}
```

### Vm::new

`pub const fn new(natives: Natives<R>) -> Self`

Stores the runtime's native tables (see [Natives](#natives)). Nothing is loaded yet, so `run` returns `Status::Halted`.

### Vm::load

`pub fn load(&mut self, prog: &'p [u8]) -> Result<(), ErrorKind>`

Returns `ErrorKind::BadProgram` if the length is not a multiple of 4. Otherwise it sets the program and resets the engine to a fresh start:

- `pc`, `sp` and `call_sp` are `0`.
- Every slot of `globals` and every byte of `mem` is set to `0`.
- The native tables are kept.

The same `Vm` can load and run several programs one after another.

### Vm::run

`pub fn run(&mut self, rt: &mut R) -> Result<Status, Error>`

Steps the engine until it halts, waits or faults:

- `Ok(Status::Halted)`: the program executed `HLT`. Calling `run` again returns `Halted` at once.
- `Ok(Status::Waiting(ms))`: the program executed `WAIT`. The host pauses for `ms`, then calls `run` again to resume after the `WAIT`.
- `Err(Error { pc, kind })`: the instruction at `pc` faulted (see [Errors and halting](#errors-and-halting)). The instance is halted, and `run` returns `Halted` from then on.

The engine never sleeps itself, so how to pause is up to the host. `vm-esp32` awaits an embassy `Timer`, so other tasks keep running. `vm-linux` calls `thread::sleep`.

## Execution loop

```
Vm::run:
    while not halted:
        Engine::step:
            op = word at pc, pc += 1
            match op
```

- Opcodes that take an operand fetch it with the same fetch, which also advances `pc`.
- After an opcode, `pc` points at the next instruction unless the opcode changed it (`JMP`, `JNZ`, `CALL`, `RET`).
- `Error::pc` is the word index of the instruction that faulted.
- At `debug` log level, the engine logs `pc`, the opcode and `sp` for every instruction.

## Dispatch

`Engine::step` dispatches each opcode with one `match` on the opcode constants in `op.rs`. Any other value returns `ErrorKind::BadOpcode`.

Adding an opcode:

1. Add its constant to `op.rs` with the next free value.
2. Add its arm to the `match` in `Engine::step`.
3. Test it in `vm-core/tests/vm.rs`.
4. Document it in [opcode.md](opcode.md).

Board functions are added as natives instead (see [Natives](#natives)).

## Natives

A native is a runtime function that receives the engine and the runtime:

```rust
pub type NativeFn<R> = fn(&mut Engine, &mut R) -> Result<(), ErrorKind>;
```

It pops its own arguments with `Engine::pop`, reaches buffers through `Engine::mem`, and reaches hardware through the runtime. On a runtime failure it logs the cause and returns `ErrorKind::NativeFailed`, which halts the instance.

### Id ranges

Native ids are 16-bit. `0x0000 .. 0x7FFF` are common natives: core (`0x0000 .. 0x0FFF`) on every runtime, and optional modules such as connectivity (`0x1000 .. 0x1FFF`). `0x8000 .. 0xFFFF` are specific to one runtime. The ranges, modules and common natives are specified in [native_common.md](native_common.md).

### Tables

A host passes one table per range to `Vm::new`:

```rust
pub struct Natives<R: 'static> {
    pub common: &'static [NativeFn<R>],   // common[i] is id i
    pub specific: &'static [NativeFn<R>], // specific[i] is id NATIVE_SPECIFIC_BASE + i
}
```

Each table is dense from its base. A table with no natives is `&[]`.

`INVOKE_NATIVE id` picks the table by bit 15, then checks that the index is inside it, and calls `native(engine, runtime)`. An `id` outside `0 .. 0xFFFF` or past the end of its table returns `ErrorKind::BadNative`.

On ThingBot the tables are `NATIVES` in `vm-esp32/src/natives.rs`, with no common natives. The ids are constants in the same file and listed in [native_thingbot.md](native_thingbot.md). `vm-linux` has no natives.

Adding a specific native to a host:

1. Add its id constant after the last one.
2. Write `fn <name>(e: &mut Engine, rt: &mut Runtime) -> Result<(), ErrorKind>`.
3. Append it to `specific`, in id order.
4. Document it in the host's native spec, e.g. [native_thingbot.md](native_thingbot.md).

Common natives are added for all runtimes at once (see [native_common.md](native_common.md#adding-a-common-native)).

## Memory

### ESP32-C3

Single-core 32-bit RISC-V at up to 160 MHz, with 400 KB of on-chip SRAM (16 KB of it reserved for the flash cache) and 8 KB of RTC SRAM. Code and read-only data run from external flash (2 MB).

`vm-esp32` runs bare metal on esp-hal, with no ESP-IDF or FreeRTOS. On the C3, instruction RAM and data RAM share the same SRAM, so RAM-resident code, static data and the stack all come out of one pool. Current release build (`llvm-size -A`):

| Section                    | Size      | Where |
|----------------------------|----------:|-------|
| `.text` (code)             | 45,940 B  | Flash |
| `.rodata`                  | 15,984 B  | Flash |
| `.rwtext` (RAM code)       | 3,592 B   | SRAM  |
| `.data`                    | 2,264 B   | SRAM  |
| `.bss`                     | 7,036 B   | SRAM  |
| Stack (rest of DRAM)       | 305,684 B | SRAM  |

There is no heap: `esp-alloc` is not used. The embassy `main` task is a future in static storage, so the `Vm` held across its awaits lives in `.bss`.

### VM footprint

`Vm`, including its `Engine`, is about 6.4 KB:

| Part         | Size   |
|--------------|-------:|
| `mem`        | 4096 B |
| `stack`      | 1024 B |
| `globals`    | 1024 B |
| `calls`      | 256 B  |
| Other fields | ~40 B  |

## Errors and halting

`Vm::run` stops normally on `HLT`, returning `Ok(Status::Halted)`. On a fault it returns `Err(Error { pc, kind })` and the instance halts. The host logs it; the engine itself does not log errors.

| `ErrorKind`          | Raised by                                       |
|----------------------|-------------------------------------------------|
| `BadProgram`         | `Vm::load`, length not a multiple of 4          |
| `BadOpcode(op)`      | `Engine::step`, unknown opcode                  |
| `PcOutOfRange`       | Fetch past the end, or a negative jump/call target |
| `StackOverflow`      | Any push onto a full operand stack              |
| `StackUnderflow`     | Any pop from an empty operand stack             |
| `BadGlobal(idx)`     | `GLOAD`, `GSTORE`                               |
| `DivByZero`          | `DIV`, `MOD`                                    |
| `CallOverflow`       | `CALL`                                          |
| `CallUnderflow`      | `RET`                                           |
| `NotImplemented`     | `INVOKE_STATIC`                                 |
| `BadNative(id)`      | `INVOKE_NATIVE`                                 |
| `BadMem { ptr, len }`| `MLOAD*`, `MSTORE*`, `Engine::mem`              |
| `NativeFailed`       | A native whose runtime call failed              |

## Limitations

- **Integer overflow:** `ADD`, `SUB` and `MUL` wrap (two's complement), with no error.
- **Globals:** shared with calls (see [Globals](#globals)).
- **No step budget:** a program that loops without `WAIT` never returns from `run`.
