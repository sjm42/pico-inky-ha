use core::convert::Infallible;

use embedded_graphics::{
    draw_target::DrawTarget,
    pixelcolor::BinaryColor,
    prelude::*,
    primitives::{Circle, Line, PrimitiveStyleBuilder, Rectangle},
};
use heapless::{String, Vec};
use serde::Deserialize;

use crate::{
    fonts::{self, Horizontal, Ink as Color, TextStyle, Vertical},
    framebuffer::{Frame, HEIGHT, WIDTH},
};

pub const VERSION: u8 = 1;
pub const MAX_DOCUMENT_BYTES: usize = 4096;
pub const MAX_ELEMENTS: usize = 32;
pub const MAX_TEXT_BYTES: usize = 96;
pub const PRIMITIVES: &[&str] = &["text", "line", "rectangle", "circle", "icon", "progress"];
pub const ICONS: &[&str] = &["wifi", "thermometer", "bolt", "check", "warning"];

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Icon {
    Wifi,
    Thermometer,
    Bolt,
    Check,
    Warning,
}

impl Icon {
    fn rows(self) -> [u8; 8] {
        match self {
            Self::Wifi => [0x00, 0x7e, 0x81, 0x3c, 0x42, 0x18, 0x00, 0x18],
            Self::Thermometer => [0x18, 0x24, 0x24, 0x24, 0x24, 0x42, 0x5a, 0x3c],
            Self::Bolt => [0x0c, 0x18, 0x30, 0x7e, 0x3c, 0x18, 0x30, 0x20],
            Self::Check => [0x00, 0x01, 0x02, 0x44, 0xa8, 0x50, 0x20, 0x00],
            Self::Warning => [0x18, 0x24, 0x24, 0x5a, 0x42, 0x99, 0x81, 0xff],
        }
    }
}

