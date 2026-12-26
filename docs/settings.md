# Device settings and side buttons

## Bearer token

The bearer token is a secret you choose for this display. There is no separate account or service to get it from. When `[http].bearer_token` is empty in `firmware/device.toml`, you can leave the web page field blank for display commands. The config endpoints need a token.

Generate a token locally with `openssl rand -hex 32`. Put the result in the private TOML file, rebuild with `./scripts/build-uf2.sh`, and flash once over USB. Use the same value in the Pico web page or as the `Authorization: Bearer <token>` header. The token grants access to settings including Wi-Fi, MQTT, and token rotation. Keep the device on a trusted LAN because HTTP sends credentials without transport encryption.

## Update settings over Wi-Fi

Open the device web page, enter the current bearer token, expand **Device settings**, and paste a JSON document. **Save and restart** posts the form to `POST /config/form` with the URL-encoded `config` field. Scripts can send the same document directly to `PUT /config`.

For example, save this as `settings.json`:

```json
{
  "buttons": {
    "a": { "action": "previous_page", "mqtt": true },
    "b": { "action": "next_page", "mqtt": true },
    "c": { "action": "refresh", "mqtt": false },
    "pages": [
      { "text": "Workshop\nSystem ready", "large": true },
      { "text": "A / B: change page\nC: full refresh" }
    ]
  }
}
```

```sh
curl -fsS -X PUT http://inky.local/config \
  -H "Authorization: Bearer $INKY_TOKEN" \
  -H 'Content-Type: application/json' --data-binary @settings.json
```

Each document replaces the **entire saved override**. Fields omitted from it use their compiled TOML settings. Keep the JSON you use so subsequent updates can include settings you changed earlier. Saving `{}` restores all compiled settings. There is no endpoint that returns saved credentials. A successful response means flash was written and verified and a restart is scheduled after display work finishes. Changes to Wi-Fi, hostname, HTTP port, or bearer token apply when the Pico comes back up.

The JSON uses the same section and field names as [device.example.toml](../firmware/device.example.toml). Use JSON strings for IPv4 addresses. To switch from a compiled static address to DHCP, include `"wifi":{"address":"","gateway":"","dns":[]}` in your override. The document limit is 3,072 UTF-8 bytes. A validation or flash error leaves the current settings usable. The last two flash sectors alternate records so an interrupted write leaves the previous complete record available.

If saved settings make the device unreachable, hold side buttons **A and C** while reconnecting power. This boots with the settings from the UF2 and keeps the saved override in flash. Once the device is reachable using the compiled credentials, submit corrected settings or `{}` to replace the saved override permanently.

## Physical buttons

Configure `buttons.a`, `buttons.b`, and `buttons.c` independently. Each takes a local `action` and an `mqtt` switch. The default local actions are A for the previous page, B for the next page, and C for full refresh. MQTT events are enabled per button by default and are published when the MQTT client is online.

| Action | Local behavior |
| --- | --- |
| `previous_page` | Select the previous local page, wrapping to the last after the first |
| `next_page` | Select the next local page, wrapping to the first after the last |
| `refresh` | Force a full refresh of the last known framebuffer |
| `clear` | Request an all-white framebuffer |
| `none` | Leave the display alone |

Configure up to eight local text pages. Every page accepts `text`, optional `large`, and optional `invert`. Text is limited to 255 decoded UTF-8 bytes per page. An empty page list disables page navigation. The Pico preserves the display on boot. From a remote image or unknown content, B selects the first page and A selects the last. A local action goes through the same bounded display queue as HTTP and MQTT drawing commands. MQTT delivery is independent of whether the local action can enter that queue.

For Home Assistant-only buttons, set `action = "none"` and leave `mqtt = true`. For offline-only buttons, choose a local action and set `mqtt = false`. Use both values to let a press change the display and also run an automation.
