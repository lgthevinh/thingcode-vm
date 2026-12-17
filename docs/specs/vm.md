# Virtual machine Specifications

Stack-based VM that runs Thingcode programs. It is split in three parts:

- The **Engine** interprets programs. It has no state: every call takes the context it runs.
- A **Context** is one program's state: the program, registers and memory. One `Context` is one *instance*.
- The **Runtime** is the board environment that natives act on, a trait each host implements.

The core crate `vm-core` is `no_std`, has no hardware dependencies, and is tested on the host. Each platform is a **host** crate that embeds it and provides the runtime and its natives, called with `INVOKE_NATIVE`: `vm-thingbot` for ThingBot (ESP32-C3) and `vm-linux` for generic Linux. Opcode semantics are specified in [opcode.md](opcode.md).

## Table of Contents

- [Architecture](#architecture)
  - [Engine](#engine)
  - [Context](#context)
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
  - [Context::new](#contextnew)
  - [Engine::new](#enginenew)
  - [Engine::exec](#engineexec)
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
Context::new(memory.reborrow(), &runtime, &image) ──▶ Context { prog, registers, Memory<'p> }

engine.exec(&mut ctx, &mut runtime) ──▶ Engine::step(ctx, runtime)
                                             └─ INVOKE_NATIVE id ──▶ runtime.invoke(id, &mut ctx)
```

### Engine

`Engine` (`vm-core/src/engine.rs`) is the interpreter. It holds only its `Config` and no program state: `exec` executes a context and `step` executes one instruction. It knows nothing about the board.

Switching programs is calling `exec` on a different context: there are no registers to save or restore.

`Config` (`vm-core/src/engine/config.rs`) holds the engine's settings, given once to `Engine::new`:

```rust
pub struct Config {
    pub instr_slice: u32, // most instructions one `exec` executes before it yields
}
```

### Context

`Context<'p>` (`vm-core/src/program/context.rs`) is a plain struct with public fields, the state of one program:

```rust
pub struct Context<'p> {
    pub prog: &'p [u8],           // the loaded program
    pub pc: usize,                // word index of the next instruction
    pub sp: usize,                // number of values on the operand stack
    pub call_sp: usize,           // number of active calls
    pub memory: Memory<'p>,       // operand stack, call stack and linear memory, borrowed from the host
    pub halted: bool,
}
```

A context is one loaded program: `Context::new` loads the image into it (see [Context::new](#contextnew)), and the engine only executes it.

The runtime is not owned: the host borrows it once to allocate the memory, and `exec` borrows it for each call, so several contexts can share one board later.

### Runtime

The runtime is the board environment that natives act on. `vm-core` defines it as a trait (`vm-core/src/runtime.rs`). The host calls `allocate` once per context (see [Host memory](#host-memory)) and `invoke` for each native (see [Natives](#natives)):

```rust
pub trait Runtime {
    const TARGET: u16;
    fn allocate(&mut self) -> Memory<'static>;
    fn invoke(&mut self, id: i32, ctx: &mut Context) -> Result<(), Fault>;
}
```

Each host implements it:

| Host          | Runtime           | Holds                                       |
|---------------|-------------------|---------------------------------------------|
| `vm-thingbot` | `ThingbotRuntime` | The `Thingbot` board, the VM memory statics |
| `vm-linux`    | `LinuxRuntime`    | Nothing, there is no board                  |

The host creates the hardware, builds the runtime and passes `&mut runtime` to every `exec`. The VM never creates or frees hardware resources.

### Host memory

The host asks the runtime for the instance's memory with `Runtime::allocate` once, keeps it, and lends it to each program's context with `Memory::reborrow`. When the context is dropped the memory is free for the next program, also when `Context::new` rejects an image. `vm-core` never allocates itself, and the slice lengths are the instance's limits. `Memory` is defined in `vm-core/src/runtime/memory.rs`:

```rust
pub struct Memory<'m> {
    pub stack: &'m mut [i32],      // operand stack, its length is the stack limit
    pub call_stack: &'m mut [u32], // return addresses, its length is the maximum call depth
    pub mem: &'m mut [u8],         // linear memory, its length is the address limit
}
```

The memory is `'static` and handed out, not lent: during `INVOKE_NATIVE` the engine holds the memory while `invoke` borrows the runtime mutably, so the memory cannot borrow from the runtime.

| Host          | Source                                         | `stack` | `call_stack` |  `mem` |
|---------------|------------------------------------------------|--------:|-------------:|-------:|
| `vm-thingbot` | `ConstStaticCell` arrays in `.bss`, taken once |     256 |           64 | 4096 B |
| `vm-linux`    | `vec!` leaked per instance                     |     256 |           64 | 4096 B |

The ESP32 statics are taken once, so a second `allocate` panics: one instance until the supervisor exists.

### Word

The only data type is the 32-bit signed `i32`. Program words, stack entries and memory words are all `i32`. Comparisons produce `1` or `0`, and `JNZ` treats any non-zero value as true.

### Thingcode program

A Thingcode program is a sequence of little-endian `i32` words, addressed by word index. Each opcode takes one word, and its operand, if it has one, takes the next word. Jump and call targets are word indices. Programs are shipped as images: a header, the code and the initial memory (see [image.md](image.md)).

```
PSH, 2,   // word 0-1
PSH, 3,   // word 2-3
ADD,      // word 4
HLT,      // word 5
```

`vm-linux` loads an image file named on its command line. `vm-thingbot` loads the image in its `thingcode` flash partition at boot (see [image.md](image.md#flash-partition)).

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
- Natives get buffers from it as `ptr len` pairs, through `Context::mem`:

  ```rust
  pub fn mem(&mut self, ptr: i32, len: i32) -> Result<&mut [u8], Fault>;
  ```

  It returns `mem[ptr .. ptr + len]` when that range fits in memory, otherwise `Fault::BadMem`. A negative `ptr` or `len` is out of range too, so a native passes the values it popped as they are.
- Words are 32-bit little-endian, and addresses need no alignment.
- **Cleared on load:** `Context::new` sets every byte to `0`, then copies the image's data section to the start, so a program never sees the previous program's buffers.

## Source layout

```
Cargo.toml             workspace: vm-core, vm-linux
vm-core/
  src/  lib.rs  engine.rs  program.rs  runtime.rs  op.rs
        engine/   config.rs  error.rs
        program/  context.rs  error.rs  image.rs  loader.rs
        runtime/  define.rs  memory.rs
  tests/vm.rs
vm-linux/
  src/  main.rs  runtime.rs
vm-thingbot/           not in the workspace, built from its own directory
  .cargo/config.toml   riscv32imc-unknown-none-elf, espflash runner
  src/  main.rs  program.rs  runtime.rs  thingbot.rs
        thingbot/  actuator.rs
```

| Module                                 | Role                                                                               |
|----------------------------------------|------------------------------------------------------------------------------------|
| `vm-core/src/lib.rs`                   | Module declarations and the public API                                             |
| `vm-core/src/engine.rs`                | `Engine`: `exec`, `step` with one `match` arm per opcode; `Status`                 |
| `vm-core/src/engine/config.rs`         | `Config`: `instr_slice`                                                            |
| `vm-core/src/program/context.rs`       | `Context`: `new` loads an image; `push`, `pop`, `mem` for natives                  |
| `vm-core/src/program/image.rs`         | `Image`, `Image::parse`: the program image format                                  |
| `vm-core/src/program/loader.rs`        | `Loader`: reading an image from storage into RAM                                   |
| `vm-core/src/program/error.rs`         | `ImageError`, `LoadError`                                                          |
| `vm-core/src/op.rs`                    | Opcode constants                                                                   |
| `vm-core/src/runtime.rs`               | `Runtime` trait: `allocate`, `invoke`                                              |
| `vm-core/src/runtime/define.rs`        | Native id ranges                                                                   |
| `vm-core/src/runtime/memory.rs`        | `Memory`                                                                           |
| `vm-core/src/engine/error.rs`          | `EngineError`, `Fault`                                                             |
| `vm-core/tests/vm.rs`                  | Fault, wait, load and end-to-end program tests                                     |
| `vm-linux/src/main.rs`                 | Linux host: run loop, `WAIT` with `thread::sleep`                                  |
| `vm-linux/src/runtime.rs`              | `LinuxRuntime`: memory with `vec!`, no natives                                     |
| `vm-thingbot/src/main.rs`              | ThingBot host: esp-hal and embassy setup, async run loop                           |
| `vm-thingbot/src/runtime.rs`           | `ThingbotRuntime`: native ids mapped onto the board, VM memory statics             |
| `vm-thingbot/src/program.rs`           | The `thingcode` flash partition: `Loader` for it, read at boot                     |
| `vm-thingbot/src/thingbot.rs`          | `Thingbot`: the board, its devices and pin wiring (I2C0 on GPIO8/9)                |
| `vm-thingbot/src/thingbot/actuator.rs` | `Actuator`: motors, servos, LEDs and buzzer on the PCA9685                         |

`vm-core` depends only on `log`. The dependency runs one way, from the hosts to `vm-core`.

`vm-thingbot` is excluded from the workspace because Cargo reads `.cargo/config.toml` from the directory it runs in: a workspace-wide config would force the ESP32 target onto `vm-core` and `vm-linux`.

## Lifecycle

```rust
let engine = Engine::new(Config { instr_slice: INSTR_SLICE });
let mut memory = runtime.allocate();
let mut ctx = Context::new(memory.reborrow(), &runtime, &Image::parse(&bytes)?)?;

loop {
    match engine.exec(&mut ctx, &mut runtime) {
        Ok(Status::Yielded) => embassy_futures::yield_now().await,
        Ok(Status::Waiting(ms)) => Timer::after_millis(ms.into()).await,
        Ok(Status::Halted) => break,
        Err(e) => break, // e.fault at e.pc
    }
}
```

### Context::new

`pub fn new<R: Runtime>(memory: Memory<'p>, rt: &R, image: &Image<'p>) -> Result<Self, ImageError>`

Loads a parsed image (see [image.md](image.md)) into a new context on `memory` (see [Host memory](#host-memory)). It returns `WrongTarget` if the image is for another runtime and `MemTooSmall` if it needs more memory than `memory` has. Otherwise:

- `prog` is the image's code; `pc`, `sp` and `call_sp` are `0`.
- Every byte of `mem` is set to `0`, then the data section is copied to its start. The stacks need no clearing, since `sp` and `call_sp` are `0`.

Each program gets its own context. Running programs one after another on the same memory is a new `Context::new(memory.reborrow(), …)` each time.

### Engine::new

`pub fn new(config: Config) -> Self`

Creates an engine with the given settings (see [Engine](#engine)). One engine can run any number of contexts.

### Engine::exec

`pub fn exec(&self, ctx: &mut Context, rt: &mut impl Runtime) -> Result<Status, EngineError>`

Steps the context at most `config.instr_slice` instructions, until it halts, waits, faults or uses up the slice:

- `Ok(Status::Halted)`: the program executed `HLT`. Calling `exec` again returns `Halted` at once.
- `Ok(Status::Waiting(ms))`: the program executed `WAIT`. The host pauses for `ms`, then calls `exec` again to resume after the `WAIT`.
- `Ok(Status::Yielded)`: `config.instr_slice` instructions ran without halting or waiting. The context keeps its state, and the next `exec` continues at `pc`.
- `Err(EngineError { pc, fault })`: the instruction at `pc` faulted (see [Errors and halting](#errors-and-halting)). The instance is halted, and `exec` returns `Halted` from then on.

The engine never sleeps itself, so how to pause is up to the host. `vm-thingbot` awaits an embassy `Timer`, so other tasks keep running. `vm-linux` calls `thread::sleep`.

The instruction slice hands control back to the host during a busy loop, so a program without `WAIT` cannot block it. Between slices the host can check a stop request, run another context, or let other tasks run. `vm-thingbot` yields to the embassy executor, and `vm-linux` calls `exec` again. Both hosts use an `INSTR_SLICE` of `10_000` instructions.

## Execution loop

```
Engine::exec:
    up to config.instr_slice times, while not ctx.halted:
        Engine::step:
            op = word at pc, pc += 1
            match op
```

- Opcodes that take an operand fetch it with the same fetch, which also advances `pc`.
- After an opcode, `pc` points at the next instruction unless the opcode changed it (`JMP`, `JNZ`, `CALL`, `RET`).
- `EngineError::pc` is the word index of the instruction that faulted.
- At `debug` log level, the engine logs `pc`, the opcode and `sp` for every instruction.

## Dispatch

`Engine::step` dispatches each opcode with one `match` on the opcode constants in `op.rs`. Any other value returns `Fault::BadOpcode`.

Adding an opcode:

1. Add its constant to `op.rs` with the next free value.
2. Add its arm to the `match` in `Engine::step`.
3. Add any fault it can raise to `faults_halt_instead_of_panicking` in `vm-core/tests/vm.rs`.
4. Document it in [opcode.md](opcode.md).

Board functions are added as natives instead (see [Natives](#natives)).

## Natives

A native is a runtime function, reached through `Runtime::invoke`. `INVOKE_NATIVE id` checks that `id` is in `0 .. 0xFFFF`, then calls `runtime.invoke(id, ctx)`; the runtime dispatches on `id` itself.

A native pops its own arguments with `ctx.pop()`, returns results with `ctx.push()`, reaches buffers through `ctx.mem()`, and reaches hardware through the runtime. On a runtime failure it logs the cause and returns `Fault::NativeFailed`. A runtime returns `Fault::BadNative(id)` for an id it does not provide. Either error halts the instance.

### Id ranges

Native ids are 16-bit. `0x0000 .. 0x7FFF` are common natives: core (`0x0000 .. 0x0FFF`) on every runtime, and optional modules such as connectivity (`0x1000 .. 0x1FFF`). `0x8000 .. 0xFFFF` are specific to one runtime. The ranges, modules and common natives are specified in [native_common.md](native_common.md).

`NATIVE_SPECIFIC_BASE` (`0x8000`) and `NATIVE_ID_MAX` (`0xFFFF`) are in `vm-core/src/runtime/define.rs`.

On ThingBot, `impl Runtime for ThingbotRuntime` in `vm-thingbot/src/runtime.rs` matches the ids, which are constants in the same file and listed in [native_thingbot.md](native_thingbot.md). Both runtimes provide the core `STDIO` natives (see [native_common.md](native_common.md#stdio)). `vm-linux` has no specific natives.

Adding a specific native to a host:

1. Add its id constant after the last one.
2. Write `fn <name>(ctx: &mut Context, rt: &mut <Runtime type>) -> Result<(), Fault>`.
3. Add its arm to the `match` in the host's `Runtime::invoke`.
4. Document it in the host's native spec, e.g. [native_thingbot.md](native_thingbot.md).

Common natives are added for all runtimes at once (see [native_common.md](native_common.md#adding-a-common-native)).

## Memory

### ESP32-C3

Single-core 32-bit RISC-V at up to 160 MHz, with 400 KB of on-chip SRAM (16 KB of it reserved for the flash cache) and 8 KB of RTC SRAM. Code and read-only data run from external flash (2 MB).

`vm-thingbot` runs bare metal on esp-hal, with no ESP-IDF or FreeRTOS. On the C3, instruction RAM and data RAM share the same SRAM, so RAM-resident code, static data and the stack all come out of one pool. Current release build (`llvm-size -A`):

| Section                    | Size      | Where |
|----------------------------|----------:|-------|
| `.text` (code)             | 54,406 B  | Flash |
| `.rodata`                  | 17,608 B  | Flash |
| `.rwtext` (RAM code)       | 3,668 B   | SRAM  |
| `.data`                    | 2,728 B   | SRAM  |
| `.bss`                     | 22,432 B  | SRAM  |
| Stack (rest of DRAM)       | 289,744 B | SRAM  |

There is no heap: `esp-alloc` is not used. The VM memory and the 16 KB program image buffer are zero-initialized `ConstStaticCell` arrays, so they live in `.bss` without being copied through the stack.

### VM footprint

`Context` itself is a few words: the program slice, three registers, three memory slices and `halted`. With the default host sizes, the host memory of one instance is 5.25 KB:

| Part         | Size   |
|--------------|-------:|
| `mem`        | 4096 B |
| `stack`      | 1024 B |
| `call_stack` | 256 B  |

## Errors and halting

`Engine::exec` stops normally on `HLT`, returning `Ok(Status::Halted)`. On a fault it returns `Err(EngineError { pc, fault })` and the instance halts. The host logs it; the engine itself does not log errors. `EngineError` and `Fault` implement `Display` (`division by zero at pc 4`), so every host reports the same messages. Errors from loading an image are `ImageError`, not `Fault` (see [image.md](image.md#errors)).

| `Fault`              | Raised by                                       |
|----------------------|-------------------------------------------------|
| `BadOpcode(op)`      | `Engine::step`, unknown opcode                  |
| `PcOutOfRange`       | Fetch past the end, or a negative jump/call target |
| `StackOverflow`      | Any push onto a full operand stack              |
| `StackUnderflow`     | Any pop from an empty operand stack             |
| `DivByZero`          | `DIV`, `MOD`                                    |
| `CallOverflow`       | `CALL`                                          |
| `CallUnderflow`      | `RET`                                           |
| `NotImplemented`     | `INVOKE_STATIC`                                 |
| `BadNative(id)`      | `INVOKE_NATIVE`                                 |
| `BadMem { ptr, len }`| `MLOAD*`, `MSTORE*`, `Context::mem`             |
| `NativeFailed`       | A native whose runtime call failed              |

## Limitations

- **Integer overflow:** `ADD`, `SUB` and `MUL` wrap (two's complement), with no error.
- **Memory:** shared with calls (see [Linear memory](#linear-memory)).
