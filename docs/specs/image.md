# Program Image Specification

A program image is the file a host loads into a `Context`: a fixed header, the Thingcode words and the initial contents of linear memory. It is parsed by `Image::parse` in `vm-core/src/program/image.rs` and loaded by `Engine::load` (see [vm.md](vm.md#engineload)). Image files use the extension `.tcb`.

## Table of Contents

- [Layout](#layout)
- [Targets](#targets)
- [Loading](#loading)
- [Errors](#errors)
- [Versions](#versions)

## Layout

All fields are little-endian.

| Offset | Size       | Field      | Meaning                                                      |
|-------:|------------|------------|--------------------------------------------------------------|
| 0      | 4          | `magic`    | `b"TCVM"`                                                    |
| 4      | 2          | `version`  | Image format version, currently `1`                          |
| 6      | 2          | `target`   | Runtime the program is built for (see [Targets](#targets))   |
| 8      | 4          | `mem_len`  | Bytes of linear memory the program needs                     |
| 12     | 4          | `code_len` | Bytes of code, a multiple of 4                               |
| 16     | 4          | `data_len` | Bytes of initial memory, at most `mem_len`                   |
| 20     | `code_len` | code       | Thingcode words, `i32` each (see [opcode.md](opcode.md))     |
| …      | `data_len` | data       | Copied to `mem[0 .. data_len]` at load                       |

- The header is `HEADER_LEN` (20) bytes. The file ends right after the data: trailing bytes are an error.
- Execution starts at word 0 of the code.
- Constant data such as text goes in the data section instead of being written by `MSTORE` instructions at startup.

## Targets

`target` names the runtime whose specific natives (`0x8000 ..`) the program uses. Specific ids differ between runtimes, so a program built for one runtime would call the wrong natives on another.

| Value | Constant          | Runtime                                          |
|------:|-------------------|--------------------------------------------------|
| 0     | `TARGET_ANY`      | Any runtime: the program uses only common natives |
| 1     | `TARGET_THINGBOT` | `ThingbotRuntime`                                |
| 2     | `TARGET_DESKTOP`  | The ThingBlock desktop runtime                   |
| 3     | `TARGET_LINUX`    | `LinuxRuntime`                                   |

The constants are in `vm-core/src/runtime/define.rs`. Each runtime declares its own as `Runtime::TARGET`. New targets take the next free value.

## Loading

```rust
let image = Image::parse(&bytes)?;
Engine::load(&mut ctx, &runtime, &image)?;
```

`Image::parse` checks the header and splits the bytes without copying. `Engine::load` then:

1. Rejects the image if `target` is neither `TARGET_ANY` nor the runtime's `TARGET`.
2. Rejects it if `mem_len` is larger than the memory the runtime allocated.
3. Resets the registers, zeroes linear memory and copies the data section to its start.

Where the bytes come from is up to the host:

| Host                  | Source                                   |
|-----------------------|------------------------------------------|
| `vm-linux`            | The file named on the command line       |
| ThingBlock desktop    | The editor, which builds the image       |
| `vm-thingbot`         | Not yet: a flash partition is planned    |

## Errors

| `ErrorKind`              | Raised by      | When                                                        |
|--------------------------|----------------|-------------------------------------------------------------|
| `BadImage`               | `Image::parse` | Too short, wrong magic, `code_len` not a multiple of 4, `data_len > mem_len`, or the length does not match the header |
| `BadVersion(v)`          | `Image::parse` | `version` is not `1`                                        |
| `WrongTarget(t)`         | `Engine::load` | `target` is not `TARGET_ANY` or the runtime's target        |
| `MemTooSmall { need, have }` | `Engine::load` | `mem_len` is larger than the runtime's linear memory    |

A rejected image leaves the context as it was: still halted, or still holding its previous program.

## Versions

`version` changes when the layout changes. A runtime loads only the versions it knows, so an old runtime rejects a newer image instead of misreading it.
