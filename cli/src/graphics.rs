use std::path::Path;

use clap::ValueEnum;
use image::{
    DynamicImage, GrayImage, ImageReader, Luma,
    imageops::{FilterType, replace},
};
use inky_core::framebuffer::{Frame, HEIGHT, WIDTH, render_text};

#[derive(Clone, Copy, ValueEnum)]
pub enum Fit {
    Contain,
    Cover,
    Stretch,
}

pub const PATTERNS: &[&str] = &[
    "white",
    "black",
    "checker",
    "corners",
    "gradient-x",
    "gradient-y",
    "orientation",
];

pub fn load(path: &Path, fit: Fit, threshold: u8, dither: bool) -> image::ImageResult<Frame> {
    let source = ImageReader::open(path)?
        .with_guessed_format()?
        .decode()?
        .into_luma_alpha8();
    let gray = GrayImage::from_fn(source.width(), source.height(), |x, y| {
        let [light, alpha] = source.get_pixel(x, y).0;
        let alpha = u16::from(alpha);
        let light = (u16::from(light) * alpha + 255 * (255 - alpha) + 127) / 255;
        Luma([light as u8])
    });
    let screen = (WIDTH as u32, HEIGHT as u32);
    let gray = DynamicImage::ImageLuma8(gray);
    let resized = match fit {
        Fit::Contain => {
            let image = gray
                .resize(screen.0, screen.1, FilterType::Triangle)
                .into_luma8();
            let x = i64::from((screen.0 - image.width()) / 2);
            let y = i64::from((screen.1 - image.height()) / 2);
            let mut canvas = GrayImage::from_pixel(screen.0, screen.1, Luma([255]));
            replace(&mut canvas, &image, x, y);
            canvas
        }
        Fit::Cover => gray
            .resize_to_fill(screen.0, screen.1, FilterType::Triangle)
            .into_luma8(),
        Fit::Stretch => gray
            .resize_exact(screen.0, screen.1, FilterType::Triangle)
            .into_luma8(),
    };
    Ok(pack(&resized, threshold, dither))
}

