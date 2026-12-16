# Virtual machine Specifications

Stack-based VM that runs Thingcode programs. It is split in three parts:

- The **Engine** interprets the program.
- The **Runtime** is the board environment that natives act on, a trait each host implements.
- The **Vm** ties a program and an engine together. One `Vm` is one *instance*: one program running on its own engine.

The core crate `vm-core` is `no_std`, has no hardware dependencies, and is tested on the host. Each platform is a **host** crate that embeds it and provides the runtime and its natives, called with `INVOKE_NATIVE`: `vm-esp32` for ThingBot (ESP32-C3) and `vm-linux` for generic Linux. Opcode semantics are specified in [opcode.md](opcode.md).

## Table of Contents

- [Architecture](#architecture)
  - [Vm](#vm)
  - [Engine](#engine)
  - [Runtime](#runtime)
  - [Host memory](#host-memory)
  - [Word](#word)
  - [Thingcode program](#thingcode-program)
  - [Registers](#registers)
  - [Operand stack](#operand-stack)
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
- [Memory](#memory)
  - [ESP32-C3](#esp32-c3)
  - [VM footprint](#vm-footprint)
- [Errors and halting](#errors-and-halting)
- [Limitations](#limitations)

## Architecture

```
Vm::new(&mut runtime) ──▶ runtime.allocate() ──▶ Memory<'static>
Vm<'p> ──owns──▶ prog: &'p [u8], Engine<'static> ──holds──▶ Memory

vm.run(&mut runtime) ──▶ engine.step(prog, runtime)
                              └─ INVOKE_NATIVE id ──▶ runtime.invoke(id, &mut engine)
```

### Vm

`Vm<'p>` (`vm-core/src/vm.rs`) is the instance. It holds the program and the engine, and exposes `new`, `load`, `run` and `engine`.

```rust
pub struct Vm<'p> {
    prog: &'p [u8],
    engine: Engine<'static>,
    halted: bool,
}
```

The runtime is not owned: `new` borrows it once to allocate the memory, and `run` borrows it for each call, so several instances can share one board later.

### Engine

`Engine<'m>` (`vm-core/src/engine.rs`) is the interpreter and the execution state of one program. It holds the registers and the host memory: the operand stack, the call stack and linear memory. It executes one instruction per step. Natives reach it through `push`, `pop` and `mem`. It knows nothing about the board.

```rust
pub struct Engine<'m> {
    pc: usize,                 // word index of the next instruction
    sp: usize,                 // number of values on the operand stack
    call_sp: usize,            // number of active calls
    stack: &'m mut [i32],      // operand stack
    call_stack: &'m mut [u32], // return addresses
    mem: &'m mut [u8],         // linear memory
}
```

### Runtime

The runtime is the board environment that natives act on. `vm-core` defines it as a trait (`vm-core/src/runtime.rs`). The VM calls `allocate` once in `Vm::new` (see [Host memory](#host-memory)) and `invoke` for each native (see [Natives](#natives)):

```rust
pub trait Runtime {
    fn allocate(&mut self) -> Memory<'static>;
    fn invoke(&mut self, id: i32, engine: &mut Engine) -> Result<(), ErrorKind>;
}
```

Each host implements it:

| Host       | Runtime | Holds                      |
|------------|---------|--------------------------------------------|
| `vm-esp32` | `Act`   | The PCA9685 on I2C0, the VM memory statics |
| `vm-linux` | `Linux` | Nothing, there is no board                 |

The host creates the hardware, builds the runtime and passes `&mut runtime` to every `run`. The VM never creates or frees hardware resources.

### Host memory

`Vm::new` asks the runtime for the instance's memory with `Runtime::allocate`. `vm-core` never allocates itself, and the slice lengths are the instance's limits. `Memory` is defined in `vm-core/src/runtime/memory.rs`:

```rust
pub struct Memory<'m> {
    pub stack: &'m mut [i32],      // operand stack, its length is the stack limit
    pub call_stack: &'m mut [u32], // return addresses, its length is the maximum call depth
    pub mem: &'m mut [u8],         // linear memory, its length is the address limit
}
```

The memory is `'static` and handed out, not lent: during `INVOKE_NATIVE` the engine holds the memory while `invoke` borrows the runtime mutably, so the memory cannot borrow from the runtime.

| Host       | Source                                         | `stack` | `call_stack` |  `mem` |
|------------|------------------------------------------------|--------:|-------------:|-------:|
| `vm-esp32` | `ConstStaticCell` arrays in `.bss`, taken once |     256 |           64 | 4096 B |
| `vm-linux` | `vec!` leaked per instance                     |     256 |           64 | 4096 B |

The ESP32 statics are taken once, so a second `allocate` panics: one instance until the supervisor exists.

### Word

The only data type is the 32-bit signed `i32`. Program words, stack entries and memory words are all `i32`. Comparisons produce `1` or `0`, and `JNZ` treats any non-zero value as true.

### Thingcode program

A Thingcode program is a byte slice of little-endian `i32` words, addressed by word index. Each opcode takes one word, and its operand, if it has one, takes the next word. There is no header: the slice length is the program length, and must be a multiple of 4. Jump and call targets are word indices.

```
PSH, 2,   // word 0-1
PSH, 3,   // word 2-3
ADD,      // word 4
HLT,      // word 5
```

There is no program loader yet, so the hosts load no program and `run` returns `Halted` at once.

### Registers

Held by the engine.

| Register  | Holds                                 |
|-----------|---------------------------------------|
| `pc`      | Word index of the next instruction    |
| `sp`      | Number of values on the operand stack |
| `call_sp` | Number of active calls                |

### Operand stack

`stack` holds the values that opcodes work on. A push writes `stack[sp]` and increments `sp`; a pop decrements `sp` and reads `stack[sp]`. Arithmetic, comparison opcodes and natives pop their inputs and push their result. Pushing onto a full stack or popping an empty one is an error.

### Call stack

`call_stack` holds return addresses only: no arguments or saved `sp`. `CALL` pushes the index of the word after its operand and jumps; `RET` pops it back into `pc`. Overflow and underflow are checked. Arguments and return values pass through the operand stack.

### Linear memory

`mem` is a byte slice given by the host, the WASM model: flat, with no paging or address translation. Every access is bounds-checked, so a program cannot reach anything outside it.

- Programs keep their variables in it and access it with `MLOAD8`, `MSTORE8`, `MLOAD32` and `MSTORE32` (see [opcode.md](opcode.md#memory)). Constant data, such as names and UUIDs, is written with the same opcodes.
- **Shared with calls:** there are no per-call frames, so a callee writing memory overwrites the caller's values. Where each variable lives is up to the program.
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
  src/  lib.rs  vm.rs  engine.rs  runtime.rs  op.rs  error.rs
        runtime/  define.rs  memory.rs
  tests/vm.rs
vm-linux/
  src/main.rs
vm-esp32/              not in the workspace, built from its own directory
  .cargo/config.toml   riscv32imc-unknown-none-elf, espflash runner
  src/  main.rs  natives.rs  act.rs
```

| Module                     | Role                                                                     |
|----------------------------|--------------------------------------------------------------------------|
| `vm-core/src/lib.rs`       | Module declarations and the public API                                   |
| `vm-core/src/vm.rs`        | `Vm` instance: `new`, `load`, `run`; `Status`                            |
| `vm-core/src/engine.rs`    | `Engine` state, fetch/push/pop/mem, `step` with one `match` arm per opcode |
| `vm-core/src/op.rs`        | Opcode constants                                                         |
| `vm-core/src/runtime.rs`   | `Runtime` trait: `allocate`, `invoke`                                    |
| `vm-core/src/runtime/define.rs` | Native id ranges                                                    |
| `vm-core/src/runtime/memory.rs` | `Memory`                                                            |
| `vm-core/src/error.rs`     | `Error`, `ErrorKind`                                                     |
| `vm-core/tests/vm.rs`      | Fault, wait, load and end-to-end program tests                           |
| `vm-linux/src/main.rs`     | Linux host: `Linux` runtime, `WAIT` with `thread::sleep`                 |
| `vm-esp32/src/main.rs`     | ThingBot host: esp-hal and embassy setup, I2C, async run loop            |
| `vm-esp32/src/natives.rs`  | ThingBot native ids, VM memory statics, `Runtime` for `Act`              |
| `vm-esp32/src/act.rs`      | Actuators on the PCA9685, the ThingBot runtime                           |

`vm-core` depends only on `log`. The dependency runs one way, from the hosts to `vm-core`.

`vm-esp32` is excluded from the workspace because Cargo reads `.cargo/config.toml` from the directory it runs in: a workspace-wide config would force the ESP32 target onto `vm-core` and `vm-linux`.

## Lifecycle

```rust
let mut vm = Vm::new(&mut runtime);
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

`pub fn new(rt: &mut impl Runtime) -> Self`

Creates an instance on memory from `rt.allocate()` (see [Host memory](#host-memory)). Nothing is loaded yet, so `run` returns `Status::Halted`.

### Vm::load

`pub fn load(&mut self, prog: &'p [u8]) -> Result<(), ErrorKind>`

Returns `ErrorKind::BadProgram` if the length is not a multiple of 4. Otherwise it sets the program and resets the engine with `Engine::reset`:

- `pc`, `sp` and `call_sp` are `0`.
- Every byte of `mem` is set to `0`. The stacks need no clearing, since `sp` and `call_sp` are `0`.

The same `Vm` can load and run several programs one after another.

### Vm::run

`pub fn run(&mut self, rt: &mut impl Runtime) -> Result<Status, Error>`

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
3. Add any fault it can raise to `faults_halt_instead_of_panicking` in `vm-core/tests/vm.rs`.
4. Document it in [opcode.md](opcode.md).

Board functions are added as natives instead (see [Natives](#natives)).

## Natives

A native is a runtime function, reached through `Runtime::invoke`. `INVOKE_NATIVE id` checks that `id` is in `0 .. 0xFFFF`, then calls `runtime.invoke(id, engine)`; the runtime dispatches on `id` itself.

A native pops its own arguments with `Engine::pop`, reaches buffers through `Engine::mem`, and reaches hardware through the runtime. On a runtime failure it logs the cause and returns `ErrorKind::NativeFailed`. A runtime returns `ErrorKind::BadNative(id)` for an id it does not provide. Either error halts the instance.

### Id ranges

Native ids are 16-bit. `0x0000 .. 0x7FFF` are common natives: core (`0x0000 .. 0x0FFF`) on every runtime, and optional modules such as connectivity (`0x1000 .. 0x1FFF`). `0x8000 .. 0xFFFF` are specific to one runtime. The ranges, modules and common natives are specified in [native_common.md](native_common.md).

`NATIVE_SPECIFIC_BASE` (`0x8000`) and `NATIVE_ID_MAX` (`0xFFFF`) are in `vm-core/src/runtime/define.rs`.

On ThingBot, `impl Runtime for Act` in `vm-esp32/src/natives.rs` matches the ids, which are constants in the same file and listed in [native_thingbot.md](native_thingbot.md). It has no common natives. `vm-linux` has no natives: `Linux::invoke` always returns `BadNative`.

Adding a specific native to a host:

1. Add its id constant after the last one.
2. Write `fn <name>(e: &mut Engine, rt: &mut <Runtime type>) -> Result<(), ErrorKind>`.
3. Add its arm to the `match` in the host's `Runtime::invoke`.
4. Document it in the host's native spec, e.g. [native_thingbot.md](native_thingbot.md).

Common natives are added for all runtimes at once (see [native_common.md](native_common.md#adding-a-common-native)).

## Memory

### ESP32-C3

Single-core 32-bit RISC-V at up to 160 MHz, with 400 KB of on-chip SRAM (16 KB of it reserved for the flash cache) and 8 KB of RTC SRAM. Code and read-only data run from external flash (2 MB).

`vm-esp32` runs bare metal on esp-hal, with no ESP-IDF or FreeRTOS. On the C3, instruction RAM and data RAM share the same SRAM, so RAM-resident code, static data and the stack all come out of one pool. Current release build (`llvm-size -A`):

| Section                    | Size      | Where |
|----------------------------|----------:|-------|
| `.text` (code)             | 45,262 B  | Flash |
| `.rodata`                  | 15,940 B  | Flash |
| `.rwtext` (RAM code)       | 3,592 B   | SRAM  |
| `.data`                    | 2,272 B   | SRAM  |
| `.bss`                     | 6,032 B   | SRAM  |
| Stack (rest of DRAM)       | 306,680 B | SRAM  |

There is no heap: `esp-alloc` is not used. The VM memory is zero-initialized `ConstStaticCell` arrays, so it lives in `.bss` without being copied through the stack.

### VM footprint

`Vm` itself is a few words: the program slice, three registers and three memory slices. With the default host sizes, the host memory of one instance is 5.25 KB:

| Part         | Size   |
|--------------|-------:|
| `mem`        | 4096 B |
| `stack`      | 1024 B |
| `call_stack` | 256 B  |

## Errors and halting

`Vm::run` stops normally on `HLT`, returning `Ok(Status::Halted)`. On a fault it returns `Err(Error { pc, kind })` and the instance halts. The host logs it; the engine itself does not log errors.

| `ErrorKind`          | Raised by                                       |
|----------------------|-------------------------------------------------|
| `BadProgram`         | `Vm::load`, length not a multiple of 4          |
| `BadOpcode(op)`      | `Engine::step`, unknown opcode                  |
| `PcOutOfRange`       | Fetch past the end, or a negative jump/call target |
| `StackOverflow`      | Any push onto a full operand stack              |
| `StackUnderflow`     | Any pop from an empty operand stack             |
| `DivByZero`          | `DIV`, `MOD`                                    |
| `CallOverflow`       | `CALL`                                          |
| `CallUnderflow`      | `RET`                                           |
| `NotImplemented`     | `INVOKE_STATIC`                                 |
| `BadNative(id)`      | `INVOKE_NATIVE`                                 |
| `BadMem { ptr, len }`| `MLOAD*`, `MSTORE*`, `Engine::mem`              |
| `NativeFailed`       | A native whose runtime call failed              |

## Limitations

- **Integer overflow:** `ADD`, `SUB` and `MUL` wrap (two's complement), with no error.
- **Memory:** shared with calls (see [Linear memory](#linear-memory)).
- **No step budget:** a program that loops without `WAIT` never returns from `run`.
