//! Value Change Dump (IEEE 1364) reader, enough for simulator output:
//! scopes, wires/regs/integers/reals, scalar, vector and real changes.

use std::collections::HashMap;

use serde::Serialize;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Signal {
    /// Full hierarchical name, e.g. `tb_counter.dut.q`.
    pub name: String,
    pub width: u32,
    /// `wire`, `reg`, `integer`, `real`…
    pub kind: String,
    /// (time, value) pairs; vectors are binary strings like `0101`, `x`.
    pub changes: Vec<(u64, String)>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Vcd {
    /// e.g. `1ns`.
    pub timescale: String,
    /// Last timestamp in the file.
    pub end: u64,
    pub signals: Vec<Signal>,
    /// True when the change limit was hit and the rest was skipped.
    pub truncated: bool,
}

const MAX_CHANGES: usize = 2_000_000;

pub fn parse(text: &str) -> Result<Vcd, String> {
    let mut toks = text.split_ascii_whitespace();
    let mut scopes: Vec<String> = Vec::new();
    let mut signals: Vec<Signal> = Vec::new();
    // One id code can be shared by several variables (aliases).
    let mut by_id: HashMap<String, Vec<usize>> = HashMap::new();
    let mut timescale = String::from("1ns");
    let mut time: u64 = 0;
    let mut end: u64 = 0;
    let mut total = 0usize;
    let mut truncated = false;

    let record = |by_id: &HashMap<String, Vec<usize>>,
                  signals: &mut Vec<Signal>,
                  id: &str,
                  value: String,
                  t: u64| {
        if let Some(list) = by_id.get(id) {
            for &i in list {
                let ch = &mut signals[i].changes;
                // Keep only the last value per timestamp.
                if ch.last().is_some_and(|(lt, _)| *lt == t) {
                    ch.pop();
                }
                ch.push((t, value.clone()));
            }
        }
    };

    while let Some(tok) = toks.next() {
        match tok {
            "$timescale" => {
                let parts: Vec<&str> = toks.by_ref().take_while(|t| *t != "$end").collect();
                timescale = parts.concat();
            }
            "$scope" => {
                let words: Vec<&str> = toks.by_ref().take_while(|t| *t != "$end").collect();
                scopes.push(words.get(1).copied().unwrap_or("?").to_string());
            }
            "$upscope" => {
                scopes.pop();
                skip_to_end(&mut toks);
            }
            "$var" => {
                let words: Vec<&str> = toks.by_ref().take_while(|t| *t != "$end").collect();
                if words.len() < 4 {
                    return Err(format!("bad $var: {}", words.join(" ")));
                }
                let mut name = words[3].to_string();
                if let Some(range) = words.get(4) {
                    if range.starts_with('[') {
                        name.push_str(range);
                    }
                }
                let full = if scopes.is_empty() {
                    name
                } else {
                    format!("{}.{name}", scopes.join("."))
                };
                by_id
                    .entry(words[2].to_string())
                    .or_default()
                    .push(signals.len());
                signals.push(Signal {
                    name: full,
                    width: words[1].parse().unwrap_or(1),
                    kind: words[0].to_string(),
                    changes: Vec::new(),
                });
            }
            "$comment" | "$date" | "$version" | "$enddefinitions" => skip_to_end(&mut toks),
            "$dumpvars" | "$dumpon" | "$dumpoff" | "$dumpall" | "$end" => {}
            _ if tok.starts_with('#') => {
                time = tok[1..]
                    .parse()
                    .map_err(|_| format!("bad timestamp {tok}"))?;
                end = end.max(time);
            }
            _ if total >= MAX_CHANGES => truncated = true,
            _ => {
                let first = tok.as_bytes()[0];
                match first {
                    b'b' | b'B' | b'r' | b'R' => {
                        let value = tok[1..].to_ascii_lowercase();
                        let id = toks.next().ok_or("value without id")?;
                        record(&by_id, &mut signals, id, value, time);
                    }
                    b'0' | b'1' | b'x' | b'X' | b'z' | b'Z' => {
                        let value = (first as char).to_ascii_lowercase().to_string();
                        record(&by_id, &mut signals, &tok[1..], value, time);
                    }
                    _ => continue,
                }
                total += 1;
            }
        }
    }
    Ok(Vcd {
        timescale,
        end,
        signals,
        truncated,
    })
}

fn skip_to_end<'a>(toks: &mut impl Iterator<Item = &'a str>) {
    for t in toks.by_ref() {
        if t == "$end" {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "$timescale 1 ns $end
$scope module tb $end
$var reg 1 ! clk $end
$var wire 4 # q [3:0] $end
$scope module dut $end
$var wire 4 # q [3:0] $end
$upscope $end
$upscope $end
$enddefinitions $end
#0
$dumpvars
0!
bx #
$end
#5
1!
b0 #
#10
0!
b1 #
#10
b10 #
";

    #[test]
    fn parses_scopes_aliases_and_changes() {
        let v = parse(SAMPLE).unwrap();
        assert_eq!(v.timescale, "1ns");
        assert_eq!(v.end, 10);
        let names: Vec<&str> = v.signals.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["tb.clk", "tb.q[3:0]", "tb.dut.q[3:0]"]);
        assert_eq!(
            v.signals[0].changes,
            [(0, "0".into()), (5, "1".into()), (10, "0".into())]
        );
        // Alias gets the same changes; the second #10 value replaces the first.
        assert_eq!(
            v.signals[2].changes,
            [(0, "x".into()), (5, "0".into()), (10, "10".into())]
        );
        assert_eq!(v.signals[1].width, 4);
    }

    #[test]
    fn reads_the_sample_vault_dump() {
        let text = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../sample-vault/Personal/Verilog/Counter Testbench.tansu/assets/counter.vcd"
        ))
        .unwrap();
        let v = parse(&text).unwrap();
        assert_eq!(v.signals.len(), 3);
        assert_eq!(v.end, 50);
        assert_eq!(v.signals[2].changes.last().unwrap().1, "100");
    }
}
