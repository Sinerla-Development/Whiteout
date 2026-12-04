use std::env;
use std::fmt::Write;
use std::fs;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=winhttp-exports.txt");
    println!("cargo:rerun-if-changed=build.rs");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let names: Vec<String> = fs::read_to_string("winhttp-exports.txt")
        .expect("winhttp-exports.txt")
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(String::from)
        .collect();
    let mut out = String::new();
    writeln!(out, "pub(crate) const COUNT: usize = {};", names.len()).unwrap();
    out.push_str("pub(crate) static NAMES: [&[u8]; COUNT] = [\n");
    for n in &names {
        writeln!(out, "    b\"{n}\\0\",").unwrap();
    }
    out.push_str("];\n");
    for (i, n) in names.iter().enumerate() {
        writeln!(
            out,
            "#[no_mangle]\n#[unsafe(naked)]\npub unsafe extern \"system\" fn {n}() {{ core::arch::naked_asm!(\"mov rax, qword ptr [rip + {{slots}} + {off}]\", \"test rax, rax\", \"jz 2f\", \"jmp rax\", \"2:\", \"mov eax, {i}\", \"jmp {{slow}}\", slots = sym SLOTS, slow = sym slow) }}",
            off = i * 8
        )
        .unwrap();
    }
    let path = PathBuf::from(env::var("OUT_DIR").unwrap()).join("forward.rs");
    fs::write(path, out).unwrap();
}
