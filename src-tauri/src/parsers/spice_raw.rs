//! SPICE `.raw` files (ngspice / Spice3 format), ASCII or binary.
//!
//! A file holds one or more plots (`.op`, `.tran`, `.ac` …). Each has a text
//! header (`Plotname:`, `Flags: real|complex`, `No. Variables:`, the variable
//! list) followed by `Values:` (text) or `Binary:` (little-endian doubles).
//!
//! LTspice writes the same thing with its own habits: the header is usually
//! UTF-16, signals are 32-bit floats beside a 64-bit time, a negative time
//! marks a point its compression kept, "fastaccess" files store one variable
//! after another, and `.step` runs follow each other in one plot.

use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct RawVar {
    pub name: String,
    /// `time`, `frequency`, `voltage`, `current` …
    pub kind: String,
    pub re: Vec<f64>,
    /// Only for complex plots (AC analysis).
    pub im: Option<Vec<f64>>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct RawPlot {
    pub title: String,
    pub name: String,
    pub complex: bool,
    pub points: usize,
    /// LTspice `.step`: several runs in one file.
    pub stepped: bool,
    /// LTspice "fastaccess": stored variable by variable.
    #[serde(skip)]
    fast: bool,
    /// The first variable is the x axis (time, frequency, sweep).
    pub vars: Vec<RawVar>,
}

/// Stop reading more than this many numbers in total (memory guard).
const MAX_VALUES: usize = 8_000_000;

pub fn parse(bytes: &[u8]) -> Result<Vec<RawPlot>, String> {
    let ascii;
    let bytes = match narrow_header(bytes) {
        Some(b) => {
            ascii = b;
            &ascii[..]
        }
        None => bytes,
    };
    let mut plots = Vec::new();
    let mut pos = 0;
    let mut budget = MAX_VALUES;
    while pos < bytes.len() {
        // Skip blank space between plots.
        while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
            pos += 1;
        }
        if pos >= bytes.len() {
            break;
        }
        let (plot, next) = parse_plot(bytes, pos, &mut budget)?;
        plots.extend(split_steps(plot));
        if next <= pos {
            break;
        }
        pos = next;
        if budget == 0 {
            break;
        }
    }
    if plots.is_empty() {
        return Err("no plots in this .raw file".into());
    }
    Ok(plots)
}

/// UTF-16 header (LTspice XVII and later) → the same file with a UTF-8 one.
fn narrow_header(bytes: &[u8]) -> Option<Vec<u8>> {
    let start = if bytes.starts_with(&[0xFF, 0xFE]) {
        2
    } else {
        0
    };
    let wide = |s: &str| {
        s.encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect::<Vec<u8>>()
    };
    if !bytes[start..].starts_with(&wide("Title:")) {
        return None;
    }
    let find = |s: &str| {
        let w = wide(s);
        bytes[start..]
            .windows(w.len())
            .step_by(2)
            .position(|x| x == w)
            .map(|i| start + 2 * i + w.len())
    };
    let text = |b: &[u8]| {
        String::from_utf16_lossy(
            &b.as_chunks::<2>()
                .0
                .iter()
                .map(|c| u16::from_le_bytes(*c))
                .collect::<Vec<_>>(),
        )
    };
    // Binary data starts right after the marker's line; text values are UTF-16 too.
    match find("Binary:\n") {
        Some(end) => {
            let mut out = text(&bytes[start..end]).into_bytes();
            out.extend_from_slice(&bytes[end..]);
            Some(out)
        }
        None => Some(text(&bytes[start..]).into_bytes()),
    }
}

