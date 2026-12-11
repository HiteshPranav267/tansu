//! SPICE `.raw` files (ngspice / Spice3 format), ASCII or binary.
//!
//! A file holds one or more plots (`.op`, `.tran`, `.ac` …). Each has a text
//! header (`Plotname:`, `Flags: real|complex`, `No. Variables:`, the variable
//! list) followed by `Values:` (text) or `Binary:` (little-endian doubles).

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
    /// The first variable is the x axis (time, frequency, sweep).
    pub vars: Vec<RawVar>,
}

/// Stop reading more than this many numbers in total (memory guard).
const MAX_VALUES: usize = 8_000_000;

pub fn parse(bytes: &[u8]) -> Result<Vec<RawPlot>, String> {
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
        plots.push(plot);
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
            "flags" => plot.complex = val.to_lowercase().contains("complex"),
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
    let width = if plot.complex { 16 } else { 8 };
    let row = width * plot.vars.len();
    let have = (bytes.len() - pos) / row;
    let n = want.min(have);
    let f = |at: usize| {
        let mut b = [0u8; 8];
        b.copy_from_slice(&bytes[at..at + 8]);
        f64::from_le_bytes(b)
    };
    for p in 0..n {
        for (i, v) in plot.vars.iter_mut().enumerate() {
            let at = pos + p * row + i * width;
            v.re.push(f(at));
            if let Some(im) = &mut v.im {
                im.push(f(at + 8));
            }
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
}
