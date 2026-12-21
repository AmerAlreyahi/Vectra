#![forbid(unsafe_code)]

use std::path::Path;

fn main() {
    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR not set");
    let ico_path = Path::new(&manifest_dir).join("../../assets/icons/aether.ico");
    println!("cargo:rerun-if-changed={}", ico_path.display());

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let ico_abs = std::fs::canonicalize(&ico_path).expect("assets/icons/aether.ico must exist");
    compile_windows_resources(&ico_abs);
}

#[cfg(windows)]
fn compile_windows_resources(ico_path: &Path) {
    winresource::WindowsResource::new()
        .set_icon(&ico_path.to_string_lossy())
        .set("ProductName", "Aether")
        .set("FileDescription", "Aether — GPU Control & Overlay")
        .set("OriginalFilename", "aether-desktop.exe")
        .set("CompanyName", "AmerAlreyahi")
        .set(
            "LegalCopyright",
            "Copyright (c) 2026 AmerAlreyahi. MIT OR Apache-2.0.",
        )
        .compile()
        .expect("embed Windows icon and version info via winresource");
}

#[cfg(not(windows))]
fn compile_windows_resources(ico_path: &Path) {
    let out_dir = std::env::var("OUT_DIR").expect("OUT_DIR not set");
    let rc_path = Path::new(&out_dir).join("aether.rc");
    let res_path = Path::new(&out_dir).join("aether.res");
    let ico_escaped = ico_path.to_string_lossy().replace('\\', "/");
    let rc_content = format!("1 ICON \"{ico_escaped}\"\n");
    std::fs::write(&rc_path, rc_content).expect("write generated aether.rc");

    let output = std::process::Command::new("llvm-rc")
        .arg("/FO")
        .arg(&res_path)
        .arg(&rc_path)
        .output()
        .expect("llvm-rc must be installed in PATH to embed Windows icon when cross-compiling");

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        panic!("llvm-rc failed ({}): {stderr}", output.status);
    }

    println!("cargo:rustc-link-arg-bins={}", res_path.display());
}
