use std::env;
use std::path::PathBuf;
use std::process::Command;

fn pkg_config(flag: &str, lib: &str) -> Vec<String> {
    let out = Command::new("pkg-config")
        .arg(flag)
        .arg(lib)
        .output()
        .unwrap_or_else(|e| panic!("gagal menjalankan pkg-config: {e}"));
    if !out.status.success() {
        panic!(
            "pkg-config {flag} {lib} gagal: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
    String::from_utf8_lossy(&out.stdout)
        .split_whitespace()
        .map(str::to_string)
        .collect()
}

fn main() {
    println!("cargo:rerun-if-changed=src/shim.c");
    println!("cargo:rerun-if-changed=build.rs");

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR tidak ada"));
    let obj = out_dir.join("shim.o");
    let lib = out_dir.join("libshim.a");
    let cc = env::var_os("CC").unwrap_or_else(|| "cc".into());

    let status = Command::new(cc)
        .args([
            "-std=c11",
            "-D_GNU_SOURCE",
            "-Wall",
            "-Wextra",
            "-O2",
            "-fPIC",
            "-c",
            "src/shim.c",
            "-o",
        ])
        .arg(&obj)
        .args(pkg_config("--cflags", "gtk4"))
        .status()
        .expect("gagal menjalankan compiler C");
    assert!(status.success(), "compile src/shim.c gagal");

    let status = Command::new("ar")
        .arg("rcs")
        .arg(&lib)
        .arg(&obj)
        .status()
        .expect("gagal menjalankan ar");
    assert!(status.success(), "membuat libshim.a gagal");

    println!("cargo:rustc-link-search=native={}", out_dir.display());
    println!("cargo:rustc-link-lib=static=shim");

    for flag in pkg_config("--libs", "gtk4") {
        if let Some(name) = flag.strip_prefix("-l") {
            println!("cargo:rustc-link-lib={name}");
        } else if let Some(path) = flag.strip_prefix("-L") {
            println!("cargo:rustc-link-search=native={path}");
        } else if flag.starts_with("-Wl,") {
            println!("cargo:rustc-link-arg={flag}");
        }
    }
}
