//! Packet bytes → source, destination, protocol and a one-line summary.
//! Covers Ethernet, ARP, IPv4/6, TCP, UDP, ICMP, DNS, HTTP, TLS and CAN.
//! Every read is bounds-checked (`get` + `?`), so cut-off packets are safe.

use super::pcap::{read_u16, read_u32};

#[derive(Default)]
pub struct Decoded {
    pub src: String,
    pub dst: String,
    pub proto: String,
    pub info: String,
}

/// Network protocols are big-endian.
fn be16(b: &[u8], o: usize) -> Option<u16> {
    read_u16(b, o, false)
}

/// `link` is the capture's link type (1 = Ethernet, 227 = CAN, …).
pub fn decode(link: u32, b: &[u8]) -> Decoded {
    let d = match link {
        1 => ethernet(b),
        // BSD loopback: 4-byte address family; Linux "cooked": 16 bytes.
        0 => b.get(4..).and_then(ip),
        113 => be16(b, 14).and_then(|t| network(t, b.get(16..)?)),
        12 | 101 | 228 | 229 => ip(b),
        227 => can(b),
        _ => None,
    };
    d.unwrap_or_else(|| Decoded {
        proto: match link {
            1 => "Ethernet".into(),
            249 => "USB".into(),
            105 | 127 => "802.11".into(),
            195 | 230 => "802.15.4".into(),
            n => format!("link {n}"),
        },
        info: format!("{} bytes", b.len()),
        ..Default::default()
    })
}

fn mac(b: &[u8]) -> String {
    let parts: Vec<String> = b.iter().map(|x| format!("{x:02x}")).collect();
    parts.join(":")
}

fn dotted(b: &[u8]) -> String {
    let parts: Vec<String> = b.iter().map(|x| x.to_string()).collect();
    parts.join(".")
}

fn ethernet(b: &[u8]) -> Option<Decoded> {
    let (dst, src) = (mac(b.get(..6)?), mac(b.get(6..12)?));
    let mut kind = be16(b, 12)?;
    let mut o = 14;
    while kind == 0x8100 || kind == 0x88a8 {
        kind = be16(b, o + 2)?; // VLAN tag
        o += 4;
    }
    let body = b.get(o..)?;
    network(kind, body).or_else(|| {
        Some(Decoded {
            src,
            dst,
            proto: match kind {
                0x88cc => "LLDP".into(),
                0x22f0 => "AVTP".into(),
                0x88f7 => "PTP".into(),
                k if k < 1536 => "802.3".into(),
                k => format!("0x{k:04x}"),
            },
            info: format!("{} bytes", body.len()),
        })
    })
}

fn network(kind: u16, b: &[u8]) -> Option<Decoded> {
    match kind {
        0x0800 | 0x86dd => ip(b),
        0x0806 => {
            let (from, to) = (dotted(b.get(14..18)?), dotted(b.get(24..28)?));
            Some(Decoded {
                info: if be16(b, 6)? == 1 {
                    format!("Who has {to}? Tell {from}")
                } else {
                    format!("{from} is at {}", mac(b.get(8..14)?))
                },
                src: from,
                dst: to,
                proto: "ARP".into(),
            })
        }
        _ => None,
    }
}

fn ip(b: &[u8]) -> Option<Decoded> {
    let (src, dst, proto, payload) = match b.first()? >> 4 {
        4 => {
            let head = ((b[0] & 15) * 4) as usize;
            // The packet may be shorter (cut) or longer (Ethernet padding).
            let end = (be16(b, 2)? as usize).min(b.len());
            let body = b.get(head..end).unwrap_or_default();
            // Later fragments have no transport header.
            let fragment = be16(b, 6)? & 0x1fff != 0;
            let p = if fragment { 255 } else { *b.get(9)? };
            (dotted(b.get(12..16)?), dotted(b.get(16..20)?), p, body)
        }
        6 => {
            let v6 = |o: usize| -> Option<String> {
                let a: [u8; 16] = b.get(o..o + 16)?.try_into().ok()?;
                Some(std::net::Ipv6Addr::from(a).to_string())
            };
            let (mut next, mut o) = (*b.get(6)?, 40);
            // Skip extension headers.
            while matches!(next, 0 | 43 | 60) {
                next = *b.get(o)?;
                o += 8 + *b.get(o + 1)? as usize * 8;
            }
            (v6(8)?, v6(24)?, next, b.get(o..)?)
        }
        _ => return None,
    };
    let (proto, info) = transport(proto, payload);
    Some(Decoded {
        src,
        dst,
        proto,
        info,
    })
}

fn transport(proto: u8, b: &[u8]) -> (String, String) {
    let cut = |name: &str| (name.to_string(), "cut short".to_string());
    match proto {
        6 => tcp(b).unwrap_or_else(|| cut("TCP")),
        17 => udp(b).unwrap_or_else(|| cut("UDP")),
        1 | 58 => {
            let v6 = proto == 58;
            let kind = b.first().copied().unwrap_or(0);
            let what = match (v6, kind) {
                (false, 8) | (true, 128) => "Echo request",
                (false, 0) | (true, 129) => "Echo reply",
                (false, 3) | (true, 1) => "Destination unreachable",
                (false, 11) | (true, 3) => "Time exceeded",
                (true, 135) => "Neighbour solicitation",
                (true, 136) => "Neighbour advertisement",
                _ => "",
            };
            let info = if what.is_empty() {
                format!("type {kind}")
            } else {
                what.into()
            };
            (if v6 { "ICMPv6" } else { "ICMP" }.into(), info)
        }
        2 => ("IGMP".into(), String::new()),
        255 => ("IP".into(), "fragment".into()),
        p => (format!("IP {p}"), format!("{} bytes", b.len())),
    }
}

