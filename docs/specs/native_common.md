# Common Native Specification

Natives with the same id and behaviour on every runtime, called with [`INVOKE_NATIVE id`](opcode.md#invoke_native). Runtime-specific natives are specified per runtime, e.g. [native_thingbot.md](native_thingbot.md) for ThingBot. How a runtime provides natives is described in [vm.md](vm.md#natives).

## Table of Contents

- [Id ranges](#id-ranges)
- [Modules](#modules)
- [Module registry](#module-registry)
- [Core](#core)
  - [STDIO](#stdio)
- [Adding a common native](#adding-a-common-native)

## Id ranges

Native ids are 16-bit, `0x0000 .. 0xFFFF`, split in two halves by bit 15:

| Range              | Kind     | Meaning                                                         |
|--------------------|----------|-----------------------------------------------------------------|
| `0x0000 .. 0x7FFF` | Common   | Same id and behaviour on every runtime that provides it         |
| `0x8000 .. 0xFFFF` | Specific | Defined by one runtime, a program using them needs that runtime |

The common half is divided by category:

| Range              | Category     | Modules        | Provided by                          |
|--------------------|--------------|----------------|--------------------------------------|
| `0x0000 .. 0x0FFF` | Core         | `0x00 .. 0x0F` | Every runtime                        |
| `0x1000 .. 0x1FFF` | Connectivity | `0x10 .. 0x1F` | Runtimes with the hardware, optional |
| `0x2000 .. 0x7FFF` | Unassigned   | `0x20 .. 0x7F` | -                                    |

`NATIVE_SPECIFIC_BASE` (`0x8000`) and `NATIVE_ID_MAX` (`0xFFFF`) are defined in `vm-core/src/runtime/define.rs`.

- A program that uses only core natives runs on any runtime.
- Specific ids are not unique across runtimes: `0x8000` on one runtime and `0x8000` on another can be different functions. An image names the runtime it was built for, and `Engine::load` rejects it on any other (see [image.md](image.md#targets)).

## Modules

A module is a group of related natives that takes one 256-id block. Its id is the high byte of its native ids:

```
native id = module id << 8 | index
```

- A runtime provides a module completely or not at all. Calling a native of a module the runtime does not provide halts with `bad native id`.
- Each module defines what its natives push. The result convention of the connectivity modules applies to those modules only.
- Modules only grow: an existing id never changes its number or behaviour, and new natives take the next free index. A breaking change gets a new module id.

Each runtime dispatches ids in its own `Runtime::invoke`, so a module is added by matching its id range there.

## Module registry

| Module | Ids                | Name    | Category     | Spec                                                 |
|-------:|--------------------|---------|--------------|------------------------------------------------------|
| `0x00` | `0x0000 .. 0x00FF` | `STDIO` | Core         | [Core](#core)                                        |
| `0x10` | `0x1000 .. 0x10FF` | `TCP`   | Connectivity | [native_connectivity.md](native_connectivity.md#tcp) |
| `0x11` | `0x1100 .. 0x11FF` | `UDP`   | Connectivity | [native_connectivity.md](native_connectivity.md#udp) |
| `0x12` | `0x1200 .. 0x12FF` | `BLE`   | Connectivity | [native_connectivity.md](native_connectivity.md#ble) |

## Core

### STDIO

Lines of text between the program and the host. Ids are constants in `vm-core/src/runtime/define.rs`, shared by every runtime.

|       Id | Name        | Stack effect       | Does                                                                                                                      |
|---------:|-------------|--------------------|---------------------------------------------------------------------------------------------------------------------------|
| `0x0000` | `PRINT_INT` | `( n -- )`         | Prints `n` as a line                                                                                                      |
| `0x0001` | `PRINT_STR` | `( ptr len -- )`   | Prints the bytes `mem[ptr .. ptr + len]` as a line                                                                        |
| `0x0002` | `READ_STR`  | `( ptr len -- r )` | Writes the next input line at `ptr`, cut to `len` bytes; `r` is its length, or `ERR_AGAIN` (`-2`) when no line is waiting |

- A buffer outside linear memory, or a negative `len`, halts with `BadMem`.
- `READ_STR` never blocks: a program polls it with `WAIT` in between (see [Polling](native_connectivity.md#polling)). `ERR_AGAIN` has the same value as in the connectivity modules.
- Where a line goes and comes from is up to the runtime:

| Runtime           | Print                   | Input                                    |
|-------------------|-------------------------|------------------------------------------|
| `ThingbotRuntime` | `info!` log over serial | None yet, `READ_STR` returns `ERR_AGAIN` |
| `LinuxRuntime`    | stdout                  | None yet, `READ_STR` returns `ERR_AGAIN` |

## Adding a common native

1. Agree on its id, stack effect and behaviour for all runtimes. Add it to its module's spec at the next free index, or register a new module in [Module registry](#module-registry).
2. Implement it in every runtime that provides the module. On ThingBot, add its arm to `Runtime::invoke` in `vm-thingbot/src/runtime.rs`.
