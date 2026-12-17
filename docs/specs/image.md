# Program Image Specification

A program image is the file a host loads into a `Context`: a fixed header, the Thingcode words and the initial contents of linear memory. It is parsed by `Image::parse` in `vm-core/src/program/image.rs` and loaded by `Context::new` (see [vm.md](vm.md#contextnew)). Image files use the extension `.tcb`.

## Table of Contents

- [Layout](#layout)
- [Targets](#targets)
- [Loading](#loading)
  - [Reading from storage](#reading-from-storage)
  - [Flash partition](#flash-partition)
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
| 2     | `TARGET_NEO`      | The ThingBlock Neo desktop runtime               |
| 3     | `TARGET_LINUX`    | `LinuxRuntime`                                   |

The constants are in `vm-core/src/runtime/define.rs`. Each runtime declares its own as `Runtime::TARGET`. New targets take the next free value.

## Loading

```rust
let image = Image::parse(&bytes)?;
let ctx = Context::new(memory.reborrow(), &runtime, &image)?;
```

`Image::parse` checks the header and splits the bytes without copying. `Image::len` reads the total length from the 20-byte header alone, for loaders that read an image in pieces. `Context::new` then:

1. Rejects the image if `target` is neither `TARGET_ANY` nor the runtime's `TARGET`.
2. Rejects it if `mem_len` is larger than the memory the runtime allocated.
3. Builds the context with zeroed registers, zeroes linear memory and copies the data section to its start.

### Reading from storage

A host whose image sits in block storage (flash, an SD card) implements `Loader::read` and calls `Loader::load` instead of reading the bytes itself:

```rust
pub trait Loader {
    type Error;
    fn read(&mut self, offset: u32, buf: &mut [u8]) -> Result<(), Self::Error>;
    fn load<'b>(&mut self, buf: &'b mut [u8]) -> Result<Image<'b>, LoadError<Self::Error>>; // provided
}
```

`load` is a provided method: it reads the header at offset 0, sizes the image with `Image::len`, then reads only that many bytes into `buf` and parses them with `Image::parse`. The returned `Image` borrows `buf`. It fails with:

| `LoadError`              | When                                                  |
|--------------------------|-------------------------------------------------------|
| `Loader(e)`              | `Loader::read` failed with `e`                        |
| `Image(e)`               | An `ImageError`: the image is invalid, or `TooLarge`  |

The returned image then goes to `Context::new`. The code is in `vm-core/src/program/loader.rs`.

Where the bytes come from is up to the host:

| Host                  | Source                                   |
|-----------------------|------------------------------------------|
| `vm-linux`            | The file named on the command line       |
| ThingBlock desktop    | The editor, which builds the image       |
| `vm-thingbot`         | The `thingcode` flash partition, read into RAM at boot (see [Flash partition](#flash-partition)) |

### Flash partition

`vm-thingbot` keeps one image in a data partition labelled `thingcode`, defined in `vm-thingbot/partitions.csv`:

| Partition   | Type | Subtype     | Offset     | Size       |
|-------------|------|-------------|-----------:|-----------:|
| `nvs`       | data | `nvs`       | `0x9000`   | `0x6000`   |
| `phy_init`  | data | `phy`       | `0xf000`   | `0x1000`   |
| `factory`   | app  | `factory`   | `0x10000`  | `0x100000` |
| `thingcode` | data | `undefined` | `0x110000` | `0x10000`  |

- The cargo runner flashes this table with the firmware (`--partition-table partitions.csv`).
- A program is written without rebuilding the firmware: `espflash write-bin 0x110000 prog.tcb`.
- At boot, `vm-thingbot/src/program.rs` finds the partition by label, implements `Loader` for it, and calls its `load` with a 16 KB static buffer. An image larger than 16 KB is rejected with `TooLarge`. A missing partition is `Loader(Invalid)`.
- Erased flash reads as `0xFF`, so with no program written the header fails with `BadImage`: ThingBot logs `no program` and idles.
- The subtype is `undefined` because `esp-bootloader-esp-idf` cannot read custom data subtypes.

## Errors

Load errors are `ImageError`, in `vm-core/src/program/error.rs`, separate from the runtime faults in `Fault`: they happen before the program runs, so they have no pc. `ImageError` implements `Display`.

| `ImageError`             | Raised by      | When                                                        |
|--------------------------|----------------|-------------------------------------------------------------|
| `BadImage`               | `Image::parse` | Too short, wrong magic, `code_len` not a multiple of 4, `data_len > mem_len`, or the length does not match the header |
| `BadVersion(v)`          | `Image::parse` | `version` is not `1`                                        |
| `WrongTarget(t)`         | `Context::new` | `target` is not `TARGET_ANY` or the runtime's target        |
| `MemTooSmall { need, have }` | `Context::new` | `mem_len` is larger than the runtime's linear memory    |
| `TooLarge { need, have }` | `Loader::load` | The image is `need` bytes, the buffer holds only `have`     |

A rejected image creates no context, and the borrowed memory is free again for the next one.

## Versions

`version` changes when the layout changes. A runtime loads only the versions it knows, so an old runtime rejects a newer image instead of misreading it.
