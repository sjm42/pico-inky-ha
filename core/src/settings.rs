use core::net::Ipv4Addr;

use heapless::{String, Vec};
use serde::{Deserialize, Serialize};

use crate::protocol::{TEXT_BYTES, validate_text};

pub const MAX_DOCUMENT_BYTES: usize = 3072;
pub const MAX_PAGES: usize = 8;

fn string<const N: usize>(value: &str) -> String<N> {
    value.try_into().expect("default setting fits")
}

macro_rules! section {
    ($name:ident, $patch:ident { $($field:ident: $ty:ty = $default:expr),* $(,)? }) => {
        pub struct $name { $(pub $field: $ty,)* }

        impl Default for $name {
            fn default() -> Self {
                Self { $($field: $default,)* }
            }
        }

        #[derive(Default, Deserialize, Serialize)]
        #[serde(default, deny_unknown_fields)]
        pub struct $patch {
            $(#[serde(skip_serializing_if = "Option::is_none")]
              pub $field: Option<$ty>,)*
        }

        impl $name {
            fn apply(&mut self, patch: $patch) {
                $(if let Some(value) = patch.$field {
                    self.$field = value;
                })*
            }
        }
    };
}

section!(Wifi, WifiPatch {
    ssid: String<32> = String::new(),
    password: String<63> = String::new(),
    hostname: String<32> = string("inky"),
    mdns: bool = true,
    address: String<15> = String::new(),
    prefix: u8 = 24,
    gateway: String<15> = String::new(),
    dns: Vec<String<15>, 3> = Vec::new(),
});

section!(Http, HttpPatch {
    enabled: bool = true,
    port: u16 = 80,
    bearer_token: String<128> = String::new(),
    allow_reboot: bool = false,
});

section!(
    Display,
    DisplayPatch {
        min_interval_ms: u64 = 3000,
        max_partial_refreshes: u8 = 0,
        max_draw_bytes: usize = crate::draw::MAX_DOCUMENT_BYTES,
        max_draw_elements: usize = crate::draw::MAX_ELEMENTS,
    }
);

section!(Mqtt, MqttPatch {
    enabled: bool = false,
    broker: String<253> = string("192.168.1.2"),
    port: u16 = 1883,
    username: String<128> = String::new(),
    password: String<128> = String::new(),
    device_id: String<48> = string("inky"),
    topic_prefix: String<80> = string("inky"),
    allow_reboot: bool = false,
});

section!(HomeAssistant, HomeAssistantPatch {
    enabled: bool = true,
    discovery_prefix: String<48> = string("homeassistant"),
    birth_topic: String<128> = string("homeassistant/status"),
});

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    None,
    PreviousPage,
    NextPage,
    Refresh,
    Clear,
}

#[derive(Clone, Copy)]
pub struct Button {
    pub action: Action,
    pub mqtt: bool,
}

impl Button {
    fn apply(&mut self, patch: ButtonPatch) {
        if let Some(action) = patch.action {
            self.action = action;
        }
        if let Some(mqtt) = patch.mqtt {
            self.mqtt = mqtt;
        }
    }
}

#[derive(Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct ButtonPatch {
    #[serde(skip_serializing_if = "Option::is_none")]
    action: Option<Action>,
    #[serde(skip_serializing_if = "Option::is_none")]
    mqtt: Option<bool>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Page {
    pub text: String<TEXT_BYTES>,
    #[serde(default)]
    pub large: bool,
    #[serde(default)]
    pub invert: bool,
}

#[derive(Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct ButtonsPatch {
    #[serde(skip_serializing_if = "Option::is_none")]
    a: Option<ButtonPatch>,
    #[serde(skip_serializing_if = "Option::is_none")]
    b: Option<ButtonPatch>,
    #[serde(skip_serializing_if = "Option::is_none")]
    c: Option<ButtonPatch>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pages: Option<Vec<Page, MAX_PAGES>>,
}

pub struct Buttons {
    pub mapping: [Button; 3],
    pub pages: Vec<Page, MAX_PAGES>,
}