const TCP_FLAGS: [(u8, &str); 6] = [
    (2, "SYN"),
    (1, "FIN"),
    (4, "RST"),
    (8, "PSH"),
    (16, "ACK"),
    (32, "URG"),
];
const HTTP_STARTS: [&str; 6] = ["GET ", "POST ", "PUT ", "HEAD ", "DELETE ", "HTTP/"];

fn tcp(b: &[u8]) -> Option<(String, String)> {
    let (sp, dp) = (be16(b, 0)?, be16(b, 2)?);
    let (seq, ack) = (read_u32(b, 4, false)?, read_u32(b, 8, false)?);
    let head = (b.get(12)? >> 4) as usize * 4;
    let bits = *b.get(13)?;
    let data = b.get(head..).unwrap_or_default();

    // Name the application protocol only when the bytes show it.
    if HTTP_STARTS.iter().any(|p| data.starts_with(p.as_bytes())) {
        let first = data.split(|c| *c == b'\r' || *c == b'\n').next()?;
        let line = String::from_utf8_lossy(first).chars().take(120).collect();
        return Some(("HTTP".into(), line));
    }
    if data.len() > 5 && (20..=23).contains(&data[0]) && data[1] == 3 {
        let what = match (data[0], data[5]) {
            (22, 1) => "Client Hello",
            (22, 2) => "Server Hello",
            (22, _) => "Handshake",
            (21, _) => "Alert",
            (20, _) => "Change Cipher Spec",
            _ => "Application data",
        };
        return Some(("TLS".into(), format!("{sp} → {dp} {what}")));
    }
    let flags: Vec<&str> = TCP_FLAGS
        .iter()
        .filter(|(m, _)| bits & m != 0)
        .map(|(_, n)| *n)
        .collect();
    Some((
        "TCP".into(),
        format!(
            "{sp} → {dp} [{}] seq={seq} ack={ack} len={}",
            flags.join(" "),
            data.len()
        ),
    ))
}

fn udp(b: &[u8]) -> Option<(String, String)> {
    let (sp, dp) = (be16(b, 0)?, be16(b, 2)?);
    let data = b.get(8..)?;
    let has = |p: u16| sp == p || dp == p;
    if has(53) || has(5353) {
        if let Some(info) = dns(data) {
            return Some((if has(53) { "DNS" } else { "mDNS" }.into(), info));
        }
    }
    let name = if has(67) || has(68) {
        "DHCP"
    } else if has(123) {
        "NTP"
    } else {
        "UDP"
    };
    Some((name.into(), format!("{sp} → {dp} len={}", data.len())))
}

fn dns(b: &[u8]) -> Option<String> {
    let flags = be16(b, 2)?;
    let (questions, answers) = (be16(b, 4)?, be16(b, 6)?);
    let what = if flags & 0x8000 == 0 {
        "Query".to_string()
    } else {
        format!("Response, {answers} answers")
    };
    if questions == 0 {
        return Some(what);
    }
    // The name is a list of length-prefixed labels.
    let (mut o, mut name) = (12, String::new());
    loop {
        let n = *b.get(o)? as usize;
        if n == 0 || n >= 0xc0 {
            break;
        }
        if !name.is_empty() {
            name.push('.');
        }
        name.push_str(&String::from_utf8_lossy(b.get(o + 1..o + 1 + n)?));
        o += 1 + n;
    }
    let kind = match be16(b, o + 1)? {
        1 => "A".into(),
        12 => "PTR".into(),
        16 => "TXT".into(),
        28 => "AAAA".into(),
        33 => "SRV".into(),
        65 => "HTTPS".into(),
        k => format!("type {k}"),
    };
    Some(format!("{what} {kind} {name}"))
}

/// Linux SocketCAN: id (with flags), length, data.
fn can(b: &[u8]) -> Option<Decoded> {
    let id = read_u32(b, 0, false)?;
    let len = *b.get(4)? as usize;
    let data = b.get(8..).unwrap_or_default();
    let hex: Vec<String> = data.iter().take(len).map(|x| format!("{x:02X}")).collect();
    Some(Decoded {
        src: if id & 0x8000_0000 != 0 {
            format!("0x{:08X}", id & 0x1fff_ffff)
        } else {
            format!("0x{:03X}", id & 0x7ff)
        },
        dst: String::new(),
        proto: if len > 8 { "CAN FD" } else { "CAN" }.into(),
        info: if id & 0x2000_0000 != 0 {
            "error frame".into()
        } else if id & 0x4000_0000 != 0 {
            format!("[{len}] remote request")
        } else {
            format!("[{len}] {}", hex.join(" "))
        },
    })
}
