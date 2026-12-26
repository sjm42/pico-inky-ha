use core::convert::Infallible;

use embedded_graphics::{draw_target::DrawTarget, pixelcolor::BinaryColor, prelude::*};

pub const WIDTH: usize = 296;
pub const HEIGHT: usize = 128;
pub const STRIDE: usize = WIDTH / 8;
pub const FRAME_BYTES: usize = STRIDE * HEIGHT;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Frame(pub [u8; FRAME_BYTES]);

impl Frame {
    pub const WHITE: Self = Self([0xff; FRAME_BYTES]);

    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        Some(Self(bytes.try_into().ok()?))
    }

    pub fn white_at(&self, x: usize, y: usize) -> bool {
        self.0[y * STRIDE + x / 8] & (0x80 >> (x % 8)) != 0
    }

    pub fn set(&mut self, x: usize, y: usize, white: bool) {
        let byte = &mut self.0[y * STRIDE + x / 8];
        let mask = 0x80 >> (x % 8);
        if white {
            *byte |= mask;
        } else {
            *byte &= !mask;
        }
    }

    /// The UC8151 scans columns, with the top pixel in each vertical bank at bit 7.
    pub fn native_byte(&self, x: usize, bank: usize) -> u8 {
        let mut byte = 0;
        for offset in 0..8 {
            byte = (byte << 1) | u8::from(self.white_at(x, bank * 8 + offset));
        }
        byte
    }
}

impl OriginDimensions for Frame {
    fn size(&self) -> Size {
        Size::new(WIDTH as u32, HEIGHT as u32)
    }
}

impl DrawTarget for Frame {
    type Color = BinaryColor;
    type Error = Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Infallible>
    where
        I: IntoIterator<Item = Pixel<BinaryColor>>,
    {
        for Pixel(point, color) in pixels {
            let (x, y) = (point.x as usize, point.y as usize);
            if x < WIDTH && y < HEIGHT {
                self.set(x, y, color == BinaryColor::On);
            }
        }
        Ok(())
    }
}

pub fn render_text(frame: &mut Frame, text: &str, large: bool, invert: bool) {
    use crate::fonts::{self, Ink, TextStyle};
    frame.0.fill(if invert { 0 } else { 0xff });
    let font = fonts::lookup(if large { "mono-20" } else { "mono-12" }).unwrap();
    fonts::render(
        frame,
        font,
        text,
        TextStyle {
            origin: Point::new(4, 4),
            width: Some(WIDTH as u32 - 8),
            height: Some(HEIGHT as u32 - 8),
            wrap: true,
            color: if invert { Ink::White } else { Ink::Black },
            ..TextStyle::default()
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_bits_and_row_stride() {
        let mut frame = Frame::WHITE;
        frame.set(0, 0, false);
        frame.set(7, 0, false);
        frame.set(8, 0, false);
        frame.set(295, 1, false);
        assert_eq!(frame.0.len(), 4736);
        assert_eq!(&frame.0[..2], &[0x7e, 0x7f]);
        assert_eq!(frame.0[2 * STRIDE - 1], 0xfe);
        assert!(frame.white_at(6, 0));
        assert!(Frame::from_bytes(&frame.0[..4735]).is_none());
    }

    #[test]
    fn controller_columns_keep_orientation_and_polarity() {
        let mut frame = Frame::WHITE;
        frame.set(0, 0, false);
        frame.set(295, 127, false);
        frame.set(19, 13, false);
        assert_eq!(frame.native_byte(0, 0), 0x7f);
        assert_eq!(frame.native_byte(295, 15), 0xfe);
        assert_eq!(frame.native_byte(19, 1), 0xfb);
        assert_eq!(frame.native_byte(13, 1), 0xff);
    }

    #[test]
    fn text_wraps_and_honors_explicit_lines() {
        let mut frame = Frame::WHITE;
        let long = "ABCDEFGHIJKLMNOPQRSTUVWXYZABCDEFGHIJKLMNOPQRSTUVWXY";
        render_text(&mut frame, long, false, false);
        assert!(frame.0[4 * STRIDE..14 * STRIDE].iter().any(|b| *b != 0xff));
        assert!(frame.0[16 * STRIDE..26 * STRIDE].iter().any(|b| *b != 0xff));
        render_text(&mut frame, "A\n\nB", false, false);
        assert!(frame.0[16 * STRIDE..26 * STRIDE].iter().all(|b| *b == 0xff));
        assert!(frame.0[28 * STRIDE..38 * STRIDE].iter().any(|b| *b != 0xff));
    }
}
