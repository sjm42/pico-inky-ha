# Home Assistant

Set up Home Assistant’s standard **MQTT** integration against the same broker as the Pico. In the Pico TOML, enable `mqtt.enabled` and `home_assistant.enabled`. Keep discovery enabled in Home Assistant. The firmware publishes retained single-component discovery with the configured prefix, by default `homeassistant`, and republishes discovery, capabilities, and state on an `online` announcement on the birth topic.

With the default ID `inky`, discovery creates one device with text control, clear and full-refresh buttons, and diagnostic sensors for RSSI, uptime, IP, firmware, refresh count, last successful refresh time since boot, display state, and errors. The display-status sensor carries capabilities, including dimensions, primitives, font metrics and drawing limits, as MQTT JSON attributes. Use the HA entity registry to check the assigned entity IDs. For example, the physical inputs share `event.inky_buttons`, with `event_type` equal to `A`, `B`, or `C`. The optional restart entity appears only when enabled. Each button can also have a [local action](settings.md#physical-buttons), and you can turn MQTT events on or off per button.

## Automations

[Copy the complete automation examples](../examples/home-assistant-automations.yaml) into `automations.yaml`, or paste an individual automation into the YAML editor. Change the device topic, button entity ID, and indoor/outdoor sensor IDs to match your installation. Enable the examples you intend to use together. Each complete drawing replaces the prior image, so several periodic automations can overwrite one another.

- **Temperature dashboard** refreshes two sensor readings every ten minutes with a bold heading, large numbers, and separate units.
- **Clock and date** uses Home Assistant’s local time and runs every five minutes.
- **Electricity prices** accepts current and next values in cents per kWh.
- **Resource bar chart** draws three percentages.
- **Connectivity status** draws network and server states with icons.
- **Notification card** responds to the `inky_notification` event. Send `title` and `message` event data from Developer Tools → Events.
- **Physical button** creates a standard Home Assistant notification when A is pressed.

The message-driven dashboards can be tried with these example inputs.

```sh
mosquitto_pub -h broker.local -t home/energy/electricity/price -m '{"current":9.2,"next":-1.4}'
mosquitto_pub -h broker.local -t home/metrics/chart -m '{"cpu":26,"ram":68,"disk":42}'
mosquitto_pub -h broker.local -t home/servers/status -m '{"network":true,"server":false}'
```

Use the [CLI's PNG preview](cli.md) if you need an image for a Home Assistant dashboard. The raw display topic contains a packed bitmap. An MQTT image entity needs an actual image encoding such as PNG. Any preview publishing workflow must convert the framebuffer before publishing it to that separate image topic.

Changing a device ID or turning discovery off can leave its previous discovery topics on the broker. Clear those topics with a retained empty payload, or remove the old device and clear its discovery topics via your broker tools. Keep device IDs unique and stable.

[MQTT Discovery](https://www.home-assistant.io/integrations/mqtt/#mqtt-discovery) · [MQTT text](https://www.home-assistant.io/integrations/text.mqtt/) · [MQTT button](https://www.home-assistant.io/integrations/button.mqtt/) · [MQTT event](https://www.home-assistant.io/integrations/event.mqtt/) · [MQTT sensor](https://www.home-assistant.io/integrations/sensor.mqtt/)
