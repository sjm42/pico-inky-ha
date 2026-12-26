# Hardware and verification

## Pico Inky Pack wiring

| Signal | RP2040 GPIO | Firmware use |
| --- | --- | --- |
| SPI0 MISO | GP16 | Unused by this write-only panel driver |
| SPI0 CS | GP17 | Active-low chip select |
| SPI0 SCK | GP18 | 12 MHz |
| SPI0 MOSI | GP19 | Display command and data bytes |
| Data/command | GP20 | Low for command, high for data |
| Reset | GP21 | Active low |
| BUSY | GP26 | Active low, pull-up |
| Button A | GP12 | Active low, pull-up |
| Button B | GP13 | Active low, pull-up |
| Button C | GP14 | Active low, pull-up |

Pimoroni’s application demo and MicroPython sources define these assignments. Its UC8151 driver uses no dedicated MISO line when writing to the panel. The upstream Rust driver’s Pico Inky Pack example shows GP16 as the conventional SPI0 MISO pin. The Pico W radio uses its onboard CYW43439 connections on GP23, GP24, GP25, and GP29 separately from the Pack.

[Pimoroni Inky Pack demo](https://github.com/pimoroni/pimoroni-pico/blob/536ba404f6f576cd177ffbda295e01af839d9e7a/examples/inky_pack/inky_pack_demo.cpp) · [Pimoroni button example](https://github.com/pimoroni/pimoroni-pico/blob/536ba404f6f576cd177ffbda295e01af839d9e7a/micropython/examples/pico_inky/clock.py) · [Pimoroni controller driver](https://github.com/pimoroni/pimoroni-pico/blob/536ba404f6f576cd177ffbda295e01af839d9e7a/drivers/uc8151/uc8151.cpp) · [Upstream Rust UC8151 driver](https://github.com/9names/uc8151-rs/tree/69954cbd1ec2a440067bb44f159eb0bd858e1f7f)

## Design

`inky-core` is the shared `no_std` library. It defines bitmap packing, drawing and fonts, protocol validation, update planning, capabilities, and discovery payloads. The firmware runs a single-core Embassy executor and uses statically allocated storage for its sockets, display state, and MQTT packets. The Linux utility uses the same framebuffer and drawing code.

Only the display task owns the SPI peripheral. HTTP and MQTT hand off to one pending slot. A complete valid drawing is rendered into the working framebuffer before refresh, yielding between primitives. The panel driver converts the canonical row-major framebuffer into the UC8151’s vertical banks during transfer, using a small DMA block. The panel uses its built-in waveform. BUSY waits yield to other tasks and time out after 12 seconds per operation. The driver powers down the high-voltage supply after updating. A boot or network outage never initiates a display refresh on its own.

The 0.3 UC8151 upstream source already has embedded-hal 1.0 and async SPI, but lacks bounded BUSY waits and uses a controller-format framebuffer internally. The firmware uses a small adaptation with checked power sequencing and column packing. The adaptation follows the Pimoroni register sequence, including the default white-bit polarity. Default builds use only full-refresh waveforms. The optional partial mode limits the controller window to changed pixels and aligns the native vertical window to whole banks. A configured count of partials, a large dirty area, a forced refresh, or unknown prior contents selects full refresh. Partial mode uses the controller’s OTP waveform and is not guaranteed to be a fast or flash-free update. Validate it on the actual pack.

The locked software stack uses Embassy RP 0.10.0, Embassy Executor 0.10.0, Embassy Net 0.9.1, Embassy Time 0.5.2, CYW43 0.7.0, CYW43 PIO 0.10.0, picoserve 0.21.0, embedded-graphics 0.8.2, heapless 0.9.4, rust-mqtt 0.6.0 with MQTT 5 and a bounded bump buffer, and u8g2-fonts 0.9.1 with embedded-graphics-core 0.4. The RP2040 linker asserts that the 256-byte bootloader begins at `0x10000000`.

## Resource measurements

The following release ELF measurements use the same test configuration with HTTP, MQTT, discovery, and mDNS enabled on the original `thumbv6m-none-eabi` target. Flash is the sum of loadable text, read-only data, the bootloader, and initial values for writable data. Static SRAM includes `.data`, `.bss`, and `.uninit`. KiB uses 1,024 bytes.

| Build | Flash | Static SRAM |
| --- | ---: | ---: |
| Before the enhanced font registry and layout | 517,424 B | 108,160 B |
| Enhanced registry and layout | 620,184 B | 121,344 B |
| Font enhancement increase | 102,760 B (100.4 KiB) | 13,184 B (12.9 KiB) |
| Side-button pages and Wi-Fi settings updates enabled | 659,228 B | 118,688 B |

The final build reserves 8 KiB at the end of flash for settings, leaving about 1.36 MiB of application flash and 148.1 KiB of SRAM before runtime stack usage. The 231,077-byte CYW43439 radio firmware is included in flash. Major SRAM users include the two HTTP tasks with their input and TCP buffers, the radio state and runner, the display mailbox and its working framebuffer, and the MQTT task with its 5,632-byte packet arena. The twelve compressed font faces reside in read-only flash. Text layout uses bounded working state and no heap. Peak stack high-water usage has not been measured.

To reproduce the measurements, build with and without `mqtt.enabled` as desired and run `arm-none-eabi-size -A target/thumbv6m-none-eabi/release/pico-inky-ha`. Enabling or disabling services in compile-time TOML changes the size because release optimization can omit disabled code and task storage. The compiled UF2 file size includes per-block UF2 metadata and does not equal occupied flash.

## Verification

Run the following checks from the repository root.

```sh
cargo fmt --all -- --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo clippy --locked -p pico-inky-ha --target thumbv6m-none-eabi -- -D warnings
./scripts/build-uf2.sh
```

The host tests cover canonical packing, controller coordinates, redundant refresh planning, protocol validation, drawing order and clipping, Nordic and euro glyph coverage, alignment, measurement, fallback, capabilities, HA discovery, and bitmap patterns.

The connected Pico W booted the baseline and font-enabled UF2 files, joined the 2.4 GHz network by DHCP, and resolved as `inky.local` by mDNS. The baseline completed a raw orientation bitmap refresh and returned the exact uploaded bytes. The updated firmware advertised all 12 fonts and reported an unknown framebuffer after reboot. It accepted a mixed-font `POST /draw`, completed the panel BUSY sequence, and returned bytes identical to the CLI render of the same document. It suppressed a repeated drawing, rejected an unknown font and disabled HTTP restart, and completed a forced full refresh.

The CLI transferred a byte-identical packed frame at QoS 1 through a local Mosquitto 2.0.18 broker. The Home Assistant YAML parsed, and all six dashboard payload templates were rendered with sample data and accepted by the shared drawing parser. On the Pico W, the settings API rejected unauthenticated and malformed requests. An authenticated JSON settings update persisted across a restart, and the web form endpoint restored the compiled settings across a second restart. Check physical corner placement, polarity, and ghosting directly on the panel. Partial refresh, interrupted-access-point recovery, and physical button actions and events against a live Home Assistant instance remain hardware verification items.
