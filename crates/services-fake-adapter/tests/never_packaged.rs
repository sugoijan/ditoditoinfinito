//! The fake adapter is never packaged nor linked into the game: no
//! package step, release workflow or game crate names it, and it is not
//! published.

use std::path::Path;

fn read(path: &str) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    std::fs::read_to_string(root.join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

#[test]
fn no_package_names_the_fake_adapter() {
    let names = [
        "services-fake-adapter",
        "services_fake_adapter",
        "ddi_services.dll",
        "libddi_services",
    ];
    for path in [
        "tools/package/package.py",
        ".github/workflows/release.yml",
        "crates/app/Cargo.toml",
        "crates/desktop/Cargo.toml",
        "crates/web/Cargo.toml",
        "Cargo.toml",
    ] {
        let text = read(path);
        for name in names {
            assert!(!text.contains(name), "{path} names {name}");
        }
    }
    let manifest = read("crates/services-fake-adapter/Cargo.toml");
    assert!(manifest.contains("publish = false"));
}
