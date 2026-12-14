//! The phone app in a desktop browser, for trying and testing its screens:
//!
//! ```text
//! npm run build
//! cargo run --example phone --no-default-features -- <data folder> <vault folder> [port]
//! ```
//!
//! It answers on 127.0.0.1 only and stands in for the native shells, which do
//! the same job with the system's web view.

#[cfg(feature = "desktop")]
fn main() {
    eprintln!("run this with --no-default-features");
}

#[cfg(not(feature = "desktop"))]
fn main() -> std::io::Result<()> {
    use std::net::{Ipv4Addr, TcpListener};
    use std::sync::Arc;

    let args: Vec<String> = std::env::args().skip(1).collect();
    let [data, vault, rest @ ..] = args.as_slice() else {
        eprintln!("usage: phone <data folder> <vault folder> [port]");
        std::process::exit(2);
    };
    let port = rest.first().and_then(|p| p.parse().ok()).unwrap_or(8420);
    let phone = Arc::new(tansu_lib::mobile::Phone::start(data.into(), vault.into())?);
    let server = TcpListener::bind((Ipv4Addr::LOCALHOST, port))?;
    println!("http://127.0.0.1:{port}");
    for client in server.incoming().flatten() {
        let phone = phone.clone();
        std::thread::spawn(move || {
            let _ = web::answer(&phone, client);
        });
    }
    Ok(())
}

#[cfg(not(feature = "desktop"))]
mod web {
    use std::io::{self, BufRead, BufReader, Read, Write};
    use std::net::TcpStream;

    use tansu_lib::mobile::Phone;

    /// What the native shells add to the page.
    const HOST: &str = r#"<script>window.__host = { platform: "browser", call: (cmd, args) =>
        fetch("/call/" + cmd, { method: "POST", body: args, headers: { "x-tansu": "1" } }).then((r) => r.text()) };</script>"#;

    pub fn answer(phone: &Phone, client: TcpStream) -> io::Result<()> {
        let mut input = BufReader::new(client.try_clone()?);
        let mut line = String::new();
        input.read_line(&mut line)?;
        let mut words = line.split_whitespace();
        let (method, path) = (words.next().unwrap_or(""), words.next().unwrap_or("/"));
        let path = path.split('?').next().unwrap_or("/").to_string();
        let post = method == "POST";
        let (mut length, mut ours) = (0usize, false);
        loop {
            let mut h = String::new();
            if input.read_line(&mut h)? == 0 || h.trim().is_empty() {
                break;
            }
            let h = h.to_ascii_lowercase();
            if let Some(v) = h.strip_prefix("content-length:") {
                length = v.trim().parse().unwrap_or(0);
            }
            // Another site's page can't send this header to us.
            ours |= h.starts_with("x-tansu:");
        }
        if post {
            let mut body = vec![0; length.min(64 << 20)];
            input.read_exact(&mut body)?;
            let cmd = path.trim_start_matches("/call/");
            if !ours {
                return send(client, "403 Forbidden", "text/plain", b"");
            }
            let out = phone.call(cmd, &String::from_utf8_lossy(&body));
            return send(client, "200 OK", "application/json", out.as_bytes());
        }
        let rel = decode(path.trim_start_matches('/'));
        match phone.file(&rel) {
            Some((bytes, mime)) if rel.is_empty() => {
                let page = String::from_utf8_lossy(&bytes);
                let page = page.replacen("<head>", &format!("<head>{HOST}"), 1);
                send(client, "200 OK", mime, page.as_bytes())
            }
            Some((bytes, mime)) => send(client, "200 OK", mime, &bytes),
            None => send(client, "404 Not Found", "text/plain", b"not found"),
        }
    }

    fn send(mut to: TcpStream, status: &str, mime: &str, body: &[u8]) -> io::Result<()> {
        write!(
            to,
            "HTTP/1.1 {status}\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        )?;
        to.write_all(body)
    }

    fn decode(s: &str) -> String {
        let b = s.as_bytes();
        let mut out = Vec::new();
        let mut i = 0;
        while i < b.len() {
            let hex = (b[i] == b'%')
                .then(|| s.get(i + 1..i + 3))
                .flatten()
                .and_then(|h| u8::from_str_radix(h, 16).ok());
            out.push(hex.unwrap_or(b[i]));
            i += if hex.is_some() { 3 } else { 1 };
        }
        String::from_utf8_lossy(&out).into_owned()
    }
}
