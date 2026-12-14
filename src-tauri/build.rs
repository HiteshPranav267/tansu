fn main() {
    #[cfg(feature = "desktop")]
    tauri_build::build();
    #[cfg(not(feature = "desktop"))]
    pages::embed();
}

/// The phone app carries the built frontend (`dist/`) inside the library, so
/// the native shells only have to pass bytes on. This writes a table of every
/// file that `mobile.rs` includes.
#[cfg(not(feature = "desktop"))]
mod pages {
    use std::fmt::Write;
    use std::path::{Path, PathBuf};

    pub fn embed() {
        let dist = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("../dist");
        println!("cargo:rerun-if-changed={}", dist.display());
        let mut files = Vec::new();
        walk(&dist, &mut files);
        files.sort();
        let mut code = String::from("pub static PAGES: &[(&str, &[u8])] = &[\n");
        for f in files {
            let rel = f.strip_prefix(&dist).unwrap().to_string_lossy();
            let rel = rel.replace('\\', "/");
            let full = f.canonicalize().unwrap();
            writeln!(code, "    ({rel:?}, include_bytes!({full:?})),").unwrap();
        }
        code.push_str("];\n");
        let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("pages.rs");
        std::fs::write(out, code).unwrap();
    }

    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        // No `dist/` yet: the library still builds, without pages.
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, out);
            } else {
                out.push(p);
            }
        }
    }
}
