# JSON drawing API

Send one UTF-8 JSON document to `POST /draw` or to the MQTT topic `<root>/set/draw`. The two interfaces use the same format, validation, and renderer. The display is 296 × 128. Coordinates are in pixels, with `(0, 0)` at the upper-left corner and positive Y downward.

Each document sets a black or white `background` and an ordered `elements` array. The optional `version` defaults to 1. Later elements paint over earlier elements. Rendering happens in an off-screen framebuffer and the display refresh begins only after the whole image is ready. A rejected document leaves the existing image intact. The default limits are 4,096 UTF-8 bytes and 32 elements. Read `/capabilities` or the retained MQTT capabilities topic for the configured limits.

```json
{
  "version": 1,
  "background": "white",
  "elements": [
    {"type":"text","x":8,"y":3,"font":"sans-bold-14","text":"Outdoor temperature"},
    {"type":"text","x":8,"y":33,"font":"numeric-48","text":"-4.2"},
    {"type":"text","x":180,"y":52,"font":"sans-18","text":"°C"},
    {"type":"line","x1":8,"y1":100,"x2":288,"y2":100},
    {"type":"text","x":8,"y":103,"font":"mono-12","text":"Updated 14:32 · €0.18"}
  ]
}
```

[Download another example](../examples/drawing.json).

## Primitives

Every element accepts `color` as `black`, `white`, or `invert`. The default is black. Inversion toggles the underlying pixels covered by that element.

| `type` | Required fields | Optional fields and defaults |
| --- | --- | --- |
| `text` | `x`, `y`, `text` | The [text options](#placing-text) below |
| `line` | `x1`, `y1`, `x2`, `y2` | `stroke` 1 |
| `rectangle` | `x`, `y`, `width`, `height` | `filled` false, `stroke` 1 |
| `circle` | `x`, `y`, `diameter` | `filled` false, `stroke` 1 |
| `icon` | `x`, `y`, `name` | `scale` 1. Icons are `wifi`, `thermometer`, `bolt`, `check`, and `warning` |
| `progress` | `x`, `y`, `width`, `height`, `value` | One-pixel outline and interior filled from left to right. Value is an integer from 0 to 100 |

For a rectangle, circle, icon, or progress bar, X and Y are the upper-left corner of the extent. Stroke widths are 1–8 pixels and icon or text scale is an integer from 1 to 4. Width and height must be positive and no larger than the screen on their respective axes. Progress width and height must be at least three. Coordinates may extend offscreen from -295 through 295 on X and -127 through 127 on Y. Drawing is clipped to the panel. Version 1 also accepts older documents using elements such as `{"line":{…}}`. Use a consistent element format within one document.

## Placing text

| Field | Default | Meaning |
| --- | --- | --- |
| `font` | `6x10` | Registry identifier. This alias resolves to `mono-12`. `10x20` resolves to `mono-20` |
| `text` | Required | Up to 96 UTF-8 bytes per element. A newline starts a new line |
| `align` | `left` | `left`, `center`, or `right` |
| `valign` | `top` | `top`, `center`, or `bottom` |
| `background` | Transparent | Optional `black` or `white` fill behind the laid-out text |
| `width` | Measured | Optional horizontal clipping box width |
| `height` | Measured | Optional vertical clipping box height |
| `wrap` | `false` | Wrap at spaces when possible, and at glyph boundaries otherwise. Requires `width` |
| `scale` | `1` | Integer pixel scaling from 1 to 4. For large type, start with a native larger font |

With no width or height, `x` and `y` anchor the text block according to `align` and `valign`. When a dimension is supplied, the corresponding coordinate is the box’s left or top and alignment happens within that dimension. The renderer measures actual glyph advances and side bearings before aligning or wrapping text. The top of the line box includes room for accents, so capitals may start below that edge. Opaque background covers the box, or the measured text block on axes with no explicit size. All lines share the same alignment. Text that extends past the box is clipped.

General-purpose fonts contain the Nordic characters, degree and euro signs. Unsupported characters are rendered with the documented [font fallback](fonts.md#glyphs-and-layout). Draw elements accept natural UTF-8 text, including escaped JSON Unicode.

The firmware returns `400` for invalid commands, including unknown font names and invalid element parameters, `413` for oversized documents, and `503` if the display queue is full. MQTT rejection increments `mqtt_commands_rejected` in diagnostic state. Use [the CLI](cli.md) to render and preview the same document locally. Use raw bitmap upload if your layout needs graphics that are outside the drawing protocol.