impl Default for Buttons {
    fn default() -> Self {
        let mapping = [Action::PreviousPage, Action::NextPage, Action::Refresh]
            .map(|action| Button { action, mqtt: true });
        let pages = [
            Page {
                text: string("Pico Inky\nLocal pages"),
                large: true,
                invert: false,
            },
            Page {
                text: string("A: previous page\nB: next page\nC: full refresh"),
                large: true,
                invert: false,
            },
        ]
        .into_iter()
        .collect();
        Self { mapping, pages }
    }
}

impl Buttons {
    fn apply(&mut self, patch: ButtonsPatch) {
        for (binding, patch) in self.mapping.iter_mut().zip([patch.a, patch.b, patch.c]) {
            if let Some(patch) = patch {
                binding.apply(patch);
            }
        }
        if let Some(pages) = patch.pages {
            self.pages = pages;
        }
    }
}

#[derive(Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Patch {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wifi: Option<WifiPatch>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub http: Option<HttpPatch>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display: Option<DisplayPatch>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mqtt: Option<MqttPatch>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub home_assistant: Option<HomeAssistantPatch>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub buttons: Option<ButtonsPatch>,
}

#[derive(Default)]
pub struct Settings {
    pub wifi: Wifi,
    pub http: Http,
    pub display: Display,
    pub mqtt: Mqtt,
    pub home_assistant: HomeAssistant,
    pub buttons: Buttons,
}

impl Settings {
    pub fn apply(&mut self, patch: Patch) {
        if let Some(wifi) = patch.wifi {
            self.wifi.apply(wifi);
        }
        if let Some(http) = patch.http {
            self.http.apply(http);
        }
        if let Some(display) = patch.display {
            self.display.apply(display);
        }
        if let Some(mqtt) = patch.mqtt {
            self.mqtt.apply(mqtt);
        }
        if let Some(ha) = patch.home_assistant {
            self.home_assistant.apply(ha);
        }
        if let Some(buttons) = patch.buttons {
            self.buttons.apply(buttons);
        }
    }

    pub fn validate(&self, mqtt_compiled: bool) -> Result<(), &'static str> {
        let wifi = &self.wifi;
        let http = &self.http;
        let display = &self.display;
        let mqtt = &self.mqtt;
        let ha = &self.home_assistant;

        if !wifi.password.is_empty() && wifi.password.len() < 8 {
            return Err("Wi-Fi WPA2 passphrase must be 8–63 bytes");
        }
        if wifi.hostname.is_empty()
            || wifi.hostname.starts_with('-')
            || wifi.hostname.ends_with('-')
            || !wifi
                .hostname
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        {
            return Err("invalid Wi-Fi hostname");
        }
        if wifi.prefix > 32
            || (!wifi.address.is_empty() && wifi.address.parse::<Ipv4Addr>().is_err())
            || (!wifi.gateway.is_empty() && wifi.gateway.parse::<Ipv4Addr>().is_err())
            || wifi.dns.iter().any(|ip| ip.parse::<Ipv4Addr>().is_err())
            || (wifi.address.is_empty() && (!wifi.gateway.is_empty() || !wifi.dns.is_empty()))
        {
            return Err("invalid static IPv4 settings");
        }
        if http.port == 0 || !http.bearer_token.bytes().all(|b| b.is_ascii_graphic()) {
            return Err("invalid HTTP port or bearer token");
        }
        if http.allow_reboot && http.bearer_token.is_empty() {
            return Err("HTTP reboot requires a bearer token");
        }
        if !(1000..=3_600_000).contains(&display.min_interval_ms)
            || !(128..=crate::draw::MAX_DOCUMENT_BYTES).contains(&display.max_draw_bytes)
            || !(1..=crate::draw::MAX_ELEMENTS).contains(&display.max_draw_elements)
        {
            return Err("invalid display limits");
        }
        if mqtt.enabled && !mqtt_compiled {
            return Err("MQTT is omitted from this build");
        }
        if mqtt.port == 0
            || mqtt.broker.is_empty()
            || !mqtt
                .broker
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.'))
        {
            return Err("invalid MQTT broker or port");
        }
        if mqtt.username.contains('\0') || (mqtt.username.is_empty() && !mqtt.password.is_empty()) {
            return Err("invalid MQTT credentials");
        }
        if !valid_topic(&mqtt.device_id)
            || mqtt.device_id.contains('/')
            || !valid_topic(&mqtt.topic_prefix)
            || !valid_topic(&ha.discovery_prefix)
            || !valid_topic(&ha.birth_topic)
        {
            return Err("invalid MQTT device ID or topic");
        }
        if self
            .buttons
            .pages
            .iter()
            .any(|page| validate_text(&page.text).is_err())
        {
            return Err("invalid local page text");
        }
        Ok(())
    }
}

