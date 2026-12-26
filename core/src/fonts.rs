use embedded_graphics::{
    pixelcolor::BinaryColor,
    prelude::*,
    primitives::{PrimitiveStyle, Rectangle},
};
use serde::Serialize;
use u8g2_fonts::{
    FontRenderer, fonts as defs,
    types::{FontColor, RenderedDimensions, VerticalPosition},
};

pub struct Font {
    pub id: &'static str,
    pub name: &'static str,
    pub source: &'static str,
    pub monospace: bool,
    pub numeric_only: bool,
    renderer: FontRenderer,
}

macro_rules! face {
    ($id:literal, $name:literal, $source:ident, $mono:expr, $numeric:expr) => {
        Font {
            id: $id,
            name: $name,
            source: stringify!($source),
            monospace: $mono,
            numeric_only: $numeric,
            renderer: FontRenderer::new::<defs::$source>(),
        }
    };
}

pub static FONTS: &[Font] = &[
    face!("mono-12", "Fixed 6 × 12", u8g2_font_6x12_me, true, false),
    face!("mono-20", "Fixed 10 × 20", u8g2_font_10x20_me, true, false),
    face!("sans-10", "Sans 10", u8g2_font_helvR10_te, false, false),
    face!("sans-14", "Sans 14", u8g2_font_helvR14_te, false, false),
    face!("sans-18", "Sans 18", u8g2_font_helvR18_te, false, false),
    face!("sans-24", "Sans 24", u8g2_font_helvR24_te, false, false),
    face!(
        "sans-bold-14",
        "Sans Bold 14",
        u8g2_font_helvB14_te,
        false,
        false
    ),
    face!(
        "sans-bold-18",
        "Sans Bold 18",
        u8g2_font_helvB18_te,
        false,
        false
    ),
    face!("numeric-24", "Numeric 24", u8g2_font_fub25_tn, false, true),
    face!("numeric-32", "Numeric 32", u8g2_font_fub30_tn, false, true),
    face!("numeric-48", "Numeric 48", u8g2_font_fub49_tn, false, true),
    face!(
        "instrument-33",
        "Instrument 33",
        u8g2_font_inr33_mn,
        true,
        true
    ),
];

pub fn lookup(id: &str) -> Option<&'static Font> {
    let canonical = match id {
        "6x10" => "mono-12",
        "10x20" => "mono-20",
        _ => id,
    };
    FONTS.iter().find(|font| font.id == canonical)
}

#[derive(Clone, Copy, Serialize)]
pub struct FontInfo<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub height: u32,
    pub ascent: i8,
    pub descent: i8,
    pub line_height: u32,
    pub monospace: bool,
    pub numeric_only: bool,
    pub coverage: &'static str,
}

impl Font {
    pub fn info(&self) -> FontInfo<'_> {
        FontInfo {
            id: self.id,
            name: self.name,
            height: self.bounds().size.height,
            ascent: self.renderer.get_ascent(),
            descent: self.renderer.get_descent(),
            line_height: self.renderer.get_default_line_height(),
            monospace: self.monospace,
            numeric_only: self.numeric_only,
            coverage: if self.numeric_only {
                "0123456789 *+,-./:"
            } else {
                "ASCII, Nordic, ° € × ÷ µ ²"
            },
        }
    }

    fn bounds(&self) -> Rectangle {
        self.renderer
            .get_font_bounding_box(VerticalPosition::Baseline)
    }

    fn native_metrics(&self, c: char) -> Option<RenderedDimensions> {
        self.renderer
            .get_rendered_dimensions(c, Point::zero(), VerticalPosition::Baseline)
            .ok()
    }

    pub fn has_glyph(&self, c: char) -> bool {
        self.native_metrics(c).is_some()
    }

    fn glyph(&self, c: char) -> (&FontRenderer, char, RenderedDimensions) {
        let c = if c == '\t' { ' ' } else { c };
        if let Some(metrics) = self.native_metrics(c) {
            return (&self.renderer, c, metrics);
        }
        let substitute = match c {
            '−' | '–' | '—' => '-',
            ' ' => ' ',
            '’' | '‘' => '\'',
            '”' | '“' => '"',
            _ => '?',
        };
        if let Some(metrics) = self.native_metrics(substitute) {
            return (&self.renderer, substitute, metrics);
        }
        if let Some(metrics) = FONTS[0].native_metrics(c) {
            return (&FONTS[0].renderer, c, metrics);
        }
        let fallback = '?';
        (
            &FONTS[0].renderer,
            fallback,
            FONTS[0]
                .native_metrics(fallback)
                .unwrap_or_else(RenderedDimensions::empty),
        )
    }

    pub fn measure(&self, text: &str, wrap_width: Option<u32>) -> Size {
        let mut size = Size::zero();
        for line in Lines::new(self, text, wrap_width) {
            size.width = size.width.max(line.width());
            size.height += self.renderer.get_default_line_height();
        }
        size.height = size
            .height
            .saturating_sub(self.renderer.get_default_line_height() - self.bounds().size.height);
        size
    }
}

