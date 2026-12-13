//! Touchstone S-parameter files (`.s1p`, `.s2p`, … and version 2 keywords).

use serde::Serialize;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SParam {
    /// `S11`, `S21`…
    pub name: String,
    pub re: Vec<f64>,
    pub im: Vec<f64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Touchstone {
    pub ports: usize,
    /// Reference resistance in ohms.
    pub z0: f64,
    /// S, Y, Z, H or G.
    pub parameter: String,
    /// Hz.
    pub freq: Vec<f64>,
    pub params: Vec<SParam>,
}

#[derive(Clone, Copy)]
enum Format {
    MagAngle,
    DbAngle,
    RealImag,
}

/// `file_name` gives the port count (`x.s2p`) unless the file states it.
pub fn parse(text: &str, file_name: &str) -> Result<Touchstone, String> {
    let mut ports = ports_from_name(file_name);
    let mut unit = 1e9; // the standard's defaults: GHz S MA R 50
    let mut parameter = "S".to_string();
    let mut format = Format::MagAngle;
    let mut z0 = 50.0;
    let mut two_port_21_12 = true;
    let mut seen_option = false;
    let mut numbers: Vec<f64> = Vec::new();

    for line in text.lines() {
        let line = line.split('!').next().unwrap_or_default().trim();
        if line.is_empty() {
            continue;
        }
        if let Some(rest) = line.strip_prefix('[') {
            let (key, value) = rest.split_once(']').unwrap_or((rest, ""));
            match key.trim().to_ascii_lowercase().as_str() {
                "number of ports" => ports = value.trim().parse().ok().or(ports),
                "two-port data order" => two_port_21_12 = value.trim() != "12_21",
                // Impedances may follow on the next lines; data starts here.
                "network data" => numbers.clear(),
                "noise data" | "end" => break,
                "matrix format" if !value.trim().eq_ignore_ascii_case("full") => {
                    return Err("only full matrices are supported".into())
                }
                _ => {}
            }
            continue;
        }
        if let Some(options) = line.strip_prefix('#') {
            if std::mem::replace(&mut seen_option, true) {
                continue; // only the first option line counts
            }
            let mut words = options.split_whitespace();
            while let Some(w) = words.next() {
                match w.to_ascii_uppercase().as_str() {
                    "HZ" => unit = 1.0,
                    "KHZ" => unit = 1e3,
                    "MHZ" => unit = 1e6,
                    "GHZ" => unit = 1e9,
                    "MA" => format = Format::MagAngle,
                    "DB" => format = Format::DbAngle,
                    "RI" => format = Format::RealImag,
                    "R" => z0 = words.next().and_then(|v| v.parse().ok()).unwrap_or(z0),
                    p @ ("S" | "Y" | "Z" | "H" | "G") => parameter = p.into(),
                    _ => {}
                }
            }
            continue;
        }
        for w in line.split_whitespace() {
            numbers.push(w.parse().map_err(|_| format!("not a number: {w}"))?);
        }
    }

    let ports = ports.ok_or("the port count is unknown: name the file .s1p, .s2p, …")?;
    if ports == 0 || ports > 32 {
        return Err(format!("{ports} ports is not supported"));
    }
    // One record = frequency + a pair of numbers per matrix entry. Records may
    // wrap over several lines, so work on the flat list of numbers.
    let size = 1 + 2 * ports * ports;
    let mut params: Vec<SParam> = (1..=ports)
        .flat_map(|r| (1..=ports).map(move |c| (r, c)))
        .map(|(r, c)| {
            // Two-port files list S11 S21 S12 S22 for historical reasons.
            let (r, c) = if ports == 2 && two_port_21_12 {
                (c, r)
            } else {
                (r, c)
            };
            let sep = if ports < 10 { "" } else { "," };
            SParam {
                name: format!("{parameter}{r}{sep}{c}"),
                re: Vec::new(),
                im: Vec::new(),
            }
        })
        .collect();
    let mut freq: Vec<f64> = Vec::new();
    for rec in numbers.chunks_exact(size) {
        let f = rec[0] * unit;
        // Version 1 two-port noise data follows, starting at a lower frequency.
        if freq.last().is_some_and(|last| f <= *last) {
            break;
        }
        freq.push(f);
        for (p, v) in params.iter_mut().zip(rec[1..].as_chunks::<2>().0) {
            let (re, im) = match format {
                Format::RealImag => (v[0], v[1]),
                Format::MagAngle => polar(v[0], v[1]),
                Format::DbAngle => polar(10f64.powf(v[0] / 20.0), v[1]),
            };
            p.re.push(re);
            p.im.push(im);
        }
    }
    if freq.is_empty() {
        return Err("no data points found".into());
    }
    if ports == 2 {
        params.sort_by(|a, b| a.name.cmp(&b.name));
    }
    Ok(Touchstone {
        ports,
        z0,
        parameter,
        freq,
        params,
    })
}

fn polar(mag: f64, deg: f64) -> (f64, f64) {
    let (s, c) = deg.to_radians().sin_cos();
    (mag * c, mag * s)
}

/// `filter.s2p` → 2.
fn ports_from_name(name: &str) -> Option<usize> {
    let ext = name.rsplit('.').next()?.to_ascii_lowercase();
    ext.strip_prefix('s')?.strip_suffix('p')?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_port_order_units_and_noise() {
        let t = parse(
            "! a filter\n# MHz S RI R 75\n\
             1 0.1 0.2  0.3 0.4  0.5 0.6  0.7 0.8\n\
             2 0 0 1 0 0 0 0 0 ! comment\n\
             ! noise data\n1 2.0 0.5 30 0.4\n",
            "x.S2P",
        )
        .unwrap();
        assert_eq!((t.ports, t.z0), (2, 75.0));
        assert_eq!(t.freq, [1e6, 2e6]);
        let names: Vec<&str> = t.params.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["S11", "S12", "S21", "S22"]);
        assert_eq!((t.params[2].re[0], t.params[2].im[0]), (0.3, 0.4)); // S21 is second
        assert_eq!(t.params[1].re[0], 0.5);
    }

    #[test]
    fn db_and_magnitude_formats() {
        let t = parse("# Hz S DB R 50\n10 -20 90\n", "x.s1p").unwrap();
        assert!((t.params[0].im[0] - 0.1).abs() < 1e-12);
        assert!(t.params[0].re[0].abs() < 1e-12);
        let t = parse("1 0.5 180\n", "x.s1p").unwrap();
        assert_eq!(t.freq, [1e9]); // GHz MA by default
        assert!((t.params[0].re[0] + 0.5).abs() < 1e-12);
    }

    #[test]
    fn four_ports_wrap_over_lines() {
        let row = "0.1 0 0.2 0 0.3 0 0.4 0\n";
        let t = parse(&format!("# GHz S RI R 50\n1 {row}{row}{row}{row}"), "x.s4p").unwrap();
        assert_eq!(t.params.len(), 16);
        assert_eq!(t.freq.len(), 1);
        assert_eq!(t.params[3].name, "S14");
        assert_eq!(t.params[3].re, [0.4]);
    }

    #[test]
    fn version_2_keywords() {
        let t = parse(
            "[Version] 2.0\n# GHz S RI R 50\n[Number of Ports] 1\n[Reference]\n75\n\
             [Network Data]\n1 0.5 0\n[End]\n",
            "x.ts",
        )
        .unwrap();
        assert_eq!((t.ports, t.freq.len()), (1, 1));
        assert!(parse("1 2 3", "x.txt").is_err());
        assert!(parse("# GHz\n", "x.s1p").is_err());
    }
}