fn valid_topic(value: &str) -> bool {
    value.split('/').all(|segment| {
        !segment.is_empty()
            && segment
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
    })
}

pub fn parse_json(bytes: &[u8]) -> Result<Patch, &'static str> {
    if bytes.len() > MAX_DOCUMENT_BYTES {
        return Err("settings document exceeds byte limit");
    }
    let mut scratch = [0; MAX_DOCUMENT_BYTES];
    let (patch, read) = serde_json_core::from_slice_escaped(bytes, &mut scratch)
        .map_err(|_| "invalid settings JSON or unknown setting")?;
    if !bytes[read..].iter().all(u8::is_ascii_whitespace) {
        return Err("unexpected data after settings JSON");
    }
    Ok(patch)
}

/// Decode the form's single `config` field in place.
pub fn decode_form(body: &mut [u8]) -> Result<&[u8], &'static str> {
    if !body.starts_with(b"config=") {
        return Err("expected one config form field");
    }
    let value = &mut body[7..];
    let (mut read, mut write) = (0, 0);
    while read < value.len() {
        let byte = match value[read] {
            b'&' => return Err("expected one config form field"),
            b'+' => b' ',
            b'%' => {
                let hex = value
                    .get(read + 1..read + 3)
                    .ok_or("invalid form encoding")?;
                let high = (hex[0] as char)
                    .to_digit(16)
                    .ok_or("invalid form encoding")?;
                let low = (hex[1] as char)
                    .to_digit(16)
                    .ok_or("invalid form encoding")?;
                read += 2;
                ((high << 4) | low) as u8
            }
            byte => byte,
        };
        value[write] = byte;
        write += 1;
        read += 1;
    }
    Ok(&value[..write])
}

#[derive(Clone, Copy)]
pub enum PageStep {
    Previous,
    Next,
}

impl PageStep {
    pub fn select(self, shown: Option<usize>, count: usize) -> Option<usize> {
        if count == 0 {
            return None;
        }
        Some(match (self, shown) {
            (Self::Next, Some(index)) if index < count - 1 => index + 1,
            (Self::Previous, Some(index)) if (1..count).contains(&index) => index - 1,
            (Self::Next, _) => 0,
            (Self::Previous, _) => count - 1,
        })
    }
}

pub mod record {
    use super::MAX_DOCUMENT_BYTES;

    const MAGIC: [u8; 4] = *b"IK01";
    pub const HEADER_BYTES: usize = 16;

    pub struct Header {
        pub sequence: u32,
        pub len: usize,
        checksum: u32,
    }

    impl Header {
        pub fn encode(sequence: u32, bytes: &[u8]) -> [u8; HEADER_BYTES] {
            let mut raw = [0; HEADER_BYTES];
            raw[..4].copy_from_slice(&MAGIC);
            raw[4..8].copy_from_slice(&sequence.to_le_bytes());
            raw[8..12].copy_from_slice(&(bytes.len() as u32).to_le_bytes());
            raw[12..].copy_from_slice(&checksum(sequence, bytes).to_le_bytes());
            raw
        }

        pub fn decode(raw: [u8; HEADER_BYTES]) -> Option<Self> {
            if raw[..4] != MAGIC {
                return None;
            }
            let sequence = u32::from_le_bytes(raw[4..8].try_into().ok()?);
            let len = u32::from_le_bytes(raw[8..12].try_into().ok()?) as usize;
            if !(2..=MAX_DOCUMENT_BYTES).contains(&len) {
                return None;
            }
            let checksum = u32::from_le_bytes(raw[12..].try_into().ok()?);
            Some(Self {
                sequence,
                len,
                checksum,
            })
        }

