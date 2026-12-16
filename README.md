# thingcode-vm

A small stack-based virtual machine for ThingBot that runs Thingcode programs, written in Rust. It runs bare metal on an ESP32-C3 (WT32C3-S5) and on generic Linux.

## Table of Contents

- [Docs](#docs)
- [Layout](#layout)
- [Build](#build)
- [License](#license)

## Docs

| Doc                                                           | Covers                                                                    |
|---------------------------------------------------------------|---------------------------------------------------------------------------|
| [VM spec](docs/specs/vm.md)                                   | Engine / Context / Runtime split, lifecycle, dispatch, natives, memory, errors |
| [Image spec](docs/specs/image.md)                             | Program image: header, code, data section, targets, loading               |
| [Opcode spec](docs/specs/opcode.md)                           | Thingcode opcodes: operand, stack effect, behaviour, errors               |
| [Common native spec](docs/specs/native_common.md)             | Native id ranges, modules, module registry, core natives                  |
| [Connectivity native spec](docs/specs/native_connectivity.md) | Draft TCP, UDP and BLE natives                                            |
| [ThingBot native spec](docs/specs/native_thingbot.md)         | ThingBot natives for `INVOKE_NATIVE`, PCA9685 channel map                 |

## Layout

| Crate         | What                                                   |
|---------------|--------------------------------------------------------|
| `vm-core`     | `no_std` VM: engine, opcodes, natives interface, tests |
| `vm-linux`    | Linux host                                             |
| `vm-thingbot` | ThingBot host: esp-hal + embassy, PCA9685 actuators    |

## Build

Requires stable Rust.

```sh
cargo test                # vm-core tests
cargo run -p vm-linux -- prog.tcb   # Linux host, runs a program image
```

The ESP32-C3 host is built from its own directory and needs [espflash](https://github.com/esp-rs/espflash):

```sh
rustup target add riscv32imc-unknown-none-elf
cargo install espflash --locked
cd vm-thingbot
cargo run --release                     # build, flash firmware and partition table, monitor
espflash write-bin 0x110000 prog.tcb    # write a program image, no rebuild
```

## License

GPL-3.0. See [LICENSE](LICENSE).
