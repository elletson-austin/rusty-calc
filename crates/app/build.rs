//! Gives the app's main thread an 8 MB stack on Windows, where the default is 1 MB (Linux
//! and macOS already use 8 MB). The UI runs on the main thread, and expression trees are
//! walked recursively; mathcore's MAX_DEPTH keeps them shallow enough for 1 MB, and this
//! adds a wide margin.
#![allow(
    clippy::disallowed_methods,
    clippy::disallowed_macros,
    reason = "a build script talks to cargo through environment variables and stdout"
)]

fn main() {
    const STACK: u32 = 8 * 1024 * 1024;
    let os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if os == "windows" {
        if env == "msvc" {
            println!("cargo:rustc-link-arg-bins=/STACK:{STACK}");
        } else {
            println!("cargo:rustc-link-arg-bins=-Wl,--stack,{STACK}");
        }
    }
}
