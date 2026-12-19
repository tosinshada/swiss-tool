//! Compiles the app icon and the version details (shown in the file's Properties) into
//! SwissTool.exe. Windows builds only.

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed=../../assets/logo/swiss-tool.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        windows_resources();
    }
}

#[cfg(windows)]
fn windows_resources() {
    // Resource 1 is the icon Explorer shows; main.rs points Rune's windows at the same id.
    let mut res = winresource::WindowsResource::new();
    res.set_icon_with_id("../../assets/logo/swiss-tool.ico", "1")
        .set("ProductName", "Swiss Tool")
        .set("FileDescription", "Offline desktop tools for developers")
        .set("InternalName", "SwissTool")
        .set("OriginalFilename", "SwissTool.exe")
        .set("LegalCopyright", "Copyright © 2026 Tosin Shada");
    // FileVersion and ProductVersion come from the crate version (CARGO_PKG_VERSION).
    if let Err(e) = res.compile() {
        panic!("could not compile the Windows resources (icon and version details): {e}");
    }
}

#[cfg(not(windows))]
fn windows_resources() {
    panic!("Windows resources can only be compiled on Windows");
}
