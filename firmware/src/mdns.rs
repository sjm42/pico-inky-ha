use embassy_net::{
    IpEndpoint, Ipv4Address, Stack,
    udp::{PacketMetadata, UdpSocket},
};
use embassy_time::{Duration, with_timeout};

use crate::config;

const GROUP: Ipv4Address = Ipv4Address::new(224, 0, 0, 251);
const PORT: u16 = 5353;
const A: u16 = 1;
const IN: u16 = 1;

#[embassy_executor::task]
pub async fn run(stack: Stack<'static>) {
    let mut rx_meta = [PacketMetadata::EMPTY; 2];
    let mut tx_meta = [PacketMetadata::EMPTY; 2];
    let mut rx = [0; 1536];
    let mut tx = [0; 512];
    let mut packet = [0; 768];
    let mut socket = UdpSocket::new(stack, &mut rx_meta, &mut rx, &mut tx_meta, &mut tx);
    if socket.bind(PORT).is_err() {
        defmt::warn!("mDNS socket could not bind");
        return;
    }
    let multicast = IpEndpoint::new(GROUP.into(), PORT);
    let mut name = [0; 71];
    let label = config::get().wifi.hostname.as_bytes();
    name[0] = label.len() as u8;
    name[1..1 + label.len()].copy_from_slice(label);
    name[1 + label.len()..7 + label.len()].copy_from_slice(b"\x05local");
    let name = &name[..8 + label.len()];
    let mut previous = None;
    loop {
        stack.wait_link_up().await;
        stack.wait_config_up().await;
        if !stack.is_link_up() {
            continue;
        }
        let Some(config) = stack.config_v4() else {
            continue;
        };
        let ip = config.address.address();
        if previous != Some(ip) {
            if stack.join_multicast_group(GROUP).is_err() {
                defmt::warn!("mDNS multicast group could not be joined");
                return;
            }
            previous = Some(ip);
            let mut answer = [0; 192];
            let size = response(&mut answer, [0; 2], name, None, ip, false);
            let _ = with_timeout(
                Duration::from_secs(1),
                socket.send_to(&answer[..size], multicast),
            )
            .await;
        }

        let request = with_timeout(Duration::from_secs(2), socket.recv_from(&mut packet)).await;
        if let Ok(Ok((length, metadata))) = request
            && let Some((kind, unicast)) = matching_question(&packet[..length], name)
        {
            let legacy = metadata.endpoint.port != PORT;
            let destination = if legacy || unicast {
                metadata.endpoint
            } else {
                multicast
            };
            let mut answer = [0; 192];
            let id = if legacy {
                [packet[0], packet[1]]
            } else {
                [0; 2]
            };
            let size = response(&mut answer, id, name, legacy.then_some(kind), ip, legacy);
            let _ = with_timeout(
                Duration::from_secs(1),
                socket.send_to(&answer[..size], destination),
            )
            .await;
        }
        if !stack.is_link_up() || !stack.is_config_up() {
            previous = None;
            let _ = stack.leave_multicast_group(GROUP);
        }
    }
}

fn read_u16(bytes: &[u8], offset: usize) -> Option<u16> {
    Some(u16::from_be_bytes(
        bytes.get(offset..offset + 2)?.try_into().ok()?,
    ))
}

fn matching_question(packet: &[u8], name: &[u8]) -> Option<(u16, bool)> {
    // Match standard queries for our IPv4 host record (A or ANY).
    if read_u16(packet, 2)? & 0xf800 != 0 {
        return None;
    }
    let count = read_u16(packet, 4)?;
    let mut position = 12;
    for _ in 0..count {
        let (end, matches) = question_name(packet, position, name)?;
        let kind = read_u16(packet, end)?;
        let class = read_u16(packet, end + 2)?;
        position = end + 4;
        if matches && (kind == A || kind == 255) && (class & 0x7fff == IN || class & 0x7fff == 255)
        {
            return Some((kind, class & 0x8000 != 0));
        }
    }
    None
}

fn question_name(packet: &[u8], start: usize, name: &[u8]) -> Option<(usize, bool)> {
    let mut position = start;
    let mut end = None;
    let mut expected = 0;
    let mut matches = true;
    loop {
        let len = *packet.get(position)? as usize;
        if len & 0xc0 == 0xc0 {
            let pointer = (read_u16(packet, position)? & 0x3fff) as usize;
            if pointer < 12 || pointer >= position {
                return None;
            }
            end.get_or_insert(position + 2);
            position = pointer;
            continue;
        }
        if len > 63 {
            return None;
        }
        let label = packet.get(position..position + 1 + len)?;
        matches &= name
            .get(expected..expected + label.len())
            .is_some_and(|want| label.eq_ignore_ascii_case(want));
        position += label.len();
        expected += label.len();
        if len == 0 {
            return Some((end.unwrap_or(position), matches && expected == name.len()));
        }
    }
}

fn response(
    out: &mut [u8; 192],
    id: [u8; 2],
    name: &[u8],
    question: Option<u16>,
    ip: Ipv4Address,
    legacy: bool,
) -> usize {
    out[..12].copy_from_slice(&[
        id[0],
        id[1],
        0x84,
        0,
        0,
        u8::from(question.is_some()),
        0,
        1,
        0,
        0,
        0,
        0,
    ]);
    let mut cursor = 12;
    if let Some(question) = question {
        out[cursor..cursor + name.len()].copy_from_slice(name);
        cursor += name.len();
        out[cursor..cursor + 2].copy_from_slice(&question.to_be_bytes());
        out[cursor + 2..cursor + 4].copy_from_slice(&IN.to_be_bytes());
        cursor += 4;
        out[cursor..cursor + 2].copy_from_slice(&[0xc0, 12]);
        cursor += 2;
    } else {
        out[cursor..cursor + name.len()].copy_from_slice(name);
        cursor += name.len();
    }
    let class: u16 = if legacy { IN } else { 0x8000 | IN };
    let ttl: u32 = if legacy { 10 } else { 120 };
    out[cursor..cursor + 2].copy_from_slice(&A.to_be_bytes());
    out[cursor + 2..cursor + 4].copy_from_slice(&class.to_be_bytes());
    out[cursor + 4..cursor + 8].copy_from_slice(&ttl.to_be_bytes());
    out[cursor + 8..cursor + 10].copy_from_slice(&4u16.to_be_bytes());
    out[cursor + 10..cursor + 14].copy_from_slice(&ip.octets());
    cursor + 14
}
