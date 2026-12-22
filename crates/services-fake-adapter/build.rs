//! Builds the broken adapters the host's tests load (`broken/`), each a
//! library of one file and no dependency, linked as no working one is: a
//! linker's arguments for one library alone are not Cargo's to give, so
//! the compiler is run here. Unix alone, and never packaged.

use std::path::Path;
use std::process::Command;

/// Each broken adapter and what macOS's linker is told of it.
const BROKEN: [(&str, &str); 2] = [
    // Its entry point is written in assembly: exported all the same.
    ("null_entry", "-Wl,-exported_symbol,_ddi_services_entry"),
    // It names a symbol nobody defines: left for the loader to find
    // (elsewhere a linker lets a library's pass as it is).
    ("unbound", "-Wl,-undefined,dynamic_lookup"),
];

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed=broken");
    let var = |name: &str| std::env::var(name).unwrap_or_default();
    if var("CARGO_CFG_TARGET_FAMILY") != "unix" {
        return;
    }
    let macos = var("CARGO_CFG_TARGET_OS") == "macos";
    for (name, linked) in BROKEN {
        let mut rustc = Command::new(var("RUSTC"));
        rustc
            .args(["--edition", "2024", "--crate-type", "cdylib", "--target"])
            .arg(var("TARGET"))
            .arg("-o")
            .arg(Path::new(&var("OUT_DIR")).join(name))
            .arg(format!("broken/{name}.rs"));
        if let Ok(linker) = std::env::var("RUSTC_LINKER") {
            rustc.arg("-C").arg(format!("linker={linker}"));
        }
        if macos {
            rustc.arg("-C").arg(format!("link-arg={linked}"));
        }
        let built = rustc.status().expect("the compiler runs");
        assert!(built.success(), "broken/{name}.rs is built");
    }
}
