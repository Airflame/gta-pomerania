// On the windows-gnu toolchain with Rust's self-contained MinGW, `libimm32.a`
// (requested by miniquad via #[link(name = "imm32")]) may be missing. The actual
// symbols are provided by winapi's `libwinapi_imm32.a`, which is linked anyway,
// so an empty archive named `libimm32.a` is enough to satisfy the linker.
fn main() {
    let target = std::env::var("TARGET").unwrap_or_default();
    if target.contains("windows-gnu") {
        let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
        std::fs::write(out.join("libimm32.a"), b"!<arch>\n").unwrap();
        println!("cargo:rustc-link-search=native={}", out.display());
    }
    println!("cargo:rerun-if-changed=build.rs");
}
