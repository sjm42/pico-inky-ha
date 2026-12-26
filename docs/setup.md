# Build, configure, and flash

Use the original Raspberry Pi Pico W with the RP2040 and the Pimoroni PIM634 Pico Inky Pack. Mount the Pack with the Pico’s pin labels aligned with the Pack. Power the assembled unit over USB.

## Configure the device

From the repository root, create a private local copy of the example configuration.

```sh
umask 077
cp -n firmware/device.example.toml firmware/device.toml
```

Set `wifi.ssid` and `wifi.password` in the TOML file. The firmware joins a 2.4 GHz WPA2-Personal network. An empty password selects an open network. An empty SSID boots with the radio and network services off. A Wi-Fi hostname can contain up to 32 lowercase letters, digits, or hyphens and must start and end with a letter or digit.

DHCP is the default. Set `wifi.address` and optionally `prefix`, `gateway`, and up to three IPv4 addresses in `dns` to use static IPv4. The subnet prefix defaults to 24 for static IPv4. Set `wifi.mdns = false` if you use a DHCP reservation or local DNS name. When mDNS is enabled, `<hostname>.local` works from clients with IPv4 multicast DNS on the same link. Assign a unique hostname to each device. The responder serves IPv4 host lookups and has no collision detection or DNS-SD service browsing.

HTTP is enabled by default. Set `http.bearer_token` to require authentication for changes and `http.allow_reboot = true` to enable authenticated HTTP reboot. Set `http.enabled = false` for MQTT-only use. See [settings and side buttons](settings.md) to choose a token and update settings over Wi-Fi.

Set `mqtt.enabled = true`, `mqtt.broker`, and a stable, broker-wide unique `mqtt.device_id` for MQTT operation. Enable `home_assistant.enabled` to publish discovery. Set `mqtt.allow_reboot = true` only if you want to authorize restart over the broker. Configure broker credentials and ACLs as described in the [MQTT guide](mqtt.md).

The panel uses full refreshes by default. After checking partial refresh on your exact pack, set `display.max_partial_refreshes` to a nonzero count. `display.min_interval_ms` sets the minimum interval between refresh starts. `display.max_draw_bytes` and `display.max_draw_elements` limit uploaded JSON drawing documents.

`firmware/device.toml` and a repository-root `env.sh` are gitignored. The compiler embeds device settings into the artifact. Keep configured ELF and UF2 files private. To build for a second device, set `INKY_CONFIG` to an absolute path to its TOML file.

## Build a UF2

Install [Rustup](https://rustup.rs/) and put Cargo on your path. The repository uses the `stable` toolchain and requests `thumbv6m-none-eabi`, rustfmt, and Clippy.

```sh
cargo install elf2uf2-rs --locked
./scripts/build-uf2.sh
```

The script generates `target/pico-inky-ha.uf2`. Cargo also writes the debug-symbol ELF to `target/thumbv6m-none-eabi/release/pico-inky-ha`. To compile without MQTT support, disable it in the TOML and run `./scripts/build-uf2.sh --no-default-features`.

For an ELF-only build, run `cargo build --release` from `firmware/` or `cargo firmware` from the repository root. Tests and CLI builds run from the root use the host target.

## Flash over USB

1. Unplug the Pico W.
2. Hold **BOOTSEL** on the Pico W while reconnecting it with a USB data cable.
3. Release **BOOTSEL** when the **RPI-RP2** drive appears.
4. Copy `target/pico-inky-ha.uf2` to **RPI-RP2**. The drive ejects and the Pico reboots on its own.

The Pico W LED turns on when the device has joined Wi-Fi and obtained IPv4 configuration. Try `curl http://inky.local/status` or use the IPv4 address shown by your DHCP server. The first status normally says `unknown` because e-paper retains its prior image through a reboot. Upload the [orientation pattern](../examples/patterns/orientation.bin) to establish a known framebuffer and verify direction and polarity.

Use BOOTSEL again to install a new version. For debug logs, attach an SWD probe and read defmt RTT from the matching ELF. The firmware uses a short hardware watchdog for executor stalls and independent timeouts for display BUSY. Loss of Wi-Fi or DHCP triggers network retry with a delay of up to 60 seconds between attempts.

## Network access

HTTP and MQTT are plaintext. Keep the device and broker on a trusted LAN or isolated IoT network. Use a broker with ACLs, configure a bearer token for HTTP writes, and avoid exposing the device directly to the public internet.
