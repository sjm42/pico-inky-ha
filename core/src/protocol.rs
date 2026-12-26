use heapless::String;
use serde::{Deserialize, Serialize};

use crate::framebuffer::{FRAME_BYTES, Frame};

pub const TEXT_BYTES: usize = 255;
pub const JSON_TEXT_BYTES: usize = 2048;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct TextRequest {
    pub text: String<TEXT_BYTES>,
    #[serde(default)]
    pub large: bool,
    #[serde(default)]
    pub invert: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Invalid {
    Size,
    Json,
    Text,
}

pub fn validate_frame(bytes: &[u8]) -> Result<&[u8; FRAME_BYTES], Invalid> {
    bytes.try_into().map_err(|_| Invalid::Size)
}

pub fn validate_text(text: &str) -> Result<(), Invalid> {
    if text.len() > TEXT_BYTES {
        return Err(Invalid::Size);
    }
    if text
        .chars()
        .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
    {
        return Err(Invalid::Text);
    }
    Ok(())
}

pub fn plain_text(input: &[u8]) -> Result<TextRequest, Invalid> {
    let text = core::str::from_utf8(input).map_err(|_| Invalid::Text)?;
    validate_text(text)?;
    Ok(TextRequest {
        text: text.try_into().map_err(|_| Invalid::Size)?,
        large: false,
        invert: false,
    })
}

pub fn json_text(input: &[u8]) -> Result<TextRequest, Invalid> {
    if input.len() > JSON_TEXT_BYTES {
        return Err(Invalid::Size);
    }
    let mut scratch = [0; JSON_TEXT_BYTES];
    let (request, read): (TextRequest, _) =
        serde_json_core::from_slice_escaped(input, &mut scratch).map_err(|_| Invalid::Json)?;
    if !input[read..].iter().all(u8::is_ascii_whitespace) {
        return Err(Invalid::Json);
    }
    validate_text(request.text.as_str())?;
    Ok(request)
}

#[derive(Serialize)]
struct TextState<'a> {
    text: &'a str,
}

pub fn encode_text_state(
    text: &str,
    output: &mut [u8],
) -> Result<usize, serde_json_core::ser::Error> {
    serde_json_core::to_slice(&TextState { text }, output)
}

/// Request staging is bounded by the single display mailbox.
pub enum Command<'a> {
    Bitmap(&'a [u8; FRAME_BYTES]),
    Text(&'a TextRequest),
    Clear,
    Refresh,
}

impl Command<'_> {
    pub fn render(&self, frame: &mut Frame) {
        match self {
            Self::Bitmap(bytes) => frame.0.copy_from_slice(bytes.as_slice()),
            Self::Text(request) => crate::framebuffer::render_text(
                frame,
                request.text.as_str(),
                request.large,
                request.invert,
            ),
            Self::Clear => frame.0.fill(0xff),
            Self::Refresh => {}
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Status<'a> {
    pub firmware: &'a str,
    pub hostname: &'a str,
    pub uptime_s: u64,
    pub wifi_connected: bool,
    pub ip: Option<&'a str>,
    pub rssi_dbm: Option<i32>,
    pub mqtt_connected: bool,
    pub framebuffer_known: bool,
    pub display: &'a str,
    pub error: Option<&'a str>,
    pub last_refresh_uptime_s: Option<u64>,
    pub refresh_count: u32,
    pub skipped_count: u32,
    pub pending: bool,
    pub reboot_pending: bool,
    pub mqtt_commands_rejected: u32,
    pub button_events_dropped: u32,
    pub local_page: Option<usize>,
    pub local_page_count: usize,
    pub configuration_writes_enabled: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_bounds_and_rejects_malformed_text() {
        assert_eq!(validate_frame(&[0; FRAME_BYTES - 1]), Err(Invalid::Size));
        assert!(validate_frame(&[0; FRAME_BYTES]).is_ok());
        assert_eq!(plain_text(&[0xff]), Err(Invalid::Text));
        assert_eq!(plain_text(&[b'a'; TEXT_BYTES + 1]), Err(Invalid::Size));
        assert_eq!(
            json_text(br#"{"text":"a\nb\u00e4","large":true}"#)
                .unwrap()
                .text,
            "a\nbä"
        );
        assert!(json_text(br#"{"text":"hello"} junk"#).is_err());
        assert!(json_text(br#"{"text":"hello","other":1}"#).is_err());
        assert!(json_text(br#"{"text":"\u0000"}"#).is_err());
        assert!(json_text(br#"{"text":123}"#).is_err());
    }
}