fn pack(gray: &GrayImage, threshold: u8, dither: bool) -> Frame {
    const BAYER: [[i16; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];
    let mut frame = Frame::WHITE;
    for (x, y, Luma([light])) in gray.enumerate_pixels() {
        let (x, y) = (x as usize, y as usize);
        let offset = if dither {
            BAYER[y % 4][x % 4] * 16 - 120
        } else {
            0
        };
        let cutoff = if dither {
            (i16::from(threshold) + offset).clamp(1, 255)
        } else {
            i16::from(threshold)
        };
        frame.set(x, y, i16::from(*light) >= cutoff);
    }
    frame
}

pub fn preview(frame: &Frame, path: &Path) -> image::ImageResult<()> {
    GrayImage::from_fn(WIDTH as u32, HEIGHT as u32, |x, y| {
        Luma([if frame.white_at(x as usize, y as usize) {
            255
        } else {
            0
        }])
    })
    .save_with_format(path, image::ImageFormat::Png)
}

pub fn pattern(name: &str) -> Option<Frame> {
    let mut frame = Frame::WHITE;
    match name {
        "white" => {}
        "black" => frame.0.fill(0),
        "checker" => {
            for y in 0..HEIGHT {
                for x in 0..WIDTH {
                    frame.set(x, y, (x / 8 + y / 8) % 2 != 0);
                }
            }
        }
        "corners" | "orientation" => {
            if name == "orientation" {
                render_text(
                    &mut frame,
                    "       TOP LEFT -> RIGHT\n\n       Inky 296 x 128\n       Nordic: åäö ÅÄÖ 21°C\n       Bottom is below",
                    false,
                    false,
                );
            }
            marker(&mut frame, 0, 0, 5, 28);
            marker(&mut frame, WIDTH - 28, 0, 28, 5);
            marker(&mut frame, 0, HEIGHT - 11, 19, 11);
            marker(&mut frame, WIDTH - 8, HEIGHT - 8, 8, 8);
        }
        "gradient-x" | "gradient-y" => {
            let gray = GrayImage::from_fn(WIDTH as u32, HEIGHT as u32, |x, y| {
                let light = if name == "gradient-x" {
                    x * 255 / (WIDTH as u32 - 1)
                } else {
                    y * 255 / (HEIGHT as u32 - 1)
                };
                Luma([light as u8])
            });
            frame = pack(&gray, 128, true);
        }
        _ => return None,
    }
    Some(frame)
}

fn marker(frame: &mut Frame, x: usize, y: usize, width: usize, height: usize) {
    for dy in 0..height {
        for dx in 0..width {
            frame.set(x + dx, y + dy, false);
        }
    }
}

pub fn font_specimens(directory: &Path) -> image::ImageResult<()> {
    use embedded_graphics::prelude::Point;
    use inky_core::fonts::{FONTS, Horizontal, TextStyle, lookup, render};

    let label = lookup("mono-12").unwrap();
    let right = |x, y| TextStyle {
        origin: Point::new(x, y),
        horizontal: Horizontal::Right,
        ..TextStyle::default()
    };
    let left = |x, y| TextStyle {
        origin: Point::new(x, y),
        ..TextStyle::default()
    };
    let center = |x, y| TextStyle {
        origin: Point::new(x, y),
        horizontal: Horizontal::Center,
        ..TextStyle::default()
    };
    for font in FONTS {
        let mut frame = Frame::WHITE;
        let info = font.info();
        render(&mut frame, label, font.id, left(6, 3));
        render(
            &mut frame,
            label,
            &format!("{} px / {} line", info.height, info.line_height),
            right(290, 3),
        );
        for x in 6..290 {
            frame.set(x, 19, false);
        }
        if font.numeric_only {
            render(&mut frame, font, "14:32", center(148, 25));
            render(
                &mut frame,
                label,
                "Lämpötila -4.2 °C   Hinta 0.18 €",
                center(148, 106),
            );
        } else {
            render(&mut frame, font, "Aa Ii Ww", left(8, 24));
            render(&mut frame, font, "Ää Öö Åå", right(288, 24));
            render(
                &mut frame,
                font,
                "-4.2 °C  0.18 €",
                center(148, 24 + info.line_height as i32),
            );
        }
        preview(&frame, &directory.join(format!("{}.png", font.id)))?;
    }
    let mut frame = Frame::WHITE;
    render(&mut frame, label, "Monospace", left(8, 6));
    render(&mut frame, label, "Proportional", right(288, 6));
    let mono = lookup("mono-20").unwrap();
    let sans = lookup("sans-14").unwrap();
    for (row, line) in ["iiii", "WWWW", "23.5 €"].iter().enumerate() {
        let y = 24 + row as i32 * 29;
        render(&mut frame, mono, line, left(8, y));
        render(&mut frame, sans, line, right(288, y));
    }
    for y in 0..HEIGHT {
        frame.set(WIDTH / 2, y, false);
    }
    preview(&frame, &directory.join("alignment.png"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use inky_core::framebuffer::FRAME_BYTES;

    #[test]
    fn patterns_have_expected_polarity_and_corner_order() {
        assert_eq!(pattern("white").unwrap().0, [0xff; FRAME_BYTES]);
        assert_eq!(pattern("black").unwrap().0, [0; FRAME_BYTES]);
        let corners = pattern("corners").unwrap();
        assert!(!corners.white_at(0, 25));
        assert!(corners.white_at(295, 25));
        assert!(!corners.white_at(8, 127));
        assert!(corners.white_at(280, 127));
        let horizontal = pattern("gradient-x").unwrap();
        assert!(!horizontal.white_at(0, 64));
        assert!(horizontal.white_at(295, 64));
        let vertical = pattern("gradient-y").unwrap();
        assert!(!vertical.white_at(148, 0));
        assert!(vertical.white_at(148, 127));
    }
}