        pub fn matches(&self, bytes: &[u8]) -> bool {
            bytes.len() == self.len && checksum(self.sequence, bytes) == self.checksum
        }
    }

    pub fn newer(a: u32, b: u32) -> bool {
        a != b && a.wrapping_sub(b) < 1 << 31
    }

    fn checksum(sequence: u32, bytes: &[u8]) -> u32 {
        // FNV-1a detects incomplete or corrupted writes.
        sequence
            .to_le_bytes()
            .iter()
            .chain(&(bytes.len() as u32).to_le_bytes())
            .chain(bytes)
            .fold(0x811c_9dc5, |hash, byte| {
                (hash ^ u32::from(*byte)).wrapping_mul(0x0100_0193)
            })
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn rejects_blank_interrupted_and_corrupted_records() {
            assert!(Header::decode([0xff; HEADER_BYTES]).is_none());
            let mut header = Header::encode(1, b"{}");
            let parsed = Header::decode(header).unwrap();
            assert!(parsed.matches(b"{}"));
            assert!(!parsed.matches(b"{ "));
            assert!(!parsed.matches(b"{"));
            header[8..12].fill(0xff);
            assert!(Header::decode(header).is_none());
        }

        #[test]
        fn newer_record_is_selected_even_after_counter_wrap() {
            assert!(newer(2, 1));
            assert!(newer(0, u32::MAX));
            assert!(!newer(u32::MAX, 0));
            assert!(!newer(1, 1));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn button_options_and_local_pages_overlay_defaults_independently() {
        let mut settings = Settings::default();
        settings.apply(parse_json(br#"{"buttons":{"a":{"mqtt":false},"c":{"action":"clear"},"pages":[{"text":"Home"}]}}"#).unwrap());
        assert!(matches!(
            settings.buttons.mapping[0].action,
            Action::PreviousPage
        ));
        assert!(!settings.buttons.mapping[0].mqtt);
        assert!(matches!(settings.buttons.mapping[2].action, Action::Clear));
        assert!(settings.buttons.mapping[2].mqtt);
        assert_eq!(settings.buttons.pages[0].text, "Home");
        assert!(settings.validate(false).is_ok());
    }

    #[test]
    fn page_navigation_wraps_and_handles_an_empty_list() {
        assert_eq!(PageStep::Next.select(None, 3), Some(0));
        assert_eq!(PageStep::Previous.select(None, 3), Some(2));
        assert_eq!(PageStep::Next.select(Some(1), 3), Some(2));
        assert_eq!(PageStep::Previous.select(Some(1), 3), Some(0));
        assert_eq!(PageStep::Next.select(Some(2), 3), Some(0));
        assert_eq!(PageStep::Previous.select(Some(0), 3), Some(2));
        assert_eq!(PageStep::Next.select(None, 0), None);
    }

    #[test]
    fn configuration_rejects_bad_fields_and_decodes_the_matching_form() {
        let mut settings = Settings::default();
        let mut form = *b"config=%7B%22buttons%22%3A%7B%22pages%22%3A%5B%7B%22text%22%3A%22Good+morning%22%7D%5D%7D%7D";
        settings.apply(parse_json(decode_form(&mut form).unwrap()).unwrap());
        assert_eq!(settings.buttons.pages[0].text, "Good morning");
        let mut bad_escape = *b"config=%zz";
        let mut extra_field = *b"config=%7B%7D&extra=1";
        assert!(decode_form(&mut bad_escape).is_err());
        assert!(decode_form(&mut extra_field).is_err());
        assert!(parse_json(br#"{"buttons":{"a":{"action":"erase"}}}"#).is_err());
        Settings::default().validate(true).unwrap();
        settings.apply(parse_json(br#"{"http":{"port":0}}"#).unwrap());
        assert!(settings.validate(true).is_err());
    }
}