const fn one() -> u8 {
    1
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Element {
    Text(TextElement),
    Line(LineElement),
    Rectangle(RectangleElement),
    Circle(CircleElement),
    Icon(IconElement),
    Progress(ProgressElement),
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct TextElement {
    x: i32,
    y: i32,
    text: String<MAX_TEXT_BYTES>,
    #[serde(default)]
    font: Option<String<24>>,
    #[serde(default = "one")]
    scale: u8,
    #[serde(default)]
    align: Horizontal,
    #[serde(default)]
    valign: Vertical,
    #[serde(default)]
    color: Color,
    background: Option<Color>,
    width: Option<u32>,
    height: Option<u32>,
    #[serde(default)]
    wrap: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct LineElement {
    x1: i32,
    y1: i32,
    x2: i32,
    y2: i32,
    #[serde(default = "one")]
    stroke: u8,
    #[serde(default)]
    color: Color,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RectangleElement {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    #[serde(default)]
    filled: bool,
    #[serde(default = "one")]
    stroke: u8,
    #[serde(default)]
    color: Color,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CircleElement {
    x: i32,
    y: i32,
    diameter: u32,
    #[serde(default)]
    filled: bool,
    #[serde(default = "one")]
    stroke: u8,
    #[serde(default)]
    color: Color,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct IconElement {
    x: i32,
    y: i32,
    name: Icon,
    #[serde(default = "one")]
    scale: u8,
    #[serde(default)]
    color: Color,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProgressElement {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    value: u8,
    #[serde(default)]
    color: Color,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Kind {
    Text,
    Line,
    Rectangle,
    Circle,
    Icon,
    Progress,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FlatElement {
    #[serde(rename = "type")]
    kind: Kind,
    x: Option<i32>,
    y: Option<i32>,
    x1: Option<i32>,
    y1: Option<i32>,
    x2: Option<i32>,
    y2: Option<i32>,
    text: Option<String<MAX_TEXT_BYTES>>,
    font: Option<String<24>>,
    scale: Option<u8>,
    align: Option<Horizontal>,
    valign: Option<Vertical>,
    color: Option<Color>,
    background: Option<Color>,
    width: Option<u32>,
    height: Option<u32>,
    wrap: Option<bool>,
    stroke: Option<u8>,
    filled: Option<bool>,
    diameter: Option<u32>,
    name: Option<Icon>,
    value: Option<u8>,
}

impl FlatElement {
    fn into_element(self) -> Option<Element> {
        let allowed: &[&str] = match self.kind {
            Kind::Text => &[
                "x",
                "y",
                "text",
                "font",
                "scale",
                "align",
                "valign",
                "background",
                "width",
                "height",
                "wrap",
            ],
            Kind::Line => &["x1", "y1", "x2", "y2", "stroke"],
            Kind::Rectangle => &["x", "y", "width", "height", "stroke", "filled"],
            Kind::Circle => &["x", "y", "diameter", "stroke", "filled"],
            Kind::Icon => &["x", "y", "name", "scale"],
            Kind::Progress => &["x", "y", "width", "height", "value"],
        };
        let fields = [
            (self.x.is_some(), "x"),
            (self.y.is_some(), "y"),
            (self.x1.is_some(), "x1"),
            (self.y1.is_some(), "y1"),
            (self.x2.is_some(), "x2"),
            (self.y2.is_some(), "y2"),
            (self.text.is_some(), "text"),
            (self.font.is_some(), "font"),
            (self.scale.is_some(), "scale"),
            (self.align.is_some(), "align"),
            (self.valign.is_some(), "valign"),
            (self.background.is_some(), "background"),
            (self.width.is_some(), "width"),
            (self.height.is_some(), "height"),
            (self.wrap.is_some(), "wrap"),
            (self.stroke.is_some(), "stroke"),
            (self.filled.is_some(), "filled"),
            (self.diameter.is_some(), "diameter"),
            (self.name.is_some(), "name"),
            (self.value.is_some(), "value"),
        ];
        if fields
            .iter()
            .any(|(present, key)| *present && !allowed.contains(key))
        {
            return None;
        }
        let color = self.color.unwrap_or_default();
        Some(match self.kind {
            Kind::Text => Element::Text(TextElement {
                x: self.x?,
                y: self.y?,
                text: self.text?,
                font: self.font,
                scale: self.scale.unwrap_or(1),
                align: self.align.unwrap_or_default(),
                valign: self.valign.unwrap_or_default(),
                color,
                background: self.background,
                width: self.width,
                height: self.height,
                wrap: self.wrap.unwrap_or_default(),
            }),
            Kind::Line => Element::Line(LineElement {
                x1: self.x1?,
                y1: self.y1?,
                x2: self.x2?,
                y2: self.y2?,
                stroke: self.stroke.unwrap_or(1),
                color,
            }),
            Kind::Rectangle => Element::Rectangle(RectangleElement {
                x: self.x?,
                y: self.y?,
                width: self.width?,
                height: self.height?,
                filled: self.filled.unwrap_or_default(),
                stroke: self.stroke.unwrap_or(1),
                color,
            }),
            Kind::Circle => Element::Circle(CircleElement {
                x: self.x?,
                y: self.y?,
                diameter: self.diameter?,
                filled: self.filled.unwrap_or_default(),
                stroke: self.stroke.unwrap_or(1),
                color,
            }),
            Kind::Icon => Element::Icon(IconElement {
                x: self.x?,
                y: self.y?,
                name: self.name?,
                scale: self.scale.unwrap_or(1),
                color,
            }),
            Kind::Progress => Element::Progress(ProgressElement {
                x: self.x?,
                y: self.y?,
                width: self.width?,
                height: self.height?,
                value: self.value?,
                color,
            }),
        })
    }
}

const fn current_version() -> u8 {
    VERSION
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WireDocument<E> {
    #[serde(default = "current_version")]
    version: u8,
    background: Color,
    elements: Vec<E, MAX_ELEMENTS>,
}

#[derive(Clone, Debug)]
pub struct Document {
    background: Color,
    elements: Vec<Element, MAX_ELEMENTS>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InvalidDraw {
    Size,
    Json,
    Version,
    Background,
    ElementLimit,
    Element(usize),
    Font(usize),
}

pub fn parse(input: &[u8], max_bytes: usize, max_elements: usize) -> Result<Document, InvalidDraw> {
    if input.len() > max_bytes.min(MAX_DOCUMENT_BYTES) {
        return Err(InvalidDraw::Size);
    }
    let mut scratch = [0; MAX_DOCUMENT_BYTES];
    let (version, background, elements) = match serde_json_core::from_slice_escaped::<
        WireDocument<FlatElement>,
    >(input, &mut scratch)
    {
        Ok((wire, read)) => {
            check_tail(input, read)?;
            let mut elements = Vec::new();
            for (index, element) in wire.elements.into_iter().enumerate() {
                let element = element.into_element().ok_or(InvalidDraw::Element(index))?;
                elements
                    .push(element)
                    .map_err(|_| InvalidDraw::ElementLimit)?;
            }
            (wire.version, wire.background, elements)
        }
        Err(_) => {
            let (wire, read) =
                serde_json_core::from_slice_escaped::<WireDocument<Element>>(input, &mut scratch)
                    .map_err(|_| InvalidDraw::Json)?;
            check_tail(input, read)?;
            (wire.version, wire.background, wire.elements)
        }
    };
    if version != VERSION {
        return Err(InvalidDraw::Version);
    }
    if matches!(background, Color::Invert) {
        return Err(InvalidDraw::Background);
    }
    if elements.len() > max_elements {
        return Err(InvalidDraw::ElementLimit);
    }
    for (index, element) in elements.iter().enumerate() {
        if let Element::Text(text) = element
            && fonts::lookup(text.font_id()).is_none()
        {
            return Err(InvalidDraw::Font(index));
        }
        if !element.valid() {
            return Err(InvalidDraw::Element(index));
        }
    }
    Ok(Document {
        background,
        elements,
    })
}

fn check_tail(bytes: &[u8], read: usize) -> Result<(), InvalidDraw> {
    if bytes[read..].iter().all(u8::is_ascii_whitespace) {
        Ok(())
    } else {
        Err(InvalidDraw::Json)
    }
}

impl TextElement {
    fn font_id(&self) -> &str {
        self.font.as_deref().unwrap_or("6x10")
    }
}

impl Document {
    pub fn prepare(&self, frame: &mut Frame) {
        frame.0.fill(if matches!(self.background, Color::White) {
            0xff
        } else {
            0
        });
    }

    pub fn len(&self) -> usize {
        self.elements.len()
    }

    pub fn is_empty(&self) -> bool {
        self.elements.is_empty()
    }

    pub fn draw_element(&self, index: usize, frame: &mut Frame) {
        self.elements[index].draw(frame);
    }
}

fn position(x: i32, y: i32) -> bool {
    (-295..=295).contains(&x) && (-127..=127).contains(&y)
}

fn size(width: u32, height: u32) -> bool {
    (1..=WIDTH as u32).contains(&width) && (1..=HEIGHT as u32).contains(&height)
}

fn scale(value: u8) -> bool {
    (1..=4).contains(&value)
}

fn stroke(value: u8) -> bool {
    (1..=8).contains(&value)
}

impl Element {
    fn valid(&self) -> bool {
        match self {
            Self::Text(e) => {
                position(e.x, e.y)
                    && scale(e.scale)
                    && e.text
                        .chars()
                        .all(|c| !c.is_control() || matches!(c, '\n' | '\r' | '\t'))
                    && size(e.width.unwrap_or(1), e.height.unwrap_or(1))
                    && (!e.wrap || e.width.is_some())
                    && !matches!(e.background, Some(Color::Invert))
            }
            Self::Line(e) => position(e.x1, e.y1) && position(e.x2, e.y2) && stroke(e.stroke),
            Self::Rectangle(e) => position(e.x, e.y) && size(e.width, e.height) && stroke(e.stroke),
            Self::Circle(e) => {
                position(e.x, e.y) && size(e.diameter, e.diameter) && stroke(e.stroke)
            }
            Self::Icon(e) => position(e.x, e.y) && scale(e.scale),
            Self::Progress(e) => {
                position(e.x, e.y)
                    && size(e.width, e.height)
                    && e.width >= 3
                    && e.height >= 3
                    && e.value <= 100
            }
        }
    }

    fn draw(&self, frame: &mut Frame) {
        let style = |filled, width| {
            let style = PrimitiveStyleBuilder::new();
            if filled {
                style.fill_color(BinaryColor::On).build()
            } else {
                style
                    .stroke_color(BinaryColor::On)
                    .stroke_width(width as u32)
                    .build()
            }
        };
        match self {
            Self::Text(e) => {
                if let Some(font) = fonts::lookup(e.font_id()) {
                    fonts::render(
                        frame,
                        font,
                        e.text.as_str(),
                        TextStyle {
                            origin: Point::new(e.x, e.y),
                            width: e.width,
                            height: e.height,
                            horizontal: e.align,
                            vertical: e.valign,
                            wrap: e.wrap,
                            scale: e.scale,
                            color: e.color,
                            background: e.background,
                        },
                    );
                }
            }
            Self::Line(e) => {
                let _ = Line::new(Point::new(e.x1, e.y1), Point::new(e.x2, e.y2))
                    .into_styled(style(false, e.stroke))
                    .draw(&mut Paint::new(frame, e.color));
            }
            Self::Rectangle(e) => {
                let _ = Rectangle::new(Point::new(e.x, e.y), Size::new(e.width, e.height))
                    .into_styled(style(e.filled, e.stroke))
                    .draw(&mut Paint::new(frame, e.color));
            }
            Self::Circle(e) => {
                let _ = Circle::new(Point::new(e.x, e.y), e.diameter)
                    .into_styled(style(e.filled, e.stroke))
                    .draw(&mut Paint::new(frame, e.color));
            }
            Self::Icon(e) => {
                let mut target = Paint::scaled(frame, e.color, e.x, e.y, e.scale);
                let pixels = e.name.rows().into_iter().enumerate().flat_map(|(y, row)| {
                    (0..8)
                        .filter(move |x| row & (0x80 >> x) != 0)
                        .map(move |x| Pixel(Point::new(x, y as i32), BinaryColor::On))
                });
                let _ = target.draw_iter(pixels);
            }
            Self::Progress(e) => {
                let origin = Point::new(e.x, e.y);
                let mut target = Paint::new(frame, e.color);
                let _ = Rectangle::new(origin, Size::new(e.width, e.height))
                    .into_styled(style(false, 1))
                    .draw(&mut target);
                let fill = (e.width - 2) * u32::from(e.value) / 100;
                if fill > 0 {
                    let _ =
                        Rectangle::new(origin + Point::new(1, 1), Size::new(fill, e.height - 2))
                            .into_styled(style(true, 1))
                            .draw(&mut target);
                }
            }
        }
    }
}

/// DrawTarget adapter that applies a monochrome operation to emitted pixels.
pub(crate) struct Paint<'a> {
    frame: &'a mut Frame,
    color: Color,
    origin: Point,
    scale: i32,
    clip: Rectangle,
}

impl<'a> Paint<'a> {
    pub(crate) fn new(frame: &'a mut Frame, color: Color) -> Self {
        Self::scaled(frame, color, 0, 0, 1)
    }

    pub(crate) fn scaled(frame: &'a mut Frame, color: Color, x: i32, y: i32, scale: u8) -> Self {
        let clip = frame.bounding_box();
        Self {
            frame,
            color,
            origin: Point::new(x, y),
            scale: i32::from(scale),
            clip,
        }
    }

    pub(crate) fn screen(&self) -> Rectangle {
        self.frame.bounding_box()
    }

    pub(crate) fn clip_to(&mut self, clip: Rectangle) {
        self.clip = self.clip.intersection(&clip);
    }
}

impl Dimensions for Paint<'_> {
    fn bounding_box(&self) -> Rectangle {
        let Some(end) = self.clip.bottom_right() else {
            return Rectangle::zero();
        };
        let left = (self.clip.top_left.x - self.origin.x).div_euclid(self.scale);
        let top = (self.clip.top_left.y - self.origin.y).div_euclid(self.scale);
        let right = (end.x - self.origin.x).div_euclid(self.scale);
        let bottom = (end.y - self.origin.y).div_euclid(self.scale);
        Rectangle::new(
            Point::new(left, top),
            Size::new((right - left + 1) as u32, (bottom - top + 1) as u32),
        )
    }
}

impl DrawTarget for Paint<'_> {
    type Color = BinaryColor;
    type Error = Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Infallible>
    where
        I: IntoIterator<Item = Pixel<BinaryColor>>,
    {
        for Pixel(point, _) in pixels {
            let top_left = self.origin + point * self.scale;
            for dy in 0..self.scale {
                for dx in 0..self.scale {
                    let dest = top_left + Point::new(dx, dy);
                    if self.clip.contains(dest) {
                        let x = dest.x as usize;
                        let y = dest.y as usize;
                        let white = match self.color {
                            Color::White => true,
                            Color::Black => false,
                            Color::Invert => !self.frame.white_at(x, y),
                        };
                        self.frame.set(x, y, white);
                    }
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(input: &[u8]) -> Frame {
        let doc = parse(input, MAX_DOCUMENT_BYTES, MAX_ELEMENTS).unwrap();
        let mut frame = Frame::WHITE;
        doc.prepare(&mut frame);
        for index in 0..doc.len() {
            doc.draw_element(index, &mut frame);
        }
        frame
    }

    #[test]
    fn drawing_is_ordered_clipped_and_inverts_pixels() {
        let frame = render(
            br#"{"version":1,"background":"white","elements":[
            {"rectangle":{"x":-2,"y":0,"width":6,"height":3,"filled":true}},
            {"line":{"x1":1,"y1":1,"x2":6,"y2":1,"color":"invert"}},
            {"circle":{"x":20,"y":10,"diameter":5,"filled":true}},
            {"progress":{"x":30,"y":10,"width":12,"height":5,"value":50}},
            {"icon":{"name":"check","x":55,"y":10}}
        ]}"#,
        );
        assert!(!frame.white_at(0, 1));
        assert!(frame.white_at(1, 1));
        assert!(!frame.white_at(4, 1));
        assert!(!frame.white_at(22, 12));
        assert!(!frame.white_at(35, 12));
        assert!(frame.white_at(36, 12));
        assert!(!frame.white_at(62, 11));
    }

    #[test]
    fn nordic_font_glyphs_are_distinct_and_escapes_are_decoded() {
        let make = |text| {
            let mut json = String::<512>::new();
            use core::fmt::Write;
            write!(json, r#"{{"version":1,"background":"white","elements":[{{"text":{{"x":100,"y":5,"scale":2,"align":"center","text":"{text}"}}}}]}}"#).unwrap();
            render(json.as_bytes())
        };
        assert_eq!(
            make("äöåÄÖÅ°"),
            make(r"\u00e4\u00f6\u00e5\u00c4\u00d6\u00c5\u00b0")
        );
        assert_ne!(make("äöåÄÖÅ°"), make("aoaAOA?"));
    }

    #[test]
    fn flat_document_uses_the_same_renderer_and_checks_font_ids() {
        let flat = r#"{"background":"white","elements":[
            {"type":"text","x":148,"y":0,"align":"center","font":"sans-14","text":"ÅÄÖ 0.18 €"},
            {"type":"line","x1":1,"y1":50,"x2":294,"y2":50}
        ]}"#;
        let legacy = r#"{"version":1,"background":"white","elements":[
            {"text":{"x":148,"y":0,"align":"center","font":"sans-14","text":"ÅÄÖ 0.18 €"}},
            {"line":{"x1":1,"y1":50,"x2":294,"y2":50}}
        ]}"#;
        assert_eq!(render(flat.as_bytes()), render(legacy.as_bytes()));
        let invalid = br#"{"background":"white","elements":[
            {"type":"text","x":1,"y":1,"font":"does-not-exist","text":"x"}
        ]}"#;
        assert_eq!(
            parse(invalid, MAX_DOCUMENT_BYTES, MAX_ELEMENTS).unwrap_err(),
            InvalidDraw::Font(0)
        );
        let bad_box = br#"{"background":"white","elements":[
            {"type":"text","x":1,"y":1,"wrap":true,"text":"x"}
        ]}"#;
        assert_eq!(
            parse(bad_box, MAX_DOCUMENT_BYTES, MAX_ELEMENTS).unwrap_err(),
            InvalidDraw::Element(0)
        );
    }

    #[test]
    fn rejects_invalid_and_oversized_documents() {
        let request = br#"{"version":1,"background":"white","elements":[{"progress":{"x":0,"y":0,"width":10,"height":5,"value":101}}]}"#;
        assert_eq!(parse(request, 32, 32).unwrap_err(), InvalidDraw::Size);
        assert_eq!(
            parse(request, 4096, 0).unwrap_err(),
            InvalidDraw::ElementLimit
        );
        assert_eq!(
            parse(request, 4096, 32).unwrap_err(),
            InvalidDraw::Element(0)
        );
        assert!(
            parse(
                br#"{"version":1,"background":"white","elements":[{"polygon":{}}]}"#,
                4096,
                32
            )
            .is_err()
        );
        assert!(parse(br#"{"version":1,"background":"white","elements":[{"line":{"x1":0,"y1":0,"x2":1,"y2":1,"unknown":5}}]}"#, 4096, 32).is_err());
    }
}
