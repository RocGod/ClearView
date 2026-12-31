// Windows-only helpers: default-app registration and file actions.
use crate::files::EXTS;
use std::os::windows::process::CommandExt;
use std::process::Command;

const NO_WINDOW: u32 = 0x0800_0000; // CREATE_NO_WINDOW

fn hidden(program: &str) -> Command {
    let mut c = Command::new(program);
    c.creation_flags(NO_WINDOW);
    c
}

/// Windows won't let an app set itself as default: register Clear View, then open Settings so the user confirms.
pub fn set_default_app() {
    let Ok(exe) = std::env::current_exe() else { return };
    let exe = exe.display().to_string();
    let reg = |key: &str, name: Option<&str>, val: &str| {
        let mut c = hidden("reg");
        c.args(["add", &format!(r"HKCU\{key}"), "/f"]);
        match name {
            Some(n) => c.args(["/v", n]),
            None => c.arg("/ve"),
        };
        let _ = c.args(["/d", val]).status();
    };
    reg(r"Software\Classes\ClearView.Image\shell\open\command", None, &format!("\"{exe}\" \"%1\""));
    reg(r"Software\Classes\ClearView.Image\DefaultIcon", None, &format!("{exe},0"));
    reg(r"Software\ClearView\Capabilities", Some("ApplicationName"), "Clear View");
    reg(r"Software\ClearView\Capabilities", Some("ApplicationDescription"), "A simple image viewer");
    for e in EXTS {
        reg(r"Software\ClearView\Capabilities\FileAssociations", Some(&format!(".{e}")), "ClearView.Image");
    }
    reg(r"Software\RegisteredApplications", Some("ClearView"), r"Software\ClearView\Capabilities");
    let _ = hidden("cmd").args(["/c", "start", "", "ms-settings:defaultapps?registeredAppUser=ClearView"]).spawn();
}
