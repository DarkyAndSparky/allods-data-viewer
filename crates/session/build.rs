//! Registers every `templates/*.json` (not the ones starting with `_`) as a built-in data template,
//! so a new template file needs no edit of the Rust code.

use std::fmt::Write as _;
use std::path::PathBuf;

fn main() {
    let dir =
        PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("manifest dir")).join("templates");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .expect("templates folder")
        .filter_map(|e| e.ok())
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| n.ends_with(".json") && !n.starts_with('_'))
        .collect();
    names.sort();
    let mut code = String::from(
        "/// Every built-in template: (name, JSON text).\npub const BUILTIN: &[(&str, &str)] = &[\n",
    );
    for file in &names {
        let name = file.trim_end_matches(".json");
        let path = dir.join(file);
        let _ = writeln!(
            code,
            "    ({name:?}, include_str!({:?})),",
            path.display().to_string()
        );
    }
    code.push_str("];\n");
    let out = PathBuf::from(std::env::var("OUT_DIR").expect("out dir")).join("templates.rs");
    std::fs::write(out, code).expect("write templates.rs");
}
