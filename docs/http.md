# HTTP API

Use `http://inky.local` or the device's IPv4 address and configured port. The root page shows diagnostics and can send text, upload raw bitmaps, clear the screen, and request a full refresh.

| Method and path | Request | Success |
| --- | --- | --- |
| `GET /` | Empty | `200` embedded web page |
| `GET /status` | Empty | `200` JSON diagnostics |
| `GET /capabilities` | Empty | `200` JSON capabilities and font metadata |
| `GET /display` | Empty | `200` the last confirmed full framebuffer as `application/octet-stream` |
| `PUT /display` | Exactly 4,736 raw bytes, `application/octet-stream` | `202` |
| `POST /text` | UTF-8 JSON with `text`, optional `large` and `invert`, `application/json` | `202` |
| `POST /draw` | A UTF-8 [drawing document](drawing.md), `application/json` | `202` |
| `POST /clear` | Empty | `202` |
| `POST /refresh` | Empty | `202` requests a full refresh of the current content |
| `PUT /config` | [JSON settings overrides](settings.md), current bearer token | `202` saves settings and schedules restart |
| `POST /config/form` | URL-encoded `config` JSON field, current bearer token | `202` saves settings and schedules restart |
| `POST /reboot` | Empty, requires enablement and bearer token | `202` schedules a restart after current and queued display work |

A `202` acknowledges acceptance. Poll `/status` for the queue, refresh counter, last successful refresh time, and most recent error. It also reports `local_page` as a one-based index or null, `local_page_count`, and `configuration_writes_enabled`. An identical image can complete without a physical refresh. A read during a refresh returns the previous confirmed framebuffer if one is known. A panel error invalidates that copy until the next successful update.

The server requires `Content-Length` for uploads and accepts up to 2,048 bytes of text JSON with up to 255 decoded UTF-8 bytes of text. Draw limits come from `/capabilities`, with defaults of 4,096 document bytes and 32 elements. Truncated bodies, malformed UTF-8 or JSON, invalid lengths, unsupported versions, and invalid commands receive `400`. A missing length receives `411`, oversized input `413`, an unsupported content type `415`, an unknown route `404`, and an unsupported method `405`. Transfer encodings such as chunked uploads are rejected. Responses are served on connections that close after one request.

`409` indicates an unknown framebuffer, or a duplicate HTTP restart request. `503` indicates that the single pending display slot is occupied or a restart is pending. Retry a queued display submission after inspecting status. A failed preceding update can leave a queued full refresh without known content to repeat.

Set `http.bearer_token` to require `Authorization: Bearer <token>` for all writes. Missing or invalid authentication receives `401`. HTTP restart is disabled by default and always requires a configured token. The API also rejects browser writes with a mismatched Origin. HTTP is plaintext and intended for trusted or isolated local networks.

## Examples

```sh
curl -fsS http://inky.local/status
curl -fsS http://inky.local/capabilities
curl -fsS -X PUT -H 'Content-Type: application/octet-stream' \
  --data-binary @examples/patterns/orientation.bin http://inky.local/display
curl -fsS http://inky.local/display -o confirmed.bin
curl -fsS -H 'Content-Type: application/json' \
  --data-binary '{"text":"Helsinki\n21.5 °C · 0.18 €","large":true}' http://inky.local/text
curl -fsS -H 'Content-Type: application/json' \
  --data-binary @examples/drawing.json http://inky.local/draw
curl -fsS -X POST http://inky.local/refresh
```

For settings updates and token setup, see [device settings](settings.md).

For protected writes, add `-H "Authorization: Bearer $INKY_TOKEN"` to the curl command.

## Packed framebuffer

The HTTP and MQTT bitmap payloads are identical. Use 296 × 128 pixels in top-to-bottom, row-major order. Each row has 37 bytes and starts at a byte boundary. Bit 7 is the leftmost pixel in each byte. A bit of 1 is white. A bit of 0 is black. The complete payload is 4,736 bytes and has no header or metadata.
