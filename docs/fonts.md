# Built-in fonts

The device and `inkyctl` use the same [u8g2-fonts](https://github.com/Finomnis/u8g2-fonts) Rust renderer and selected U8g2 bitmap data. The registry links 12 faces from the collection. `GET /capabilities` and the MQTT capabilities topic publish their identifiers, names, actual height, ascent and descent, line height, classification, and verified sample coverage. `inkyctl fonts` also shows the upstream font names.

Nominal numbers in identifiers indicate a size class. Height in the table is the full glyph bounding box in pixels, including glyphs taller than capital A. Ascent and descent are the signed U8g2 reference metrics relative to the baseline. Line height is the baseline-to-baseline distance. Descent is negative. The newest catalog keeps `6x10` and `10x20` as aliases for `mono-12` and `mono-20`.

| Identifier | Height | Ascent | Descent | Line | Classification | U8g2 face | Verified set |
| --- | ---: | ---: | ---: | ---: | --- | --- | --- |
| [`mono-12`](../examples/fonts/mono-12.png) | 12 | 7 | -2 | 13 | Monospace | `6x12_me` | General |
| [`mono-20`](../examples/fonts/mono-20.png) | 20 | 13 | -4 | 21 | Monospace | `10x20_me` | General |
| [`sans-10`](../examples/fonts/sans-10.png) | 22 | 11 | -3 | 23 | Proportional | `helvR10_te` | General |
| [`sans-14`](../examples/fonts/sans-14.png) | 27 | 14 | -4 | 28 | Proportional | `helvR14_te` | General |
| [`sans-18`](../examples/fonts/sans-18.png) | 36 | 19 | -5 | 37 | Proportional | `helvR18_te` | General |
| [`sans-24`](../examples/fonts/sans-24.png) | 47 | 25 | -7 | 48 | Proportional | `helvR24_te` | General |
| [`sans-bold-14`](../examples/fonts/sans-bold-14.png) | 29 | 14 | -4 | 30 | Proportional bold | `helvB14_te` | General |
| [`sans-bold-18`](../examples/fonts/sans-bold-18.png) | 36 | 19 | -5 | 37 | Proportional bold | `helvB18_te` | General |
| [`numeric-24`](../examples/fonts/numeric-24.png) | 31 | 25 | -7 | 32 | Proportional numeric | `fub25_tn` | Numeric |
| [`numeric-32`](../examples/fonts/numeric-32.png) | 36 | 30 | -7 | 37 | Proportional numeric | `fub30_tn` | Numeric |
| [`numeric-48`](../examples/fonts/numeric-48.png) | 59 | 50 | -13 | 60 | Proportional numeric | `fub49_tn` | Numeric |
| [`instrument-33`](../examples/fonts/instrument-33.png) | 43 | 33 | -9 | 44 | Monospace numeric | `inr33_mn` | Numeric |

## Glyphs and layout

General coverage is printable ASCII plus verified native glyphs for `äöåÄÖÅ°€×÷µ²`. It includes common units such as `°C`, `kWh`, `m²`, and `µg`. Numeric coverage consists of digits, space, and `*+,-./:`. Put units and adjacent labels in a general-purpose face to control their size. The instrument face provides fixed-width digits for a clock or tabular readout.

Missing dashes, apostrophes, or quotes first try their ASCII equivalents. Other missing characters try a native question mark. If the face lacks the replacement, the renderer uses the small fixed font for the original glyph if available and otherwise uses its question mark. This keeps unfamiliar UTF-8 input measurable and safe. Unicode shaping and combining marks depend on the bundled bitmap glyphs. Use precomposed Nordic text for predictable layout.

The [alignment specimen](../examples/fonts/alignment.png) uses identical text in fixed and proportional fonts. Run `inkyctl font-specimens examples/fonts` to regenerate the 296 × 128 previews. Font paths, measuring, background fills, and clipping are shared with the firmware drawing pipeline.

## License and attribution

- `mono-12` and `mono-20` use the public-domain X11 Misc Fixed BDF faces. [6×12 notice](https://github.com/olikraus/u8g2/blob/761f68c0858aa370b4361d81ab8c4c452e76582e/tools/font/bdf/6x12.bdf) · [10×20 notice](https://github.com/olikraus/u8g2/blob/761f68c0858aa370b4361d81ab8c4c452e76582e/tools/font/bdf/10x20.bdf)
- The six `sans` and `sans-bold` identifiers use the Adobe and Digital Equipment Corporation X11 Helvetica bitmaps. Retain the copyright and permission notice when distributing. [X11 font license](../LICENSES/U8G2-X11-fonts.txt)
- The three `numeric` identifiers use FreeUniversal by Stephen Wilson, derived from SIL Sophia. [Upstream font attribution](https://github.com/olikraus/u8g2/wiki/fntgrpfreeuniversal)
- `instrument-33` uses Inconsolata LGC by Raph Levien, with contributions from Dimosthenis Kaponis, MihailJP and Greg Omelaenko. [Upstream font attribution](https://github.com/olikraus/u8g2/wiki/fntgrpinconsolata)

FreeUniversal and Inconsolata LGC are covered by the [SIL Open Font License 1.1](../LICENSES/OFL-1.1.txt). The Rust renderer is [MIT or Apache 2.0](../LICENSES/README.md).
