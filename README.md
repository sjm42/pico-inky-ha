# pico-inky-ha

Rust firmware for the original RP2040 Raspberry Pi Pico W and the Pimoroni Pico Inky Pack (PIM634). It turns the 296 × 128 monochrome e-paper panel into a network display with native Home Assistant MQTT discovery.

- Upload packed bitmaps, submit graphical layouts, or send plain text over HTTP or MQTT.
- Compose layouts from text, shapes, icons, and progress bars. The firmware and Linux CLI share a curated U8g2 bitmap font registry.
- Discover display controls, diagnostics, and all three physical buttons in Home Assistant.
- Generate and preview images with `inkyctl`, or build a flashable UF2 with `scripts/build-uf2.sh`.

| Guide | Contents |
| --- | --- |
| [Setup and flashing](docs/setup.md) | Build, BOOTSEL, Wi-Fi, service configuration, and troubleshooting |
| [Settings and side buttons](docs/settings.md) | Bearer token, configuration over Wi-Fi, and local or MQTT button actions |
| [Hardware and architecture](docs/hardware.md) | Verified wiring, display management, resource measurements, and verification |
| [HTTP API](docs/http.md) | Endpoints, authentication, statuses, and curl examples |
| [MQTT protocol](docs/mqtt.md) | Topics, binary and JSON payloads, availability, and broker configuration |
| [Drawing API](docs/drawing.md) | JSON schema, coordinates, colors, clipping, and worked examples |
| [Fonts](docs/fonts.md) | Registry, actual metrics, character coverage, specimens, and licenses |
| [Home Assistant](docs/home-assistant.md) | Discovery, diagnostics, input events, and complete YAML automations |
| [Linux CLI](docs/cli.md) | Conversion, test patterns, previews, upload, download, and status |

The project code is [MIT licensed](LICENSE). Third-party notices are in [LICENSES](LICENSES/README.md).
