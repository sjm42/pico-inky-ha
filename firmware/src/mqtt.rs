use core::{num::NonZero, str::FromStr};

use embassy_futures::select::{Either, select};
use embassy_net::{IpAddress, Ipv4Address, Stack, dns::DnsQueryType, tcp::TcpSocket};
use embassy_time::{Duration, Instant, Timer, with_timeout};
use inky_core::{
    capabilities::CAPABILITIES_BYTES,
    discovery::{DISCOVERY_BYTES, Discovery, ENTITIES, RESTART, topic},
    protocol::{Command, encode_text_state, plain_text, validate_frame},
};
use rust_mqtt::{
    Bytes,
    buffer::BumpBuffer,
    client::{
        Client,
        event::Event,
        options::{
            AckMode, AckOptions, ConnectOptions, PublicationOptions, RetainHandling,
            SubscriptionOptions, TopicReference, WillOptions,
        },
    },
    config::KeepAlive,
    types::{IdentifiedQoS, MqttBinary, MqttString, ReasonCode, TopicFilter, TopicName},
};

use crate::{
    buttons::EVENTS,
    config,
    diagnostics::{self, MQTT_ONLINE, MQTT_REJECTED},
    display::{self, Rejected},
};

const PACKET_BYTES: usize = 5632;
const IO_TIMEOUT: Duration = Duration::from_secs(8);
const STATUS_INTERVAL: Duration = Duration::from_secs(5);
type MqttClient<'c, 's, 'd> =
    Client<'static, 'c, &'s mut TcpSocket<'d>, BumpBuffer<'c>, 2, 4, 1, 0, 0, 0, 0>;
type Error = &'static str;

#[embassy_executor::task]
pub async fn run(stack: Stack<'static>) -> ! {
    let conf = config::get();
    let (mqtt, ha) = (&conf.mqtt, &conf.home_assistant);
    let base =
        topic(mqtt.topic_prefix.as_str(), mqtt.device_id.as_str()).expect("MQTT base topic length");
    let discovery = Discovery {
        prefix: ha.discovery_prefix.as_str(),
        base: base.as_str(),
        id: mqtt.device_id.as_str(),
        firmware: env!("CARGO_PKG_VERSION"),
    };
    let mut backoff = 1;
    let mut packet_buffer = [0; PACKET_BYTES];
    let mut rx = [0; 4096];
    let mut tx = [0; 2048];
    loop {
        stack.wait_link_up().await;
        stack.wait_config_up().await;
        let started = Instant::now();
        let result = async {
            let broker = if let Ok(ip) = Ipv4Address::from_str(mqtt.broker.as_str()) {
                IpAddress::Ipv4(ip)
            } else {
                *with_timeout(
                    IO_TIMEOUT,
                    stack.dns_query(mqtt.broker.as_str(), DnsQueryType::A),
                )
                .await
                .map_err(|_| "DNS timeout")?
                .map_err(|_| "DNS failure")?
                .first()
                .ok_or("no broker IPv4 address")?
            };
            let mut socket = TcpSocket::new(stack, &mut rx, &mut tx);
            socket.set_timeout(Some(Duration::from_secs(25)));
            with_timeout(IO_TIMEOUT, socket.connect((broker, mqtt.port)))
                .await
                .map_err(|_| "TCP connect timeout")?
                .map_err(|_| "TCP connect failure")?;
            let result = session(&mut socket, stack, discovery, &mut packet_buffer).await;
            MQTT_ONLINE.lock(|state| state.set(false));
            EVENTS.clear();
            socket.abort();
            let _ = with_timeout(Duration::from_secs(1), socket.flush()).await;
            result
        }
        .await;
        if let Err(message) = result {
            defmt::warn!("MQTT connection ended: {}", message);
        }
        if started.elapsed() > Duration::from_secs(30) {
            backoff = 1;
        }
        Timer::after_secs(backoff).await;
        backoff = (backoff * 2).min(60);
    }
}

