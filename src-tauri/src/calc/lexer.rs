//! Splits a calc line into tokens: numbers (with an optional unit stuck to
//! them, like `10kΩ`), names, operators.

#[derive(Debug, Clone, PartialEq)]
pub enum Tok {
    /// A number and the letters written right after it (`4.7µF` → `µF`).
    Num(f64, String),
    Name(String),
    Op(&'static str),
}

const OPS: &[&str] = &[
    "->", "||", "**", "+", "-", "*", "·", "×", "/", "^", "(", ")", ",", "=",
];

fn name_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == 'Ω' || c == '°'
}

pub fn lex(line: &str) -> Result<Vec<Tok>, String> {
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0;
    let mut out = Vec::new();
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c.is_ascii_digit() || (c == '.' && chars.get(i + 1).is_some_and(char::is_ascii_digit)) {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                i += 1;
            }
            // Exponent only when digits follow: `1e-9` yes, `1meg` no.
            if i < chars.len() && (chars[i] == 'e' || chars[i] == 'E') {
                let mut j = i + 1;
                if j < chars.len() && (chars[j] == '+' || chars[j] == '-') {
                    j += 1;
                }
                if j < chars.len() && chars[j].is_ascii_digit() {
                    i = j;
                    while i < chars.len() && chars[i].is_ascii_digit() {
                        i += 1;
                    }
                }
            }
            let text: String = chars[start..i].iter().collect();
            let v: f64 = text.parse().map_err(|_| format!("bad number `{text}`"))?;
            let s = i;
            while i < chars.len() && name_char(chars[i]) {
                i += 1;
            }
            out.push(Tok::Num(v, chars[s..i].iter().collect()));
            continue;
        }
        if name_char(c) {
            let start = i;
            while i < chars.len() && name_char(chars[i]) {
                i += 1;
            }
            out.push(Tok::Name(chars[start..i].iter().collect()));
            continue;
        }
        let rest: String = chars[i..chars.len().min(i + 2)].iter().collect();
        match OPS.iter().find(|op| rest.starts_with(**op)) {
            Some(op) => {
                i += op.chars().count();
                out.push(Tok::Op(match *op {
                    "**" => "^",
                    "·" | "×" => "*",
                    o => o,
                }));
            }
            None => return Err(format!("unexpected `{c}`")),
        }
    }
    Ok(out)
}
