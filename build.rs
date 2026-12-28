//! Puts the program icon (assets/icon/app.ico) inside the Windows .exe, so
//! Explorer, the taskbar and Alt+Tab show it. GPUI loads the window icon from
//! resource number 1, which is the number `set_icon` uses.
//! The icon is drawn by tools/make_icon.py.

fn main() {
    println!("cargo:rerun-if-changed=assets/icon/app.ico");
    println!("cargo:rerun-if-changed=build.rs");
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon/app.ico")
            .set("ProductName", "KiCad 3Dxplorer")
            .set("FileDescription", "KiCad 3Dxplorer - 3D viewer for KiCad boards");
        if let Err(e) = res.compile() {
            // A missing Windows SDK must not stop the build: the program just
            // falls back to the default icon.
            println!("cargo:warning=icon not embedded: {e}");
        }
    }
}