/// A stepped run starts its x axis again: give every run its own plot.
fn split_steps(mut plot: RawPlot) -> Vec<RawPlot> {
    if !plot.stepped {
        return vec![plot];
    }
    let x = &plot.vars[0].re;
    let dir = (x.last().copied().unwrap_or(0.0) - x.first().copied().unwrap_or(0.0)).signum();
    let mut cuts = vec![0];
    cuts.extend((1..x.len()).filter(|&i| (x[i] - x[i - 1]) * dir < 0.0));
    cuts.push(x.len());
    let many = cuts.len() - 1;
    if many < 2 {
        plot.stepped = false;
        return vec![plot];
    }
    cuts.windows(2)
        .take(40)
        .enumerate()
        .map(|(i, w)| RawPlot {
            title: plot.title.clone(),
            name: format!("{} · run {} of {many}", plot.name, i + 1),
            complex: plot.complex,
            stepped: true,
            fast: false,
            points: w[1] - w[0],
            vars: plot
                .vars
                .iter()
                .map(|v| RawVar {
                    name: v.name.clone(),
                    kind: v.kind.clone(),
                    re: v.re[w[0]..w[1]].to_vec(),
                    im: v.im.as_ref().map(|m| m[w[0]..w[1]].to_vec()),
                })
                .collect(),
        })
        .collect()
}

fn read_line(bytes: &[u8], pos: &mut usize) -> Option<String> {
    if *pos >= bytes.len() {
        return None;
    }
    let start = *pos;
    let end = bytes[start..]
        .iter()
        .position(|b| *b == b'\n')
        .map(|p| start + p)
        .unwrap_or(bytes.len());
    *pos = (end + 1).min(bytes.len());
    Some(
        String::from_utf8_lossy(&bytes[start..end])
            .trim_end_matches('\r')
            .to_string(),
    )
}

fn parse_plot(
    bytes: &[u8],
    mut pos: usize,
    budget: &mut usize,
) -> Result<(RawPlot, usize), String> {
    let mut plot = RawPlot {
        title: String::new(),
        name: String::new(),
        complex: false,
        points: 0,
        stepped: false,
        fast: false,
        vars: vec![],
    };
    let mut n_vars = 0usize;
    let binary;
    loop {
        let Some(line) = read_line(bytes, &mut pos) else {
            return Err("the file ends inside a header".into());
        };
        let (key, val) = match line.split_once(':') {
            Some((k, v)) => (k.trim().to_lowercase(), v.trim().to_string()),
            None => continue,
        };
        match key.as_str() {
            "title" => plot.title = val,
            "plotname" => plot.name = val,
            "flags" => {
                let flags = val.to_lowercase();
                plot.complex = flags.contains("complex");
                plot.stepped = flags.contains("stepped");
                plot.fast = flags.contains("fastaccess");
            }
            "no. variables" => n_vars = val.parse().map_err(|_| "bad variable count")?,
            "no. points" => plot.points = val.parse().map_err(|_| "bad point count")?,
            "variables" => {
                let mut first = val.split_whitespace().collect::<Vec<_>>();
                if first.len() >= 3 {
                    plot.vars.push(var(&first.split_off(1)));
                }
                while plot.vars.len() < n_vars {
                    let l = read_line(bytes, &mut pos).ok_or("variable list cut short")?;
                    let parts: Vec<&str> = l.split_whitespace().collect();
                    if parts.len() < 3 {
                        return Err(format!("bad variable line `{l}`"));
                    }
                    plot.vars.push(var(&parts[1..]));
                }
            }
            "values" => {
                binary = false;
                break;
            }
            "binary" => {
                binary = true;
                break;
            }
            _ => {}
        }
    }
    if plot.vars.len() != n_vars || n_vars == 0 {
        return Err("the variable list doesn't match `No. Variables`".into());
    }
    if plot.complex {
        for v in &mut plot.vars {
            v.im = Some(Vec::new());
        }
    }
    let want = plot.points.min(*budget / n_vars.max(1));
    *budget = budget.saturating_sub(want * n_vars);
    let end = if binary {
        read_binary(bytes, pos, &mut plot, want)?
    } else {
        read_ascii(bytes, pos, &mut plot, want)?
    };
    plot.points = plot.vars[0].re.len();
    Ok((plot, end))
}

