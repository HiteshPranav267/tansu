//! Packet captures: classic pcap and pcapng files. `decode.rs` turns the bytes
//! of each packet into a row of the table.

use serde::Serialize;

use super::pcap_decode::decode;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Packet {
    /// 1-based, like Wireshark.
    pub n: usize,
    /// Seconds since the first packet.
    pub t: f64,
    pub src: String,
    pub dst: String,
    pub proto: String,
    pub len: usize,
    pub info: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Capture {
    pub packets: Vec<Packet>,
    /// Packets in the file (the table stops at a limit).
    pub total: usize,
}

const MAX_ROWS: usize = 20_000;

struct Raw<'a> {
    /// Ticks of the capture clock and the length of one, in seconds. Kept
    /// apart so subtracting the first packet's time loses no precision.
    ticks: u64,
    step: f64,
    link: u32,
    len: usize,
    data: &'a [u8],
}

pub fn parse(bytes: &[u8]) -> Result<Capture, String> {
    let mut packets = Vec::new();
    let mut total = 0;
    let mut start = None;
    each(bytes, |raw| {
        total += 1;
        if total <= MAX_ROWS {
            let t0 = *start.get_or_insert(raw.ticks);
            let d = decode(raw.link, raw.data);
            packets.push(Packet {
                n: total,
                t: raw.ticks.wrapping_sub(t0) as i64 as f64 * raw.step,
                src: d.src,
                dst: d.dst,
                proto: d.proto,
                len: raw.len,
                info: d.info,
            });
        }
        true
    })?;
    Ok(Capture { packets, total })
}

/// The bytes of packet `n` (1-based), for the hex view.
pub fn packet_bytes(bytes: &[u8], n: usize) -> Result<Vec<u8>, String> {
    let mut i = 0;
    let mut found = None;
    each(bytes, |raw| {
        i += 1;
        if i == n {
            found = Some(raw.data.to_vec());
        }
        found.is_none()
    })?;
    found.ok_or_else(|| format!("no packet {n}"))
}

/// Call `f` for every packet until it returns false. A file cut short (a
/// capture that was interrupted) just ends early.
fn each(b: &[u8], mut f: impl FnMut(Raw) -> bool) -> Result<(), String> {
    let magic = b.get(..4).ok_or("the file is empty")?;
    let (le, nano) = match magic {
        [0x0a, 0x0d, 0x0d, 0x0a] => {
            each_ng(b, f);
            return Ok(());
        }
        [0xd4, 0xc3, 0xb2, 0xa1] => (true, false),
        [0x4d, 0x3c, 0xb2, 0xa1] => (true, true),
        [0xa1, 0xb2, 0xc3, 0xd4] => (false, false),
        [0xa1, 0xb2, 0x3c, 0x4d] => (false, true),
        _ => return Err("not a pcap or pcapng file".into()),
    };
    let (per_second, step) = if nano {
        (1_000_000_000, 1e-9)
    } else {
        (1_000_000, 1e-6)
    };
    let at = |o: usize| read_u32(b, o, le);
    let link = at(20).ok_or("the file header is incomplete")? & 0xffff;
    let mut o = 24;
    while let (Some(sec), Some(frac), Some(cap), Some(len)) =
        (at(o), at(o + 4), at(o + 8), at(o + 12))
    {
        let Some(data) = b.get(o + 16..o + 16 + cap as usize) else {
            break;
        };
        let raw = Raw {
            ticks: sec as u64 * per_second + frac as u64,
            step,
            link,
            len: len as usize,
            data,
        };
        if !f(raw) {
            break;
        }
        o += 16 + cap as usize;
    }
    Ok(())
}

