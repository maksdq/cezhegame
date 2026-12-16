use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=app.rc");
    println!("cargo:rerun-if-changed=assets/logo.ico");

    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os == "windows" {
        let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
        let obj_path = out_dir.join("app_res.o");

        let status = Command::new("windres")
            .args(["app.rc", "-O", "coff", "-o"])
            .arg(&obj_path)
            .status();

        match status {
            Ok(s) if s.success() => {
                println!("cargo:rustc-link-arg-bins={}", obj_path.display());
            }
            _ => {
                println!("cargo:warning=windres failed to compile app.rc");
            }
        }
    }
}
