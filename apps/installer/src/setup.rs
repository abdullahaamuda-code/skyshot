//! What is installed now, and running the real setup.

use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;

use windows::core::{HSTRING, PCWSTR};
use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_SZ};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
static SETUP: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/setup.exe"));

fn entry(value: &str) -> Option<String> {
    let key = HSTRING::from(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\SkyShot");
    let value = HSTRING::from(value);
    let mut buf = [0u16; 1024];
    let mut size = std::mem::size_of_val(&buf) as u32;
    let got = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, PCWSTR(key.as_ptr()), PCWSTR(value.as_ptr()), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr().cast()), Some(&mut size))
    };
    got.ok().ok()?;
    let s = String::from_utf16_lossy(&buf[..(size as usize / 2).saturating_sub(1)]);
    Some(s.trim_matches(['"', '\0']).to_string()).filter(|s| !s.is_empty())
}

pub fn app() -> Option<PathBuf> {
    let p = PathBuf::from(entry("InstallLocation")?).join("skyshot.exe");
    p.exists().then_some(p)
}

/// The version on this computer, if SkyShot is on it.
pub fn installed() -> Option<String> {
    app().and_then(|_| entry("DisplayVersion"))
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    New,
    Update,
    Same,
    Older,
}

pub fn kind(have: Option<&str>, new: &str) -> Kind {
    let parts = |v: &str| -> Vec<u32> { v.split(['.', '-', '+']).map(|p| p.parse().unwrap_or(0)).collect() };
    match have.map(|h| parts(h).cmp(&parts(new))) {
        None => Kind::New,
        Some(std::cmp::Ordering::Less) => Kind::Update,
        Some(std::cmp::Ordering::Equal) => Kind::Same,
        Some(std::cmp::Ordering::Greater) => Kind::Older,
    }
}

/// Runs the setup inside and gives back its exit code.
pub fn run(args: &[String]) -> std::io::Result<i32> {
    if SETUP.is_empty() {
        return Err(std::io::Error::other("this copy has no setup inside"));
    }
    let dir = std::env::temp_dir().join(format!("skyshot-setup-{}", std::process::id()));
    std::fs::create_dir(&dir)?;
    let exe = dir.join("setup.exe");
    let done = std::fs::write(&exe, SETUP).and_then(|()| {
        // The setup reads its switches by its own rules, so they go through as they came.
        Command::new(&exe).raw_arg(args.join(" ")).status()
    });
    let _ = std::fs::remove_dir_all(&dir);
    Ok(done?.code().unwrap_or(1))
}

/// Installs over whatever is there, and makes sure it worked.
pub fn install() -> Result<(), String> {
    match run(&["/S".into()]) {
        Ok(0) if installed().as_deref() == Some(VERSION) => Ok(()),
        Ok(0) => Err("Windows didn't let it finish.".into()),
        Ok(n) => Err(format!("It stopped with code {n}.")),
        Err(e) => Err(format!("It couldn't start: {e}.")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_what_it_is_about_to_do() {
        assert_eq!(kind(None, "1.2.0"), Kind::New);
        assert_eq!(kind(Some("1.1.3"), "1.2.0"), Kind::Update);
        assert_eq!(kind(Some("1.9.0"), "1.10.0"), Kind::Update);
        assert_eq!(kind(Some("1.2.0"), "1.2.0"), Kind::Same);
        assert_eq!(kind(Some("2.0.0"), "1.2.0"), Kind::Older);
    }
}
