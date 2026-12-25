//! Where Svale keeps what is its own on this computer.
use std::path::PathBuf;

pub fn data() -> PathBuf {
    let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    if cfg!(windows) { var("LOCALAPPDATA").unwrap_or_default().join("Svale") }
    else if cfg!(target_os = "macos") { var("HOME").unwrap_or_default().join("Library/Application Support/Svale") }
    else { var("XDG_DATA_HOME").unwrap_or_else(|| var("HOME").unwrap_or_default().join(".local/share")).join("svale") }
}