/// pcapng: a list of blocks; interfaces carry the link type and time step.
fn each_ng(b: &[u8], mut f: impl FnMut(Raw) -> bool) {
    let mut le = true;
    let mut ifaces: Vec<(u32, f64)> = Vec::new();
    let mut o = 0;
    while o + 12 <= b.len() {
        if b[o..o + 4] == [0x0a, 0x0d, 0x0d, 0x0a] {
            le = b[o + 8..o + 12] == [0x4d, 0x3c, 0x2b, 0x1a];
            ifaces.clear();
        }
        let kind = read_u32(b, o, le).unwrap_or(0);
        let size = read_u32(b, o + 4, le).unwrap_or(0) as usize;
        if size < 12 || o + size > b.len() {
            return;
        }
        let body = &b[o + 8..o + size - 4];
        let w = |i: usize| read_u32(body, i, le).unwrap_or(0);
        let raw = match kind {
            // Interface description
            1 => {
                let link = read_u16(body, 0, le).unwrap_or(1) as u32;
                ifaces.push((link, time_step(body.get(8..).unwrap_or_default(), le)));
                None
            }
            // Enhanced packet
            6 if body.len() >= 20 => {
                let (link, step) = ifaces.get(w(0) as usize).copied().unwrap_or((1, 1e-6));
                let Some(data) = body.get(20..20 + w(12) as usize) else {
                    return;
                };
                Some(Raw {
                    ticks: ((w(4) as u64) << 32) | w(8) as u64,
                    step,
                    link,
                    len: w(16) as usize,
                    data,
                })
            }
            // Simple packet: no time stamp
            3 => {
                let len = w(0) as usize;
                let data = body.get(4..).unwrap_or_default();
                Some(Raw {
                    ticks: 0,
                    step: 0.0,
                    link: ifaces.first().map_or(1, |i| i.0),
                    len,
                    data: &data[..data.len().min(len)],
                })
            }
            _ => None,
        };
        if raw.is_some_and(|r| !f(r)) {
            return;
        }
        o += size;
    }
}

/// The `if_tsresol` option: 10^-n or 2^-n seconds per tick (default µs).
fn time_step(mut opts: &[u8], le: bool) -> f64 {
    while let (Some(code), Some(len)) = (read_u16(opts, 0, le), read_u16(opts, 2, le)) {
        if code == 0 {
            break;
        }
        if let (9, Some(&v)) = (code, opts.get(4)) {
            let n = (v & 0x7f) as i32;
            let base: f64 = if v & 0x80 != 0 { 2.0 } else { 10.0 };
            return base.powi(-n);
        }
        let next = 4 + (len as usize).div_ceil(4) * 4;
        opts = opts.get(next..).unwrap_or_default();
    }
    1e-6
}

pub(super) fn read_u32(b: &[u8], o: usize, le: bool) -> Option<u32> {
    let v: [u8; 4] = b.get(o..o + 4)?.try_into().ok()?;
    Some(if le {
        u32::from_le_bytes(v)
    } else {
        u32::from_be_bytes(v)
    })
}

