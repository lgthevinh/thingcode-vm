# thingbot-vm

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
| [Opcode spec](docs/specs/opcode.md)                           | Thingcode opcodes: operand, stack effect, behaviour, errors               |
| [Common native spec](docs/specs/native_common.md)             | Native id ranges, modules, module registry, core natives                  |
| [Connectivity native spec](docs/specs/native_connectivity.md) | Draft TCP, UDP and BLE natives                                            |
| [ThingBot native spec](docs/specs/native_thingbot.md)         | ThingBot natives for `INVOKE_NATIVE`, PCA9685 channel map                 |

## Layout

| Crate      | What                                                         |
|------------|--------------------------------------------------------------|
| `vm-core`  | `no_std` VM: engine, opcodes, natives interface, tests       |
| `vm-linux` | Linux host                                                   |
| `vm-esp32` | ThingBot host: esp-hal + embassy, PCA9685 actuators          |

## Build

Requires stable Rust.

```sh
cargo test                # vm-core tests
cargo run -p vm-linux     # Linux host, loads no program until the loader exists
```

The ESP32-C3 host is built from its own directory and needs [espflash](https://github.com/esp-rs/espflash):

```sh
rustup target add riscv32imc-unknown-none-elf
cargo install espflash --locked
cd vm-esp32
cargo run --release       # build, flash and monitor
```

## License

GPL-3.0. See [LICENSE](LICENSE).
