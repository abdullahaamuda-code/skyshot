//! Puts the setup that Tauri builds inside this program. Name it in SKYSHOT_SETUP; without it
//! the installer still compiles and shows its window, but has nothing to install.

fn main() {
    println!("cargo:rerun-if-env-changed=SKYSHOT_SETUP");
    let out = std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("setup.exe");
    match std::env::var("SKYSHOT_SETUP") {
        Ok(p) if !p.is_empty() => {
            println!("cargo:rerun-if-changed={p}");
            std::fs::copy(&p, out).unwrap_or_else(|e| panic!("{p}: {e}"));
        }
        _ => std::fs::write(out, []).unwrap(),
    }
    #[cfg(windows)]
    {
        let mut r = winresource::WindowsResource::new();
        r.set_icon("../desktop/src-tauri/icons/icon.ico");
        r.set("ProductName", "SkyShot").set("FileDescription", "SkyShot Setup");
        r.compile().expect("resources");
    }
}
