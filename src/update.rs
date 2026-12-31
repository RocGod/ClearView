// Update check and one-click install (curl.exe ships with Windows 10+).
use eframe::egui;
use std::path::PathBuf;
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

/// Asks GitHub for the latest release in the background; sends the tag if it is newer.
pub fn spawn_check(ctx: egui::Context) -> mpsc::Receiver<String> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut c = curl();
        c.args(["-sL", "--max-time", "10", &format!("https://api.github.com/repos/{REPO}/releases/latest")]);
        let Ok(out) = c.output() else { return };
        let body = String::from_utf8_lossy(&out.stdout);
        let tag = body.split("\"tag_name\"").nth(1).and_then(|s| s.split('"').nth(1));
        if let Some(tag) = tag.filter(|t| newer(t, VERSION)) {
            let _ = tx.send(tag.to_string());
            ctx.request_repaint();
        }
    });
    rx
}

/// Downloads the release's installer to the temp folder in the background.
pub fn spawn_download(ctx: egui::Context, tag: String) -> mpsc::Receiver<Result<PathBuf, String>> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let dest = std::env::temp_dir().join("ClearView-Setup.exe");
        let mut c = curl();
        c.args(["-fsL", "--max-time", "300", "-o"]).arg(&dest);
        c.arg(format!("https://github.com/{REPO}/releases/download/{tag}/ClearView-Setup.exe"));
        let ok = c.status().map(|s| s.success()).unwrap_or(false);
        let _ = tx.send(if ok { Ok(dest) } else { Err("Update download failed".into()) });
        ctx.request_repaint();
    });
    rx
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
}