fn var(parts: &[&str]) -> RawVar {
    RawVar {
        name: parts[0].to_string(),
        kind: parts.get(1).copied().unwrap_or("").to_string(),
        re: vec![],
        im: None,
    }
}

fn read_binary(bytes: &[u8], pos: usize, plot: &mut RawPlot, want: usize) -> Result<usize, String> {
    let n_vars = plot.vars.len();
    let left = bytes.len() - pos;
    let wide = if plot.complex { 16 } else { 8 };
    // LTspice keeps real signals as 32-bit floats unless asked for doubles:
    // the size of the data says which.
    let small = !plot.complex
        && n_vars > 1
        && left < plot.points * wide * n_vars
        && left >= plot.points * (8 + 4 * (n_vars - 1));
    let width = |i: usize| if small && i > 0 { 4 } else { wide };
    let row: usize = (0..n_vars).map(width).sum();
    let have = left / row;
    let n = want.min(have);
    let f = |at: usize| {
        let mut b = [0u8; 8];
        b.copy_from_slice(&bytes[at..at + 8]);
        f64::from_le_bytes(b)
    };
    let single = |at: usize| {
        let mut b = [0u8; 4];
        b.copy_from_slice(&bytes[at..at + 4]);
        f64::from(f32::from_le_bytes(b))
    };
    let fast = plot.fast && have >= plot.points;
    let total = plot.points;
    let mut offset = 0; // of this variable within a row
    for (i, v) in plot.vars.iter_mut().enumerate() {
        let w = width(i);
        for p in 0..n {
            let at = pos
                + if fast {
                    offset * total + p * w
                } else {
                    p * row + offset
                };
            v.re.push(if w == 4 { single(at) } else { f(at) });
            if let Some(im) = &mut v.im {
                im.push(f(at + 8));
            }
        }
        offset += w;
    }
    // Compressed LTspice runs flag some time points with a minus sign.
    if plot.vars[0].kind == "time" {
        for t in &mut plot.vars[0].re {
            *t = t.abs();
        }
    }
    Ok(pos + plot.points.min(have) * row)
}

fn read_ascii(
    bytes: &[u8],
    mut pos: usize,
    plot: &mut RawPlot,
    want: usize,
) -> Result<usize, String> {
    let n_vars = plot.vars.len();
    let mut read = 0;
    let mut slot = 0; // 0 = point index, 1..=n_vars = values
    while read < plot.points {
        let save = pos;
        let Some(line) = read_line(bytes, &mut pos) else {
            break;
        };
        let t = line.trim();
        if t.is_empty() {
            continue;
        }
        // The next plot's header: stop here.
        if slot == 0 && t.contains(':') && !t.starts_with(|c: char| c.is_ascii_digit()) {
            pos = save;
            break;
        }
        for tok in t.split_whitespace() {
            if slot == 0 {
                slot = 1;
                continue;
            }
            if read < want {
                let v = &mut plot.vars[slot - 1];
                let (re, im) = match tok.split_once(',') {
                    Some((a, b)) => (num(a)?, num(b)?),
                    None => (num(tok)?, 0.0),
                };
                v.re.push(re);
                if let Some(ims) = &mut v.im {
                    ims.push(im);
                }
            }
            slot += 1;
            if slot > n_vars {
                slot = 0;
                read += 1;
            }
        }
    }
    Ok(pos)
}