#[derive(Clone, Copy, Debug, Default, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Horizontal {
    #[default]
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Debug, Default, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Vertical {
    #[default]
    Top,
    Center,
    Bottom,
}

#[derive(Clone, Copy, Debug, Default, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ink {
    #[default]
    Black,
    White,
    Invert,
}

#[derive(Clone, Copy)]
pub struct TextStyle {
    pub origin: Point,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub horizontal: Horizontal,
    pub vertical: Vertical,
    pub wrap: bool,
    pub scale: u8,
    pub color: Ink,
    pub background: Option<Ink>,
}

impl Default for TextStyle {
    fn default() -> Self {
        Self {
            origin: Point::zero(),
            width: None,
            height: None,
            horizontal: Horizontal::Left,
            vertical: Vertical::Top,
            wrap: false,
            scale: 1,
            color: Ink::Black,
            background: None,
        }
    }
}

pub fn render(frame: &mut crate::framebuffer::Frame, font: &Font, text: &str, style: TextStyle) {
    use crate::draw::Paint;
    let scale = i32::from(style.scale.max(1));
    let wrap = style.width.filter(|_| style.wrap).map(|w| w / scale as u32);
    let measured = font.measure(text, wrap);
    let measured = Size::new(
        measured.width * scale as u32,
        measured.height * scale as u32,
    );
    let horizontal = |space: i32| match style.horizontal {
        Horizontal::Left => 0,
        Horizontal::Center => space.div_euclid(2),
        Horizontal::Right => space,
    };
    let vertical = |space: i32| match style.vertical {
        Vertical::Top => 0,
        Vertical::Center => space.div_euclid(2),
        Vertical::Bottom => space,
    };
    let width = style.width.unwrap_or(measured.width);
    let height = style.height.unwrap_or(measured.height);
    let origin = style.origin
        + Point::new(
            horizontal(if style.width.is_some() {
                0
            } else {
                -(width as i32)
            }),
            vertical(if style.height.is_some() {
                0
            } else {
                -(height as i32)
            }),
        );
    let bounds = Rectangle::new(origin, Size::new(width, height));
    if let Some(background) = style.background {
        let _ = bounds
            .into_styled(PrimitiveStyle::with_fill(BinaryColor::On))
            .draw(&mut Paint::new(frame, background));
    }
    let y = origin.y + vertical(height as i32 - measured.height as i32);
    let top = font.bounds().top_left.y;
    let line_height = font.renderer.get_default_line_height() as i32;
    for (row, line) in Lines::new(font, text, wrap).enumerate() {
        let x = origin.x + horizontal(width as i32 - line.width() as i32 * scale);
        let location = Point::new(x, y + row as i32 * line_height * scale);
        let mut paint = Paint::scaled(
            frame,
            style.color,
            location.x,
            location.y,
            style.scale.max(1),
        );
        // Explicit boxes define clipping. Without one, the screen is the clip and
        // a glyph from the fallback font may extend outside a narrow line box.
        let screen = paint.screen();
        let clip = Rectangle::new(
            Point::new(
                if style.width.is_some() { origin.x } else { 0 },
                if style.height.is_some() { origin.y } else { 0 },
            ),
            Size::new(
                style.width.unwrap_or(screen.size.width),
                style.height.unwrap_or(screen.size.height),
            ),
        );
        paint.clip_to(clip);
        let mut advance = -line.left;
        for c in line.text.chars() {
            let (renderer, glyph, metrics) = font.glyph(c);
            let _ = renderer.render(
                glyph,
                Point::new(advance, -top),
                VerticalPosition::Baseline,
                FontColor::Transparent(BinaryColor::On),
                &mut paint,
            );
            advance += metrics.advance.x;
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Line<'a> {
    text: &'a str,
    advance: i32,
    left: i32,
    right: i32,
}

impl Line<'_> {
    fn add(mut self, metrics: &RenderedDimensions) -> Self {
        if let Some(bounds) = metrics.bounding_box {
            self.left = self.left.min(self.advance + bounds.top_left.x);
            self.right = self
                .right
                .max(self.advance + bounds.top_left.x + bounds.size.width as i32);
        }
        self.advance += metrics.advance.x;
        self
    }

    fn width(self) -> u32 {
        (self.right.max(self.advance) - self.left) as u32
    }
}

struct Lines<'a> {
    font: &'a Font,
    paragraphs: core::str::Split<'a, char>,
    remaining: Option<&'a str>,
    max: Option<u32>,
}

