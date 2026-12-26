# Third-party notices

The project’s own code uses the [MIT license](../LICENSE). The locked Rust dependencies each keep their upstream licenses.

- [Pimoroni and 9names UC8151 driver notice](UC8151-MIT.txt). The firmware panel register sequence derives from their MIT-licensed drivers.
- [CYW43439 radio firmware and calibration license](../firmware/radio/LICENSE-permissive-binary-license-1.0.txt). The packaged radio files were taken from the [Embassy CYW43 firmware directory at a pinned revision](https://github.com/embassy-rs/embassy/tree/33f4acec54aa22dc92d65ddca4a5101f02f2a510/cyw43-firmware).
- [u8g2-fonts renderer MIT](U8G2-FONTS-MIT.txt) and [Apache 2.0](U8G2-FONTS-APACHE-2.0.txt) licenses.
- [Adobe and Digital Equipment Corporation X11 font notice](U8G2-X11-fonts.txt) for the proportional Helvetica bitmaps.
- [SIL Open Font License 1.1](OFL-1.1.txt) for the numeric FreeUniversal and Inconsolata LGC font data and its previews. FreeUniversal © Stephen Wilson, 2009, based on SIL Sophia © SIL International, 1994–2008. Inconsolata LGC derives from Inconsolata by Raph Levien, © 2006. Greek work © Dimosthenis Kaponis, 2010–2012. Cyrillic work © MihailJP, 2012. Additional glyph modifications by Greg Omelaenko.
- The two Misc Fixed fonts declare public-domain status in the [6×12](https://github.com/olikraus/u8g2/blob/761f68c0858aa370b4361d81ab8c4c452e76582e/tools/font/bdf/6x12.bdf) and [10×20](https://github.com/olikraus/u8g2/blob/761f68c0858aa370b4361d81ab8c4c452e76582e/tools/font/bdf/10x20.bdf) BDF headers.

See the [font guide](../docs/fonts.md) for the relationship between stable identifiers and individual fonts.
