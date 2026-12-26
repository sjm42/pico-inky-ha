# MQTT protocol

The firmware uses MQTT 5 and works with brokers such as Mosquitto. MQTT can be enabled independently of HTTP and Home Assistant. Set `mqtt.broker` to an IPv4 address or regular DNS hostname, and set the port, credentials, topic prefix, and device ID in the [configuration](setup.md). The default root is `inky/inky`. In the table, `<root>` stands for `<topic_prefix>/<device_id>`.

| Topic | Payload | Direction | Retained |
| --- | --- | --- | --- |
| `<root>/set/bitmap` | Exactly 4,736 bytes in [packed format](http.md#packed-framebuffer) | Into device | No |
| `<root>/set/text` | Plain UTF-8, up to 255 bytes | Into device | No |
| `<root>/set/draw` | Same UTF-8 [drawing document](drawing.md) as HTTP | Into device | No |
| `<root>/set/clear` | `PRESS` | Into device | No |
| `<root>/set/refresh` | `PRESS`, full refresh of known content | Into device | No |
| `<root>/set/reboot` | `PRESS`, enabled explicitly | Into device | No |
| `<root>/availability` | `online` or `offline` | From device | Yes |
| `<root>/state` | Same JSON diagnostics as `GET /status` | From device | Yes |
| `<root>/state/text` | JSON such as `{"text":"21.5 °C"}`. Empty text represents cleared, graphical, bitmap, or unknown content | From device | Yes |
| `<root>/capabilities` | Same JSON as `GET /capabilities` | From device | Yes |
| `<root>/event/button` | `{"event_type":"A"}` or `B` or `C` | From device | No |
| `homeassistant/status` | `online` triggers discovery and current-state publication when enabled | Into device | Defined by Home Assistant |

Publish commands at QoS 1. The device uses QoS 1 for state, discovery, LWT, online availability, and button events. Its 5,632-byte MQTT packet limit leaves room for a raw frame and topic overhead. The Pico acknowledges incoming commands after validation and queue admission. A publisher’s PUBACK confirms broker receipt. It cannot reliably communicate delivery or physical refresh through the subscriber’s PUBACK. Use `<root>/state`, `mqtt_commands_rejected`, and the display refresh count to monitor results.

The Pico starts a clean session on reconnect and recreates its subscriptions. Its retained LWT publishes `offline` when the broker detects an unexpected disconnect. The firmware skips retained command replay and rejects retained commands delivered live. It tracks recent accepted packet identifiers for QoS 1 duplicate delivery and suppresses repeated identical images. Restart requires explicit enablement, a live `PRESS`, and 30 seconds of device uptime. Buttons debounce over three 10 ms samples and emit press events only while connected and enabled for that button. Local button actions work without the broker. See [button settings](settings.md#physical-buttons). Diagnostic state is published about every five seconds.

Keep the broker on a trusted network. Configure separate Pico and controller accounts when possible. Grant the Pico read access to its `set/+` filter and the configured Home Assistant birth topic, and grant write access to its state, events, capabilities, availability, and enabled discovery topics. Grant publishers access to their intended display commands. Limit reboot topic access to trusted controllers. HTTP bearer tokens apply only to HTTP.

## Examples

```sh
mosquitto_pub -h broker.local -q 1 -t inky/inky/set/bitmap -f examples/patterns/corners.bin
mosquitto_pub -h broker.local -q 1 -t inky/inky/set/text -m 'Ulkolämpötila -4.2 °C'
mosquitto_pub -h broker.local -q 1 -t inky/inky/set/draw -f examples/drawing.json
mosquitto_pub -h broker.local -q 1 -t inky/inky/set/refresh -m PRESS
mosquitto_sub -h broker.local -v -t inky/inky/availability -t inky/inky/state -t inky/inky/event/button
mosquitto_sub -h broker.local -C 1 -t inky/inky/capabilities
```

On an authenticated broker, use your Mosquitto client's credential options or a private client config file. Omit the retain option when sending any command.
