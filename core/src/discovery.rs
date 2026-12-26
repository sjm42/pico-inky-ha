use core::fmt::{self, Write};

use heapless::String;
use serde::Serialize;

use crate::protocol::TEXT_BYTES;

pub const DISCOVERY_BYTES: usize = 1024;
pub type Topic = String<192>;

#[derive(Clone, Copy)]
pub struct Discovery<'a> {
    pub prefix: &'a str,
    pub base: &'a str,
    pub id: &'a str,
    pub firmware: &'a str,
}

#[derive(Clone, Copy)]
pub struct Entity {
    pub key: &'static str,
    pub name: &'static str,
    kind: Kind,
    class: Option<&'static str>,
    unit: Option<&'static str>,
}

#[derive(Clone, Copy)]
enum Kind {
    Text,
    Button,
    Sensor(&'static str),
    Event,
}

const fn sensor(
    key: &'static str,
    name: &'static str,
    field: &'static str,
    class: Option<&'static str>,
    unit: Option<&'static str>,
) -> Entity {
    Entity {
        key,
        name,
        kind: Kind::Sensor(field),
        class,
        unit,
    }
}

pub const RESTART: Entity = Entity {
    key: "reboot",
    name: "Restart",
    kind: Kind::Button,
    class: Some("restart"),
    unit: None,
};

pub const ENTITIES: &[Entity] = &[
    Entity {
        key: "text",
        name: "Display text",
        kind: Kind::Text,
        class: None,
        unit: None,
    },
    Entity {
        key: "clear",
        name: "Clear display",
        kind: Kind::Button,
        class: None,
        unit: None,
    },
    Entity {
        key: "refresh",
        name: "Full refresh",
        kind: Kind::Button,
        class: None,
        unit: None,
    },
    sensor(
        "rssi",
        "Wi-Fi RSSI",
        "rssi_dbm",
        Some("signal_strength"),
        Some("dBm"),
    ),
    sensor("uptime", "Uptime", "uptime_s", Some("duration"), Some("s")),
    sensor("ip", "IP address", "ip", None, None),
    sensor("firmware", "Firmware version", "firmware", None, None),
    sensor(
        "refresh_count",
        "Display refresh count",
        "refresh_count",
        None,
        None,
    ),
    sensor(
        "last_refresh",
        "Last refresh uptime",
        "last_refresh_uptime_s",
        Some("duration"),
        Some("s"),
    ),
    sensor("display", "Display status", "display", None, None),
    sensor("error", "Display error", "error", None, None),
    Entity {
        key: "buttons",
        name: "Physical buttons",
        kind: Kind::Event,
        class: Some("button"),
        unit: None,
    },
];

impl Entity {
    pub const fn component(self) -> &'static str {
        match self.kind {
            Kind::Text => "text",
            Kind::Button => "button",
            Kind::Sensor(_) => "sensor",
            Kind::Event => "event",
        }
    }

    pub fn topic(self, config: Discovery<'_>) -> Result<Topic, fmt::Error> {
        let mut topic = Topic::new();
        write!(
            topic,
            "{}/{}/{}/{}/config",
            config.prefix,
            self.component(),
            config.id,
            self.key
        )?;
        Ok(topic)
    }
}

#[derive(Serialize)]
struct Device<'a> {
    identifiers: [&'a str; 1],
    name: &'a str,
    manufacturer: &'static str,
    model: &'static str,
    sw_version: &'a str,
}

#[derive(Serialize)]
struct Payload<'a> {
    name: &'static str,
    unique_id: &'a str,
    default_entity_id: &'a str,
    device: Device<'a>,
    availability_topic: &'a str,
    qos: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    device_class: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    entity_category: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    unit_of_measurement: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    command_topic: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    retain: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    state_topic: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    json_attributes_topic: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    value_template: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    payload_press: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    event_types: Option<[&'static str; 3]>,
}

pub fn topic(base: &str, suffix: &str) -> Result<Topic, fmt::Error> {
    let mut result = Topic::new();
    write!(result, "{base}/{suffix}")?;
    Ok(result)
}