pub(super) fn read_u16(b: &[u8], o: usize, le: bool) -> Option<u16> {
    let v: [u8; 2] = b.get(o..o + 2)?.try_into().ok()?;
    Some(if le {
        u16::from_le_bytes(v)
    } else {
        u16::from_be_bytes(v)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn classic(link: u32, packets: &[(u32, u32, &[u8])]) -> Vec<u8> {
        let mut f = vec![0xd4, 0xc3, 0xb2, 0xa1, 2, 0, 4, 0];
        f.extend([0; 8]);
        f.extend(65535u32.to_le_bytes());
        f.extend(link.to_le_bytes());
        for (s, us, data) in packets {
            let n = data.len() as u32;
            for v in [*s, *us, n, n] {
                f.extend(v.to_le_bytes());
            }
            f.extend(*data);
        }
        f
    }

    fn ipv4(proto: u8, payload: &[u8]) -> Vec<u8> {
        let total = (20 + payload.len()) as u16;
        let mut p = vec![0x45, 0];
        p.extend(total.to_be_bytes());
        p.extend([0, 0, 0, 0, 64, proto, 0, 0, 10, 0, 0, 1, 10, 0, 0, 2]);
        p.extend(payload);
        p
    }

    #[test]
    fn reads_dns_over_ethernet() {
        let mut udp = vec![0x30, 0x39, 0, 53, 0, 0, 0, 0];
        udp.extend([0, 1, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0]);
        udp.extend(b"\x03pes\x03edu\x00\x00\x01\x00\x01");
        let mut eth = vec![0xff; 6];
        eth.extend([2, 0, 0, 0, 0, 1, 8, 0]);
        eth.extend(ipv4(17, &udp));
        let file = classic(1, &[(100, 0, &eth), (100, 250_000, &eth)]);
        let c = parse(&file).unwrap();
        assert_eq!(c.total, 2);
        let p = &c.packets[1];
        assert_eq!(
            (p.n, p.proto.as_str(), p.src.as_str()),
            (2, "DNS", "10.0.0.1")
        );
        assert_eq!(p.info, "Query A pes.edu");
        assert!((p.t - 0.25).abs() < 1e-9);
        assert_eq!(packet_bytes(&file, 1).unwrap(), eth);
        assert!(packet_bytes(&file, 3).is_err());
    }

    #[test]
    fn reads_tcp_flags_and_http() {
        let mut syn = vec![
            0x1f, 0x90, 0, 80, 0, 0, 0, 7, 0, 0, 0, 0, 0x50, 2, 0, 0, 0, 0, 0, 0,
        ];
        let c = parse(&classic(101, &[(0, 0, &ipv4(6, &syn))])).unwrap();
        assert_eq!(c.packets[0].info, "8080 → 80 [SYN] seq=7 ack=0 len=0");
        syn.extend(b"GET /x HTTP/1.1\r\nHost: a\r\n");
        let c = parse(&classic(101, &[(0, 0, &ipv4(6, &syn))])).unwrap();
        assert_eq!(c.packets[0].proto, "HTTP");
        assert_eq!(c.packets[0].info, "GET /x HTTP/1.1");
    }

    #[test]
    fn reads_can_frames() {
        let frame = [0, 0, 1, 0x23, 3, 0, 0, 0, 0xde, 0xad, 0xbe];
        let c = parse(&classic(227, &[(0, 0, &frame)])).unwrap();
        assert_eq!(c.packets[0].src, "0x123");
        assert_eq!(c.packets[0].info, "[3] DE AD BE");
    }

    #[test]
    fn reads_pcapng_with_nanosecond_clock() {
        let block = |kind: u32, body: &[u8]| {
            let mut b = kind.to_le_bytes().to_vec();
            let size = (12 + body.len()) as u32;
            b.extend(size.to_le_bytes());
            b.extend(body);
            b.extend(size.to_le_bytes());
            b
        };
        let mut section = vec![0x4d, 0x3c, 0x2b, 0x1a, 1, 0, 0, 0];
        section.extend([0xff; 8]);
        let mut f = block(0x0a0d_0d0a, &section);
        let iface = [227, 0, 0, 0, 0, 0, 0, 0, 9, 0, 1, 0, 9, 0, 0, 0, 0, 0, 0, 0];
        f.extend(block(1, &iface));
        for ns in [0u32, 1500] {
            let mut body = vec![0u8, 0, 0, 0, 0, 0, 0, 0x18]; // a present-day epoch
            body.extend(ns.to_le_bytes());
            body.extend(8u32.to_le_bytes());
            body.extend(8u32.to_le_bytes());
            body.extend([0, 0, 0, 1, 0, 0, 0, 0]);
            f.extend(block(6, &body));
        }
        let c = parse(&f).unwrap();
        assert_eq!(c.packets.len(), 2);
        assert!((c.packets[1].t - 1.5e-6).abs() < 1e-12);
    }

    #[test]
    fn broken_files_do_not_panic() {
        assert!(parse(b"hello world").is_err());
        assert!(parse(b"").is_err());
        let tcp = ipv4(6, &[0; 25]);
        let udp = ipv4(17, &[0; 25]);
        let file = classic(101, &[(0, 0, &tcp), (0, 0, &udp)]);
        for n in 0..file.len() {
            let _ = parse(&file[..n]);
        }
        for n in 0..=udp.len() {
            for link in [0, 1, 101, 113, 227] {
                decode(link, &udp[..n]);
            }
        }
    }
}
