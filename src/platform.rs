// Windows-only helpers: default-app registration, file actions, sleep prevention, UI language.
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

// ponytail: file actions shell out to PowerShell/explorer (path passed via env, so no quoting issues); a native COM binding would be faster to start.
fn ps(path: &std::path::Path, script: &str) -> std::io::Result<std::process::Child> {
    hidden("powershell").args(["-NoProfile", "-NonInteractive", "-Command", script]).env("CV_PATH", path).spawn()
}

/// Moves the file to the Recycle Bin (with Windows' own confirmation off: the app asks first).
pub fn recycle(path: &std::path::Path) -> bool {
    let s = "Add-Type -AssemblyName Microsoft.VisualBasic; [Microsoft.VisualBasic.FileIO.FileSystem]::DeleteFile($env:CV_PATH,'OnlyErrorDialogs','SendToRecycleBin')";
    ps(path, s).and_then(|mut c| c.wait()).is_ok_and(|s| s.success())
}

pub fn show_in_folder(path: &std::path::Path) {
    let _ = Command::new("explorer").arg(format!("/select,{}", path.display())).spawn();
}

pub fn properties(path: &std::path::Path) {
    let s = "$f=Get-Item -LiteralPath $env:CV_PATH; $sh=New-Object -ComObject Shell.Application; $sh.NameSpace($f.DirectoryName).ParseName($f.Name).InvokeVerb('properties'); Start-Sleep 60";
    let _ = ps(path, s);
}

pub fn print(path: &std::path::Path) {
    let _ = ps(path, "Start-Process -LiteralPath $env:CV_PATH -Verb Print");
}

pub fn set_wallpaper(path: &std::path::Path) {
    let s = "Add-Type 'using System.Runtime.InteropServices; public class W{[DllImport(\"user32.dll\",CharSet=CharSet.Unicode)] public static extern int SystemParametersInfo(int a,int b,string c,int d);}'; [W]::SystemParametersInfo(20,0,$env:CV_PATH,3)";
    let _ = ps(path, s);
}

extern "system" {
    fn SetThreadExecutionState(flags: u32) -> u32;
    fn GetUserDefaultUILanguage() -> u16;
}

/// Keeps the screen and system awake (slideshow), or lets them sleep again. Call from the UI thread.
pub fn keep_awake(on: bool) {
    const CONTINUOUS: u32 = 0x8000_0000;
    const SYSTEM: u32 = 0x1;
    const DISPLAY: u32 = 0x2;
    unsafe { SetThreadExecutionState(if on { CONTINUOUS | SYSTEM | DISPLAY } else { CONTINUOUS }) };
}

/// True when Windows' display language is Chinese (primary language id 0x04).
pub fn system_is_chinese() -> bool {
    unsafe { GetUserDefaultUILanguage() & 0x3ff == 0x04 }
}