pub fn encode(
    entity: Entity,
    config: Discovery<'_>,
    output: &mut [u8],
) -> Result<usize, fmt::Error> {
    let mut device_id = String::<64>::new();
    let mut unique_id = String::<96>::new();
    let mut entity_id = String::<96>::new();
    let mut device_name = String::<64>::new();
    write!(device_id, "pico_inky_{}", config.id)?;
    write!(unique_id, "{}_{}", device_id, entity.key)?;
    write!(entity_id, "{}.", entity.component())?;
    for c in config.id.chars() {
        entity_id
            .push(if c == '-' {
                '_'
            } else {
                c.to_ascii_lowercase()
            })
            .map_err(|_| fmt::Error)?;
    }
    write!(entity_id, "_{}", entity.key)?;
    write!(device_name, "Inky {}", config.id)?;
    let available = topic(config.base, "availability")?;
    let mut command = Topic::new();
    let mut state = Topic::new();
    let mut template = String::<80>::new();
    let capabilities = topic(config.base, "capabilities")?;
    let mut payload = Payload {
        name: entity.name,
        unique_id: unique_id.as_str(),
        default_entity_id: entity_id.as_str(),
        device: Device {
            identifiers: [device_id.as_str()],
            name: device_name.as_str(),
            manufacturer: "Pimoroni",
            model: "Pico Inky Pack on Raspberry Pi Pico W",
            sw_version: config.firmware,
        },
        availability_topic: available.as_str(),
        qos: 1,
        device_class: entity.class,
        entity_category: None,
        unit_of_measurement: entity.unit,
        command_topic: None,
        retain: None,
        state_topic: None,
        json_attributes_topic: None,
        value_template: None,
        max: None,
        payload_press: None,
        event_types: None,
    };
    match entity.kind {
        Kind::Text => {
            write!(command, "{}/set/text", config.base)?;
            write!(state, "{}/state/text", config.base)?;
            payload.command_topic = Some(command.as_str());
            payload.state_topic = Some(state.as_str());
            payload.value_template = Some("{{ value_json.text }}");
            payload.retain = Some(false);
            payload.max = Some(TEXT_BYTES);
        }
        Kind::Button => {
            write!(command, "{}/set/{}", config.base, entity.key)?;
            payload.command_topic = Some(command.as_str());
            payload.payload_press = Some("PRESS");
            payload.retain = Some(false);
            payload.entity_category = entity.class.map(|_| "config");
        }
        Kind::Sensor(field) => {
            write!(state, "{}/state", config.base)?;
            write!(template, "{{{{ value_json.{field} }}}}")?;
            payload.state_topic = Some(state.as_str());
            payload.value_template = Some(template.as_str());
            payload.entity_category = Some("diagnostic");
            if entity.key == "display" {
                payload.json_attributes_topic = Some(capabilities.as_str());
            }
        }
        Kind::Event => {
            write!(state, "{}/event/button", config.base)?;
            payload.state_topic = Some(state.as_str());
            payload.event_types = Some(["A", "B", "C"]);
        }
    }
    serde_json_core::to_slice(&payload, output).map_err(|_| fmt::Error)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn assert_entity(entity: Entity, config: Discovery<'_>) -> Value {
        let mut bytes = [0; DISCOVERY_BYTES];
        let count = encode(entity, config, &mut bytes).unwrap();
        let data: Value = serde_json::from_slice(&bytes[..count]).unwrap();
        assert_eq!(data["device"]["identifiers"], json!([std_id(config.id)]));
        assert_eq!(data["qos"], 1);
        assert!(entity.topic(config).unwrap().ends_with("/config"));
        data
    }

    fn std_id(id: &str) -> String<64> {
        let mut s = String::new();
        write!(s, "pico_inky_{id}").unwrap();
        s
    }

    #[test]
    fn native_entities_share_device_id_and_address_the_documented_topics() {
        let cfg = Discovery {
            prefix: "homeassistant",
            base: "inky/test",
            id: "test",
            firmware: "0.1.0",
        };
        for entity in ENTITIES.iter().copied().chain([RESTART]) {
            let data = assert_entity(entity, cfg);
            assert_eq!(data["availability_topic"], "inky/test/availability");
            match entity.kind {
                Kind::Text => {
                    assert_eq!(data["command_topic"], "inky/test/set/text");
                    assert_eq!(data["value_template"], "{{ value_json.text }}");
                    assert_eq!(data["max"], 255);
                }
                Kind::Button => {
                    assert_eq!(
                        data["command_topic"],
                        topic("inky/test/set", entity.key).unwrap().as_str()
                    );
                    assert_eq!(data["payload_press"], "PRESS");
                    assert_eq!(data["retain"], false);
                }
                Kind::Event => {
                    assert_eq!(data["default_entity_id"], "event.test_buttons");
                    assert_eq!(data["event_types"], json!(["A", "B", "C"]));
                }
                Kind::Sensor(_) => {
                    assert_eq!(data["state_topic"], "inky/test/state");
                    assert_eq!(data["entity_category"], "diagnostic");
                }
            }
        }
        assert_eq!(
            RESTART.topic(cfg).unwrap().as_str(),
            "homeassistant/button/test/reboot/config"
        );
    }

    #[test]
    fn discovery_fits_maximum_configured_lengths() {
        let base = topic(&"p".repeat_for_test::<80>(), &"i".repeat_for_test::<48>()).unwrap();
        let prefix = "p".repeat_for_test::<48>();
        let id = "i".repeat_for_test::<48>();
        let cfg = Discovery {
            prefix: &prefix,
            base: &base,
            id: &id,
            firmware: "0.1.0",
        };
        for entity in ENTITIES.iter().copied().chain([RESTART]) {
            assert_entity(entity, cfg);
        }
    }

    trait Repeat {
        fn repeat_for_test<const N: usize>(&self) -> String<N>;
    }

    impl Repeat for str {
        fn repeat_for_test<const N: usize>(&self) -> String<N> {
            let mut s = String::new();
            for _ in 0..N {
                s.push_str(self).unwrap();
            }
            s
        }
    }
}
