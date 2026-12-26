use serde::{Serialize, Serializer, ser::SerializeSeq};

use crate::{
    draw, fonts,
    framebuffer::{FRAME_BYTES, HEIGHT, STRIDE, WIDTH},
};

pub const CAPABILITIES_BYTES: usize = 4096;

struct FontRegistry;

impl Serialize for FontRegistry {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut sequence = serializer.serialize_seq(Some(fonts::FONTS.len()))?;
        for font in fonts::FONTS {
            sequence.serialize_element(&font.info())?;
        }
        sequence.end()
    }
}

#[derive(Serialize)]
struct Framebuffer {
    format: &'static str,
    bytes: usize,
    row_bytes: usize,
    row_order: &'static str,
    bit_order: &'static str,
    white_bit: u8,
}

#[derive(Serialize)]
struct Capabilities<'a> {
    width: usize,
    height: usize,
    color_depth: u8,
    colors: [&'static str; 2],
    technology: &'static str,
    framebuffer: Framebuffer,
    drawing_protocol_version: u8,
    drawing_primitives: &'static [&'static str],
    drawing_operations: [&'static str; 3],
    fonts: FontRegistry,
    icons: &'static [&'static str],
    refresh_modes: &'a [&'static str],
    max_draw_bytes: usize,
    max_draw_elements: usize,
}

pub fn encode(max_bytes: usize, max_elements: usize, partial: bool, output: &mut [u8]) -> usize {
    let capabilities = Capabilities {
        width: WIDTH,
        height: HEIGHT,
        color_depth: 1,
        colors: ["black", "white"],
        technology: "monochrome_e_paper",
        framebuffer: Framebuffer {
            format: "raw_1bpp",
            bytes: FRAME_BYTES,
            row_bytes: STRIDE,
            row_order: "top_to_bottom",
            bit_order: "msb_left",
            white_bit: 1,
        },
        drawing_protocol_version: draw::VERSION,
        drawing_primitives: draw::PRIMITIVES,
        drawing_operations: ["black", "white", "invert"],
        fonts: FontRegistry,
        icons: draw::ICONS,
        refresh_modes: if partial {
            &["full", "partial"]
        } else {
            &["full"]
        },
        max_draw_bytes: max_bytes,
        max_draw_elements: max_elements,
    };
    serde_json_core::to_slice(&capabilities, output).expect("capabilities buffer capacity")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    #[test]
    fn reports_active_modes_and_wire_limits() {
        let mut bytes = [0; CAPABILITIES_BYTES];
        let count = encode(2048, 24, false, &mut bytes);
        let caps: Value = serde_json::from_slice(&bytes[..count]).unwrap();
        assert_eq!(caps["width"], 296);
        assert_eq!(caps["framebuffer"]["bytes"], 4736);
        assert_eq!(caps["framebuffer"]["white_bit"], 1);
        assert_eq!(caps["refresh_modes"], json!(["full"]));
        assert_eq!(caps["max_draw_elements"], 24);
        let count = encode(4096, 32, true, &mut bytes);
        let caps: Value = serde_json::from_slice(&bytes[..count]).unwrap();
        assert_eq!(caps["refresh_modes"], json!(["full", "partial"]));
    }
}
