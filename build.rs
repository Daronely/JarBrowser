fn main() {
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os == "windows" {
        let target_env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
        let usable = if target_env == "gnu" {
            std::process::Command::new("x86_64-w64-mingw32-windres")
                .arg("--version")
                .output()
                .map(|o| o.status.success())
                .unwrap_or(false)
        } else {
            true // MSVC hosts provide rc.exe
        };
        if usable {
            let mut res = winresource::WindowsResource::new();
            res.set_icon("assets/icons/jar_default.ico");
            // Pin the resource language to en-US: rc.exe otherwise stamps the
            // icon with the BUILD HOST's LANGID, and swap_icon (which writes
            // 0x0409) then ADDED a second group icon instead of replacing the
            // original — the recolor silently did nothing on a non-en-US host.
            res.set_language(0x0409);
            res.set("FileDescription", "JarBrowser - launcher & tabbed multi-profile browser");
            res.set("ProductName", "JarBrowser");
            res.set("OriginalFilename", "JarBrowser.exe");
            res.set("LegalCopyright", "");
            // derived from Cargo.toml so the two can never drift
            let ver = format!("{}.0", env!("CARGO_PKG_VERSION"));
            res.set("FileVersion", &ver);
            res.set("ProductVersion", &ver);
            if let Err(e) = res.compile() {
                println!("cargo:warning=resource compile failed: {}", e);
            }
        } else {
            println!("cargo:warning=windres not found; exe icon embedded at runtime instead");
        }
    }
}
