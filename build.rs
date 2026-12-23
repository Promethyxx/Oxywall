fn main() {
    // Windows: embed the .ico icon in the executable and hide the console in release
    #[cfg(target_os = "windows")]
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/Oxywall_icon.ico");
        res.compile().unwrap();

        println!("cargo:rustc-link-arg-bins=/SUBSYSTEM:WINDOWS");
        println!("cargo:rustc-link-arg-bins=/ENTRY:mainCRTStartup");
    }
    // Nothing to do on Linux/macOS
}