fn num(s: &str) -> Result<f64, String> {
    s.trim()
        .parse()
        .map_err(|_| format!("bad number `{s}` in .raw values"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const AC: &str = "Title: rc lowpass\nDate: today\nPlotname: AC Analysis\nFlags: complex\nNo. Variables: 2\nNo. Points: 2\nVariables:\n\t0\tfrequency\tfrequency grid=3\n\t1\tv(out)\tvoltage\nValues:\n 0\t1.0e+00,0.0e+00\n\t1.0e+00,-1.0e-03\n\n 1\t1.0e+03,0.0e+00\n\t5.0e-01,-5.0e-01\n";

    #[test]
    fn ascii_complex_and_two_plots() {
        let op = "Title: rc\nPlotname: Operating Point\nFlags: real\nNo. Variables: 1\nNo. Points: 1\nVariables:\n\t0\tv(out)\tvoltage\nValues:\n 0\t2.5\n";
        let plots = parse(format!("{op}{AC}").as_bytes()).unwrap();
        assert_eq!(plots.len(), 2);
        assert_eq!(plots[0].vars[0].re, vec![2.5]);
        let ac = &plots[1];
        assert!(ac.complex);
        assert_eq!(ac.points, 2);
        assert_eq!(ac.vars[1].name, "v(out)");
        assert_eq!(ac.vars[1].im.as_ref().unwrap(), &vec![-1.0e-3, -0.5]);
    }

    #[test]
    fn binary_real() {
        let mut b = b"Title: t\nPlotname: Transient Analysis\nFlags: real\nNo. Variables: 2\nNo. Points: 3\nVariables:\n\t0\ttime\ttime\n\t1\tv(a)\tvoltage\nBinary:\n".to_vec();
        for (t, v) in [(0.0f64, 0.0f64), (1e-3, 0.5), (2e-3, 0.75)] {
            b.extend(t.to_le_bytes());
            b.extend(v.to_le_bytes());
        }
        let p = &parse(&b).unwrap()[0];
        assert_eq!(p.vars[0].kind, "time");
        assert_eq!(p.vars[1].re, vec![0.0, 0.5, 0.75]);
    }

    /// Header text as UTF-16, then (time f64, value f32) rows, like LTspice.
    fn ltspice(flags: &str, rows: &[(f64, f32)], fast: bool) -> Vec<u8> {
        let head = format!("Title: * C:\\x.asc\nDate: today\nPlotname: Transient Analysis\nFlags: {flags}\nNo. Variables: 2\nNo. Points: {}\nOffset: 0.0\nCommand: Linear Technology Corporation LTspice XVII\nVariables:\n\t0\ttime\ttime\n\t1\tV(µout)\tvoltage\nBinary:\n", rows.len());
        let mut b: Vec<u8> = head.encode_utf16().flat_map(u16::to_le_bytes).collect();
        if fast {
            b.extend(rows.iter().flat_map(|r| r.0.to_le_bytes()));
            b.extend(rows.iter().flat_map(|r| r.1.to_le_bytes()));
        } else {
            for (t, v) in rows {
                b.extend(t.to_le_bytes());
                b.extend(v.to_le_bytes());
            }
        }
        b
    }

    #[test]
    fn ltspice_utf16_floats_and_compressed_time() {
        let rows = [(0.0, 0.0f32), (-1e-3, 0.5), (2e-3, 0.75)];
        for (flags, fast) in [("real forward", false), ("real forward fastaccess", true)] {
            let p = &parse(&ltspice(flags, &rows, fast)).unwrap()[0];
            assert_eq!(p.vars[0].re, vec![0.0, 1e-3, 2e-3]);
            assert_eq!(p.vars[1].name, "V(µout)");
            assert_eq!(p.vars[1].re, vec![0.0, 0.5, 0.75]);
        }
    }

    #[test]
    fn ltspice_stepped_runs_become_plots() {
        let rows = [
            (0.0, 1.0f32),
            (1.0, 2.0),
            (0.0, 3.0),
            (0.5, 4.0),
            (1.0, 5.0),
        ];
        let p = parse(&ltspice("real forward stepped", &rows, false)).unwrap();
        assert_eq!(p.iter().map(|p| p.points).collect::<Vec<_>>(), [2, 3]);
        assert_eq!(p[1].name, "Transient Analysis · run 2 of 2");
        assert_eq!(p[1].vars[1].re, vec![3.0, 4.0, 5.0]);
    }
}