async fn session(
    socket: &mut TcpSocket<'_>,
    stack: Stack<'_>,
    config: Discovery<'_>,
    buffer: &mut [u8],
) -> Result<(), Error> {
    let conf = crate::config::get();
    let (mqtt, ha) = (&conf.mqtt, &conf.home_assistant);
    let available = topic(config.base, "availability").unwrap();
    let commands = topic(config.base, "set/+").unwrap();
    let state = topic(config.base, "state").unwrap();
    let capabilities = topic(config.base, "capabilities").unwrap();
    let text_state = topic(config.base, "state/text").unwrap();
    let button = topic(config.base, "event/button").unwrap();
    let client_id = topic("pico-inky-ha", mqtt.device_id.as_str()).unwrap();
    let mut buffer = BumpBuffer::new(buffer);
    let mut client = MqttClient::new(&mut buffer);
    client.ack_manually_when(&|_| true);
    let will = WillOptions::new(
        topic_name(&available),
        MqttBinary::try_from(b"offline".as_slice()).unwrap(),
    )
    .at_least_once()
    .retain();
    let mut options = ConnectOptions::new()
        .clean_start()
        .keep_alive(KeepAlive::Seconds(NonZero::new(20).unwrap()))
        .maximum_packet_size(NonZero::new(PACKET_BYTES as u32).unwrap())
        .will(will);
    if !mqtt.username.is_empty() {
        options = options.user_name(MqttString::from_str(mqtt.username.as_str()).unwrap());
    }
    if !mqtt.password.is_empty() {
        options = options.password(MqttBinary::try_from(mqtt.password.as_bytes()).unwrap());
    }
    with_timeout(
        IO_TIMEOUT,
        client.connect(
            socket,
            &options,
            Some(MqttString::from_str(&client_id).unwrap()),
        ),
    )
    .await
    .map_err(|_| "CONNACK timeout")?
    .map_err(|_| "CONNECT rejected")?;
    // The CONNACK result was dropped, and the zero topic-alias limits prevent
    // session state from retaining borrowed strings from the receive buffer.
    unsafe { client.buffer_mut().reset() };
    let ping_interval = match client.shared_config().keep_alive {
        KeepAlive::Seconds(seconds) => Duration::from_millis(u64::from(seconds.get()) * 500),
        KeepAlive::Infinite => Duration::from_secs(10),
    };
    let command_options = SubscriptionOptions::new()
        .at_least_once()
        .retain_as_published()
        .retain_handling(RetainHandling::NeverSend);
    subscribe(&mut client, &commands, &command_options).await?;
    if ha.enabled {
        subscribe(
            &mut client,
            ha.birth_topic.as_str(),
            &SubscriptionOptions::new().at_least_once(),
        )
        .await?;
    }

    let mut subscriptions = 1 + usize::from(ha.enabled);
    let subscribed_by = Instant::now() + IO_TIMEOUT;
    let mut puback_by = None;
    let mut next_ping = Instant::now() + ping_interval;
    let mut ping_by = None;
    let mut online = false;
    let mut state_due = Instant::now();
    let mut capabilities_due = true;
    let mut text_revision = None;
    let mut entity = 0;
    let mut discovery_requested = ha.enabled;
    let mut rediscovery_after = Instant::now();
    let mut recent = [None; 8];
    let mut recent_index = 0;
    let mut payload = [0; CAPABILITIES_BYTES];
    loop {
        let now = Instant::now();
        if subscriptions != 0 && now >= subscribed_by {
            return Err("SUBACK timeout");
        }
        if puback_by.is_some_and(|deadline| now >= deadline) {
            return Err("PUBACK timeout");
        }
        if ping_by.is_some_and(|deadline| now >= deadline) {
            return Err("PINGRESP timeout");
        }
        if now >= next_ping && ping_by.is_none() {
            with_timeout(IO_TIMEOUT, client.ping())
                .await
                .map_err(|_| "PINGREQ timeout")?
                .map_err(|_| "PINGREQ failed")?;
            next_ping = Instant::now() + ping_interval;
            ping_by = Some(Instant::now() + IO_TIMEOUT);
        }

        if subscriptions == 0 && puback_by.is_none() {
            let sent = if !online {
                publish(&mut client, &available, b"online", true).await?;
                MQTT_ONLINE.lock(|state| state.set(true));
                online = true;
                true
            } else if let Ok(name) = EVENTS.try_receive() {
                let body = match name {
                    "A" => br#"{"event_type":"A"}"#,
                    "B" => br#"{"event_type":"B"}"#,
                    _ => br#"{"event_type":"C"}"#,
                };
                publish(&mut client, &button, body, false).await?;
                true
            } else if discovery_requested && now >= rediscovery_after {
                let current = ENTITIES.get(entity).copied().unwrap_or(RESTART);
                let name = current
                    .topic(config)
                    .map_err(|_| "discovery topic overflow")?;
                let count = if entity == ENTITIES.len() && !mqtt.allow_reboot {
                    // Delete a previously discovered restart entity after disabling it.
                    0
                } else {
                    inky_core::discovery::encode(current, config, &mut payload[..DISCOVERY_BYTES])
                        .map_err(|_| "discovery payload overflow")?
                };
                publish(&mut client, &name, &payload[..count], true).await?;
                entity += 1;
                if entity > ENTITIES.len() {
                    entity = 0;
                    discovery_requested = false;
                    rediscovery_after = Instant::now() + STATUS_INTERVAL;
                    state_due = Instant::now();
                    capabilities_due = true;
                    text_revision = None;
                }
                true
            } else if capabilities_due {
                let count = display::capabilities(&mut payload[..CAPABILITIES_BYTES]);
                publish(&mut client, &capabilities, &payload[..count], true).await?;
                capabilities_due = false;
                true
            } else if now >= state_due {
                let count = diagnostics::json(stack, &mut payload);
                publish(&mut client, &state, &payload[..count], true).await?;
                state_due = Instant::now() + STATUS_INTERVAL;
                true
            } else {
                let (text, revision) = display::visible_text();
                if text_revision == Some(revision) {
                    false
                } else {
                    let count = encode_text_state(text.as_str(), &mut payload)
                        .map_err(|_| "text state overflow")?;
                    publish(&mut client, &text_state, &payload[..count], true).await?;
                    text_revision = Some(revision);
                    true
                }
            };
            if sent {
                puback_by = Some(Instant::now() + IO_TIMEOUT);
            }
        }

        // Only the header reader is cancel-safe. Once it yields a header, read the
        // complete body or abandon the connection on a bounded timeout.
        let header = match select(client.poll_header(), Timer::after_millis(100)).await {
            Either::First(header) => header.map_err(|_| "packet header error")?,
            Either::Second(()) => continue,
        };
        let event = with_timeout(IO_TIMEOUT, client.poll_body(header))
            .await
            .map_err(|_| "packet body timeout")?
            .map_err(|_| "packet body error")?;
        match event {
            Event::Suback(ack) if ack.reason_code.is_success() => {
                subscriptions = subscriptions.saturating_sub(1);
            }
            Event::Suback(_) => return Err("subscription rejected"),
            Event::PublishAcknowledged(_) => puback_by = None,
            Event::PublishRejected(_) => return Err("outbound publication rejected"),
            Event::Pingresp => ping_by = None,
            Event::Publish(publication) => {
                let qos = publication.identified_qos;
                let id = qos.packet_identifier();
                let mut reason = ReasonCode::Success;
                if let TopicReference::Name(name) = &publication.topic {
                    let name = name.as_ref().as_str();
                    let body = publication.message.as_bytes();
                    if ha.enabled && name == ha.birth_topic.as_str() && body == b"online" {
                        discovery_requested = true;
                    } else if let Some(command) = name
                        .strip_prefix(config.base)
                        .and_then(|s| s.strip_prefix("/set/"))
                    {
                        if publication.retain {
                            reason = ReasonCode::NotAuthorized;
                        } else if !(publication.dup && id.is_some() && recent.contains(&id)) {
                            reason = apply(command, body, publication.dup);
                            if reason.is_success() && id.is_some() {
                                recent[recent_index] = id;
                                recent_index = (recent_index + 1) % recent.len();
                            }
                        }
                    }
                }
                if !reason.is_success() {
                    diagnostics::increment(&MQTT_REJECTED);
                }
                if let (AckMode::Manual, IdentifiedQoS::AtLeastOnce(id)) =
                    (publication.ack_mode, qos)
                {
                    with_timeout(
                        IO_TIMEOUT,
                        client.manual_acknowledge(id, reason, &AckOptions::new()),
                    )
                    .await
                    .map_err(|_| "command PUBACK timeout")?
                    .map_err(|_| "command PUBACK failed")?;
                }
            }
            _ => {}
        }
        // Every event has been consumed and no event data escaped this loop.
        // Session state keeps packet identifiers but no receive slices at our alias limits.
        unsafe { client.buffer_mut().reset() };
    }
}

