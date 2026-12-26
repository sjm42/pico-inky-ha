# Linux command-line tool

Build or install `inkyctl` using the pinned workspace dependencies.

```sh
cargo build --locked --release -p inkyctl
cargo install --locked --path cli
```

## Convert, preview, and upload

```sh
inkyctl convert photo.jpg frame.bin --fit contain --threshold 128 --dither
inkyctl preview frame.bin preview.png
inkyctl upload frame.bin --url http://inky.local
inkyctl fetch confirmed.bin --url http://inky.local
inkyctl status --url http://inky.local
inkyctl capabilities --url http://inky.local
```

PNG, JPEG, and PBM inputs are supported. `contain` centers an aspect-preserving image with a white margin. `cover` fills the screen with a centered crop. `stretch` resizes the full image independently along both axes. Alpha is composited onto white, and `--dither` adds a 4 × 4 ordered pattern. Set `INKY_URL` to use a default other than `http://inky.local`, and `INKY_TOKEN` to supply a bearer token when required.

```sh
inkyctl publish frame.bin --broker broker.local --topic inky/inky/set/bitmap
```

For broker authentication, set `INKY_MQTT_USERNAME` and `INKY_MQTT_PASSWORD`. A successful command confirms broker acknowledgement. A no-MQTT CLI build is available with `cargo install --locked --path cli --no-default-features`.

## Render and test locally

```sh
inkyctl text 'Lämpötila 21.5 °C' text.bin --large
inkyctl draw examples/drawing.json layout.bin
inkyctl preview layout.bin layout.png
inkyctl send-draw examples/drawing.json
inkyctl patterns examples/patterns
inkyctl fonts
inkyctl font-specimens examples/fonts
```

The [test patterns](../examples/patterns/) cover white, black, checkerboard, asymmetric corners, dithered gradients in both directions, and text orientation. The [font specimens](../examples/fonts/) are native-size PNGs. The same renderer and fonts run on the Pico and in the host utility.
