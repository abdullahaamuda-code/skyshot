//! SkyShot's Windows installer. The setup inside it, made by Tauri, does the installing. This is
//! the window around it. With /S or the switches an update uses, it stays out of the way and
//! hands them on.
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
mod paint;
#[cfg(windows)]
mod setup;
#[cfg(windows)]
mod window;

fn main() {
    #[cfg(windows)]
    {
        let args: Vec<String> = std::env::args().skip(1).collect();
        if args.iter().any(|a| ["/S", "/P", "/UPDATE"].contains(&a.to_uppercase().as_str())) {
            std::process::exit(setup::run(&args).unwrap_or(1));
        }
        window::open();
    }
}
