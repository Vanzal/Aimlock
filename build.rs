// Embeds the icon and version info in the Windows build.
fn main() {
    println!("cargo:rerun-if-changed=assets");
    if std::env::var("CARGO_CFG_WINDOWS").is_err() { return; }
    let o = format!("{}/app.o", std::env::var("OUT_DIR").unwrap());
    let w = if cfg!(windows) { "windres" } else { "x86_64-w64-mingw32-windres" };
    assert!(std::process::Command::new(w).args(["assets/app.rc", "-O", "coff", "-o", &o]).status().unwrap().success());
    println!("cargo:rustc-link-arg-bin=aimlock={o}");
}