impl<'a> Lines<'a> {
    fn new(font: &'a Font, text: &'a str, max: Option<u32>) -> Self {
        Self {
            font,
            paragraphs: text.split('\n'),
            remaining: None,
            max,
        }
    }
}

impl<'a> Iterator for Lines<'a> {
    type Item = Line<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        let paragraph = self
            .remaining
            .take()
            .or_else(|| self.paragraphs.next())?
            .trim_end_matches('\r');
        let mut line = Line::default();
        let mut break_at = None;
        for (i, c) in paragraph.char_indices() {
            if c == ' ' && i != 0 && !paragraph[..i].ends_with(' ') {
                break_at = Some((i, line));
            }
            let (_, _, metrics) = self.font.glyph(c);
            let after = line.add(&metrics);
            if i != 0 && self.max.is_some_and(|max| after.width() > max) {
                let (end, measured) = break_at.unwrap_or((i, line));
                let next = paragraph[end..].trim_start_matches(' ');
                self.remaining = (!next.is_empty()).then_some(next);
                return Some(Line {
                    text: &paragraph[..end],
                    ..measured
                });
            }
            line = after;
        }
        Some(Line {
            text: paragraph,
            ..line
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::framebuffer::{Frame, HEIGHT, WIDTH};

    fn black_bounds(frame: &Frame) -> Rectangle {
        let (mut left, mut top) = (WIDTH, HEIGHT);
        let (mut right, mut bottom) = (0, 0);
        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                if !frame.white_at(x, y) {
                    left = left.min(x);
                    top = top.min(y);
                    right = right.max(x);
                    bottom = bottom.max(y);
                }
            }
        }
        Rectangle::with_corners(
            Point::new(left as i32, top as i32),
            Point::new(right as i32, bottom as i32),
        )
    }

    #[test]
    fn registry_checks_every_font_and_legacy_lookup() {
        assert_eq!(lookup("6x10").unwrap().id, "mono-12");
        assert_eq!(lookup("10x20").unwrap().id, "mono-20");
        assert!(lookup("missing-name").is_none());
        for font in FONTS {
            if font.numeric_only {
                assert!(
                    "0123456789 *+,-./:".chars().all(|c| font.has_glyph(c)),
                    "{}",
                    font.id
                );
            } else {
                assert!(
                    (' '..='~')
                        .chain("äöåÄÖÅ°€×÷µ²".chars())
                        .all(|c| font.has_glyph(c)),
                    "{}",
                    font.id
                );
            }
        }
    }

    #[test]
    fn measure_uses_proportional_advances_and_fallback_is_stable() {
        let mono = lookup("mono-12").unwrap();
        let sans = lookup("sans-14").unwrap();
        assert_eq!(
            mono.measure("ii", None).width,
            mono.measure("WW", None).width
        );
        assert!(sans.measure("ii", None).width < sans.measure("WW", None).width);
        assert!(
            sans.measure("One two three", Some(40)).height
                > sans.measure("One two three", None).height
        );
        assert!(!sans.has_glyph('🦀'));
        assert_eq!(sans.measure("🦀", None), sans.measure("?", None));
        let mut unicode = Frame::WHITE;
        let mut fallback = Frame::WHITE;
        render(&mut unicode, sans, "äöå ÄÖÅ 21°C €🦀", TextStyle::default());
        render(&mut fallback, sans, "äöå ÄÖÅ 21°C €?", TextStyle::default());
        assert_eq!(unicode, fallback);
    }

    #[test]
    fn alignment_multiline_and_clipping_respect_metrics() {
        let font = lookup("sans-14").unwrap();
        let mut centered = Frame::WHITE;
        let mut right = Frame::WHITE;
        let mut clipped = Frame::WHITE;
        let mut style = TextStyle {
            origin: Point::new(100, 8),
            horizontal: Horizontal::Center,
            ..TextStyle::default()
        };
        render(&mut centered, font, "MMM", style);
        let bounds = black_bounds(&centered);
        assert!((bounds.center().x - 100).abs() <= 2);
        style.horizontal = Horizontal::Right;
        render(&mut right, font, "MMM", style);
        assert!((97..=101).contains(&black_bounds(&right).bottom_right().unwrap().x));
        style.origin = Point::new(8, 8);
        style.width = Some(25);
        style.height = Some(30);
        style.horizontal = Horizontal::Left;
        render(&mut clipped, font, "MMMM\nMMMM", style);
        assert!(black_bounds(&clipped).bottom_right().unwrap().x < 33);
        assert!(black_bounds(&clipped).bottom_right().unwrap().y < 38);
        assert_eq!(
            font.measure("MMM\nMMM", None).height,
            font.info().height + font.info().line_height
        );
    }
}
