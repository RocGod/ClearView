// Update check and in-place update: downloads the new exe and swaps it for the running one (curl.exe ships with Windows 10+).
use eframe::egui;
use std::path::{Path, PathBuf};
use std::sync::mpsc;

pub const REPO: &str = "RocGod/ClearView";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

fn newer(tag: &str, current: &str) -> bool {
    let v = |s: &str| s.trim_start_matches('v').split('.').filter_map(|p| p.parse().ok()).collect::<Vec<u32>>();
    v(tag) > v(current)
}

fn curl() -> std::process::Command {
    let c = std::process::Command::new("curl.exe");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut c = c;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        return c;
    }
    #[allow(unreachable_code)]
    c
}

/// Asks GitHub for the latest release in the background: Ok(Some(tag)) if it is newer, Ok(None) if up to date.
pub fn spawn_check(ctx: egui::Context) -> mpsc::Receiver<Result<Option<String>, String>> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut c = curl();
        c.args(["-sL", "--max-time", "10", &format!("https://api.github.com/repos/{REPO}/releases/latest")]);
        let res = match c.output() {
            Ok(out) => {
                let body = String::from_utf8_lossy(&out.stdout);
                match body.split("\"tag_name\"").nth(1).and_then(|s| s.split('"').nth(1)) {
                    Some(tag) => Ok(Some(tag.to_string()).filter(|t| newer(t, VERSION))),
                    None => Err("Update check failed".to_string()),
                }
            }
            Err(_) => Err("Update check failed".to_string()),
        };
        let _ = tx.send(res);
        ctx.request_repaint();
    });
    rx
}

fn exe_path() -> Result<PathBuf, String> {
    std::env::current_exe().map_err(|e| e.to_string())
}

/// Downloads the release's ClearView.exe next to the running exe (same folder, so the swap is a rename).
pub fn spawn_download(ctx: egui::Context, tag: String) -> mpsc::Receiver<Result<PathBuf, String>> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let res = exe_path().and_then(|exe| {
            let dest = exe.with_extension("new");
            let mut c = curl();
            c.args(["-fsL", "--max-time", "300", "-o"]).arg(&dest);
            c.arg(format!("https://github.com/{REPO}/releases/download/{tag}/ClearView.exe"));
            let ok = c.status().map(|s| s.success()).unwrap_or(false);
            // Sanity check only: a PE file of a plausible size, not an error page. Integrity rests on HTTPS to github.com.
            let good = ok && std::fs::read(&dest).map_or(false, |b| b.len() > 500_000 && b.starts_with(b"MZ"));
            if good {
                Ok(dest)
            } else {
                let _ = std::fs::remove_file(&dest);
                Err("Update download failed".to_string())
            }
        });
        let _ = tx.send(res);
        ctx.request_repaint();
    });
    rx
}

/// Replaces the exe with the downloaded one. Windows lets a running exe be renamed but not overwritten:
/// move it aside to `.old` (deleted on the next start), move the new one in, and undo on failure.
pub fn swap(exe: &Path, new: &Path) -> Result<(), String> {
    let old = exe.with_extension("old");
    let _ = std::fs::remove_file(&old);
    std::fs::rename(exe, &old).map_err(|e| format!("Update failed: {e}"))?;
    if let Err(e) = std::fs::rename(new, exe) {
        let _ = std::fs::rename(&old, exe);
        return Err(format!("Update failed: {e}"));
    }
    Ok(())
}

/// Removes leftovers of a finished update.
pub fn cleanup() {
    if let Ok(exe) = exe_path() {
        let _ = std::fs::remove_file(exe.with_extension("old"));
        let _ = std::fs::remove_file(exe.with_extension("new"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_compare() {
        assert!(newer("v0.2.0", "0.1.5"));
        assert!(newer("v0.10.0", "0.9.9"));
        assert!(!newer("v0.1.5", "0.1.5"));
    }

    #[test]
    fn swap_replaces_and_rolls_back() {
        let d = std::env::temp_dir().join(format!("cv_swap_{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let (exe, new) = (d.join("a.exe"), d.join("a.new"));
        std::fs::write(&exe, "old").unwrap();
        std::fs::write(&new, "new").unwrap();
        swap(&exe, &new).unwrap();
        assert_eq!(std::fs::read_to_string(&exe).unwrap(), "new");
        assert_eq!(std::fs::read_to_string(exe.with_extension("old")).unwrap(), "old");
        // A missing download must leave the current exe in place.
        assert!(swap(&exe, &d.join("missing")).is_err());
        assert_eq!(std::fs::read_to_string(&exe).unwrap(), "new");
        let _ = std::fs::remove_dir_all(&d);
    }
}