fn topic_name(name: &str) -> TopicName<'_> {
    TopicName::new(MqttString::from_str(name).unwrap()).unwrap()
}

async fn subscribe(
    client: &mut MqttClient<'_, '_, '_>,
    filter: &str,
    options: &SubscriptionOptions<'_>,
) -> Result<(), Error> {
    let filter = TopicFilter::new(MqttString::from_str(filter).unwrap()).unwrap();
    with_timeout(IO_TIMEOUT, client.subscribe(filter, options))
        .await
        .map_err(|_| "SUBSCRIBE timeout")?
        .map_err(|_| "SUBSCRIBE failed")?;
    Ok(())
}

async fn publish(
    client: &mut MqttClient<'_, '_, '_>,
    name: &str,
    body: &[u8],
    retain: bool,
) -> Result<(), Error> {
    let mut options =
        PublicationOptions::new(TopicReference::Name(topic_name(name))).at_least_once();
    if retain {
        options = options.retain();
    }
    with_timeout(IO_TIMEOUT, client.publish(&options, Bytes::Borrowed(body)))
        .await
        .map_err(|_| "PUBLISH timeout")?
        .map_err(|_| "PUBLISH failed")?;
    Ok(())
}

fn apply(command: &str, payload: &[u8], duplicate: bool) -> ReasonCode {
    let result = match command {
        "bitmap" => match validate_frame(payload) {
            Ok(frame) => display::submit(Command::Bitmap(frame)),
            Err(_) => return ReasonCode::PayloadFormatInvalid,
        },
        "draw" => match display::parse_draw(payload) {
            Ok(document) => display::submit_draw(document),
            Err(_) => return ReasonCode::PayloadFormatInvalid,
        },
        "text" => match plain_text(payload) {
            Ok(text) => display::submit(Command::Text(&text)),
            Err(_) => return ReasonCode::PayloadFormatInvalid,
        },
        "clear" if payload == b"PRESS" => display::submit(Command::Clear),
        "refresh" if payload == b"PRESS" => display::submit(Command::Refresh),
        "reboot" if payload == b"PRESS" => {
            if !config::get().mqtt.allow_reboot || duplicate || Instant::now().as_secs() < 30 {
                return ReasonCode::NotAuthorized;
            }
            return if display::schedule_reboot() {
                ReasonCode::Success
            } else {
                ReasonCode::QuotaExceeded
            };
        }
        _ => return ReasonCode::PayloadFormatInvalid,
    };
    match result {
        Ok(()) => ReasonCode::Success,
        Err(Rejected::Busy | Rejected::Rebooting) => ReasonCode::QuotaExceeded,
        Err(Rejected::Unknown) => ReasonCode::ImplementationSpecificError,
    }
}
