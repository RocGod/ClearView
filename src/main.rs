// Clear View: a calm, dark image viewer. Behaviour follows app/MECHANICS.md.
// Release builds open without a console window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use eframe::egui::{self, Color32, ColorImage, Key, Rect, Sense, TextureHandle, TextureOptions, Vec2, ViewportCommand, WindowLevel};
use image::DynamicImage;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const EXTS: [&str; 9] = ["bmp", "gif", "ico", "jpeg", "jpg", "png", "tif", "tiff", "webp"];
// Mechanics sheet: short/medium/long jump defaults (pixels, unit estimated).
const SHORT_JUMP: f32 = 500.0;
const MEDIUM_JUMP: f32 = 1000.0;
const LONG_JUMP: f32 = 2000.0;
const SLIDE_SECS: f32 = 3.0; // slideshow rate: 3 seconds (dialog 0x1400068d0, unit index 1 = seconds)
const SHOT_FRAMES: u32 = 120;
const CANVAS: Color32 = Color32::from_rgb(20, 22, 27);
const PANEL: Color32 = Color32::from_rgb(31, 34, 42);
const ACCENT: Color32 = Color32::from_rgb(96, 142, 255);
const MUTED: Color32 = Color32::from_rgb(140, 146, 160);
const REPO: &str = "RocGod/ClearView";
const VERSION: &str = env!("CARGO_PKG_VERSION");
const ERROR: Color32 = Color32::from_rgb(255, 120, 120);

#[derive(Default, PartialEq, Clone, Copy)]
enum Fit {
    Manual,
    #[default]
    Fit,
    BestFit,
}

#[derive(Default, PartialEq, Clone, Copy)]
enum SortBy {
    #[default]
    Name,
    Size,
    Modified,
}

#[derive(Default)]
struct Viewer {
    files: Vec<PathBuf>,
    index: usize,
    img: Option<DynamicImage>,
    tex: Option<TextureHandle>,
    zoom: f32,
    fit: Fit,
    pan: Vec2,
    sort: SortBy,
    descending: bool,
    shuffle: bool,
    slideshow: bool,
    slide_timer: f32,
    fullscreen: bool,
    status: String,
    shot: Option<PathBuf>,
    frames: u32,
    check_updates: bool,
    update_rx: Option<mpsc::Receiver<String>>,
    update: Option<String>, // newer release tag, once found
    install_rx: Option<mpsc::Receiver<Result<PathBuf, String>>>, // installer download in progress
}

fn name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

fn scan(dir: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(dir)
        .map(|rd| {
            rd.filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| {
                    p.extension()
                        .and_then(|e| e.to_str())
                        .map(|e| EXTS.contains(&e.to_lowercase().as_str()))
                        .unwrap_or(false)
                })
                .collect()
        })
        .unwrap_or_default()
}

fn shuffle(v: &mut [PathBuf]) {
    // ponytail: tiny xorshift seeded by the clock, not a real RNG
    let mut s = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1) | 1;
    for i in (1..v.len()).rev() {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        v.swap(i, (s % (i as u64 + 1)) as usize);
    }
}

fn save_png(img: &ColorImage, path: &Path) -> Result<(), String> {
    let raw: Vec<u8> = img.pixels.iter().flat_map(|c| c.to_array()).collect();
    let buf = image::RgbaImage::from_raw(img.size[0] as u32, img.size[1] as u32, raw).ok_or("bad image size")?;
    buf.save(path).map_err(|e| e.to_string())
}

fn update_setting() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("ClearView").join("check_updates"))
}

fn newer(tag: &str, current: &str) -> bool {
    let v = |s: &str| s.trim_start_matches('v').split('.').filter_map(|p| p.parse().ok()).collect::<Vec<u32>>();
    v(tag) > v(current)
}

// Asks GitHub for the latest release in the background (curl.exe ships with Windows 10+); sends the tag if it is newer.
fn spawn_update_check(ctx: egui::Context) -> mpsc::Receiver<String> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut c = std::process::Command::new("curl.exe");
        c.args(["-sL", "--max-time", "10", &format!("https://api.github.com/repos/{REPO}/releases/latest")]);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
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

// Downloads the release's installer to the temp folder in the background.
fn spawn_download(ctx: egui::Context, tag: String) -> mpsc::Receiver<Result<PathBuf, String>> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let dest = std::env::temp_dir().join("ClearView-Setup.exe");
        let mut c = std::process::Command::new("curl.exe");
        c.args(["-fsL", "--max-time", "300", "-o"]).arg(&dest);
        c.arg(format!("https://github.com/{REPO}/releases/download/{tag}/ClearView-Setup.exe"));
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        let ok = c.status().map(|s| s.success()).unwrap_or(false);
        let _ = tx.send(if ok { Ok(dest) } else { Err("Update download failed".into()) });
        ctx.request_repaint();
    });
    rx
}

// Windows won't let an app set itself as default: register Clear View, then open Settings so the user confirms.
#[cfg(windows)]
fn set_default_app() {
    use std::os::windows::process::CommandExt;
    let Ok(exe) = std::env::current_exe() else { return };
    let exe = exe.display().to_string();
    let reg = |key: &str, name: Option<&str>, val: &str| {
        let mut c = std::process::Command::new("reg");
        c.args(["add", &format!(r"HKCU\{key}"), "/f"]);
        match name {
            Some(n) => c.args(["/v", n]),
            None => c.arg("/ve"),
        };
        let _ = c.args(["/d", val]).creation_flags(0x0800_0000).status(); // CREATE_NO_WINDOW
    };
    reg(r"Software\Classes\ClearView.Image\shell\open\command", None, &format!("\"{exe}\" \"%1\""));
    reg(r"Software\Classes\ClearView.Image\DefaultIcon", None, &format!("{exe},0"));
    reg(r"Software\ClearView\Capabilities", Some("ApplicationName"), "Clear View");
    reg(r"Software\ClearView\Capabilities", Some("ApplicationDescription"), "A simple image viewer");
    for e in EXTS {
        reg(r"Software\ClearView\Capabilities\FileAssociations", Some(&format!(".{e}")), "ClearView.Image");
    }
    reg(r"Software\RegisteredApplications", Some("ClearView"), r"Software\ClearView\Capabilities");
    let _ = std::process::Command::new("cmd")
        .args(["/c", "start", "", "ms-settings:defaultapps?registeredAppUser=ClearView"])
        .creation_flags(0x0800_0000)
        .spawn();
}

fn bar_frame() -> egui::Frame {
    egui::Frame::default().fill(PANEL).inner_margin(egui::Margin::symmetric(10, 8))
}

fn welcome(ui: &mut egui::Ui) -> bool {
    let mut open = false;
    ui.vertical_centered(|ui| {
        ui.add_space(ui.available_height() * 0.3);
        ui.heading("Clear View");
        ui.label("Drop an image here, or open one to start.");
        ui.add_space(12.0);
        open = ui.add(egui::Button::new("Open image").fill(ACCENT)).clicked();
        ui.add_space(18.0);
        ui.colored_label(MUTED, "Left/Right browse   +/- zoom   F fit   R rotate   Space slideshow   F11 full screen");
    });
    open
}

impl Viewer {
    fn open(&mut self, ctx: &egui::Context, path: PathBuf) {
        let path = path.canonicalize().unwrap_or(path);
        let dir = path.parent().map(Path::to_path_buf).unwrap_or_default();
        self.files = scan(&dir);
        if !self.files.contains(&path) {
            self.files.insert(0, path.clone());
        }
        self.sort_files();
        self.index = self.files.iter().position(|f| *f == path).unwrap_or(0);
        self.load(ctx);
    }

    fn start_update_check(&mut self, ctx: &egui::Context) {
        self.update_rx = Some(spawn_update_check(ctx.clone()));
    }

    fn open_dialog(&mut self, ctx: &egui::Context) {
        if let Some(p) = rfd::FileDialog::new().add_filter("Images", &EXTS[..]).pick_file() {
            self.open(ctx, p);
        }
    }

    fn sort_files(&mut self) {
        let cur = self.files.get(self.index).cloned();
        match self.sort {
            SortBy::Name => self.files.sort_by_key(|p| name(p).to_lowercase()),
            SortBy::Size => self.files.sort_by_key(|p| p.metadata().map(|m| m.len()).unwrap_or(0)),
            SortBy::Modified => self.files.sort_by_key(|p| p.metadata().and_then(|m| m.modified()).ok()),
        }
        if self.descending {
            self.files.reverse();
        }
        if self.shuffle {
            shuffle(&mut self.files);
        }
        self.index = cur.and_then(|c| self.files.iter().position(|f| *f == c)).unwrap_or(0);
    }

    fn load(&mut self, ctx: &egui::Context) {
        self.img = None;
        self.tex = None;
        self.pan = Vec2::ZERO;
        if self.fit == Fit::Manual {
            self.fit = Fit::Fit; // every new image opens fully visible
        }
        self.status.clear();
        let Some(path) = self.files.get(self.index).cloned() else { return };
        match image::open(&path) {
            Ok(img) => {
                self.img = Some(img);
                self.make_texture(ctx);
            }
            Err(e) => self.status = format!("Could not open {}: {e}", name(&path)),
        }
    }

    fn make_texture(&mut self, ctx: &egui::Context) {
        if let Some(img) = &self.img {
            let rgba = img.to_rgba8();
            let size = [rgba.width() as usize, rgba.height() as usize];
            let color = ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
            self.tex = Some(ctx.load_texture("image", color, TextureOptions::LINEAR));
        }
    }

    fn step(&mut self, ctx: &egui::Context, delta: i32) {
        let n = self.files.len() as i32;
        if n == 0 {
            return;
        }
        self.index = (self.index as i32 + delta).rem_euclid(n) as usize;
        self.load(ctx);
    }

    fn rotate(&mut self, ctx: &egui::Context, clockwise: bool) {
        if let Some(img) = self.img.take() {
            self.img = Some(if clockwise { img.rotate90() } else { img.rotate270() });
            self.pan = Vec2::ZERO;
            self.make_texture(ctx);
        }
    }

    fn image_size(&self) -> Option<Vec2> {
        self.img.as_ref().map(|i| Vec2::new(i.width() as f32, i.height() as f32))
    }

    fn set_zoom(&mut self, z: f32) {
        self.fit = Fit::Manual;
        self.zoom = z.clamp(0.05, 32.0);
    }

    fn zoom_by(&mut self, f: f32) {
        self.set_zoom(self.zoom * f);
    }

    fn apply_fit(&mut self, avail: Vec2) {
        let Some(sz) = self.image_size() else { return };
        let fit = (avail.x / sz.x).min(avail.y / sz.y).clamp(0.05, 32.0);
        match self.fit {
            Fit::Manual => {}
            Fit::Fit => self.zoom = fit,
            Fit::BestFit => self.zoom = fit.min(1.0),
        }
    }

    fn set_fullscreen(&mut self, ctx: &egui::Context, on: bool) {
        self.fullscreen = on;
        ctx.send_viewport_cmd(ViewportCommand::Fullscreen(on));
    }

    fn handle_keys(&mut self, ctx: &egui::Context) {
        let m = ctx.input(|i| i.modifiers);
        let k = |key: Key| ctx.input(|i| i.key_pressed(key));
        if k(Key::ArrowRight) || k(Key::PageDown) {
            self.step(ctx, 1);
        }
        if k(Key::ArrowLeft) || k(Key::PageUp) || k(Key::Backspace) {
            self.step(ctx, -1);
        }
        if k(Key::Home) && !self.files.is_empty() {
            self.index = 0;
            self.load(ctx);
        }
        if k(Key::End) && !self.files.is_empty() {
            self.index = self.files.len() - 1;
            self.load(ctx);
        }
        let jump = if m.ctrl { LONG_JUMP } else if m.shift { MEDIUM_JUMP } else { SHORT_JUMP };
        if k(Key::ArrowUp) {
            self.pan.y += jump;
        }
        if k(Key::ArrowDown) {
            self.pan.y -= jump;
        }
        if k(Key::Plus) || k(Key::Equals) {
            self.zoom_by(1.25);
        }
        if k(Key::Minus) {
            self.zoom_by(0.8);
        }
        if k(Key::Num0) {
            self.set_zoom(1.0);
        }
        if k(Key::F) && !m.ctrl {
            self.fit = match self.fit {
                Fit::Manual => Fit::Fit,
                Fit::Fit => Fit::BestFit,
                Fit::BestFit => Fit::Manual,
            };
        }
        if k(Key::R) {
            self.rotate(ctx, !m.shift);
        }
        if k(Key::Space) {
            self.slideshow = !self.slideshow;
            self.slide_timer = 0.0;
        }
        if k(Key::F11) || (k(Key::Escape) && self.fullscreen) {
            self.set_fullscreen(ctx, !self.fullscreen);
        }
        if k(Key::O) && m.ctrl {
            self.open_dialog(ctx);
        }
    }

    // Screenshot option: draw about SHOT_FRAMES frames, save the picture, exit.
    fn screenshot_step(&mut self, ctx: &egui::Context) {
        let Some(path) = self.shot.clone() else { return };
        ctx.request_repaint(); // keep drawing while unfocused or behind other windows
        self.frames += 1;
        let got = ctx.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });
        if let Some(img) = got {
            if let Err(e) = save_png(&img, &path) {
                eprintln!("screenshot failed: {e}");
            }
            ctx.send_viewport_cmd(ViewportCommand::Close);
        } else if self.frames == SHOT_FRAMES {
            ctx.send_viewport_cmd(ViewportCommand::Screenshot(egui::UserData::default()));
        } else if self.frames > SHOT_FRAMES * 5 {
            ctx.send_viewport_cmd(ViewportCommand::Close); // never got a picture: stop rather than hang
        }
    }

    fn top_bar(&mut self, ctx: &egui::Context, want_open: &mut bool) {
        egui::TopBottomPanel::top("top").frame(bar_frame()).show(ctx, |ui| {
            egui::menu::bar(ui, |ui| {
                ui.menu_button("File", |ui| {
                    if ui.add(egui::Button::new("Open...").shortcut_text("Ctrl+O")).clicked() {
                        *want_open = true;
                    }
                    ui.separator();
                    if ui.checkbox(&mut self.check_updates, "Check for updates").changed() {
                        if let Some(p) = update_setting() {
                            let _ = std::fs::create_dir_all(p.parent().unwrap());
                            let _ = std::fs::write(p, if self.check_updates { "1" } else { "0" });
                        }
                        if self.check_updates {
                            self.start_update_check(ctx);
                        }
                    }
                    #[cfg(windows)]
                    if ui.button("Set as default image viewer").clicked() {
                        set_default_app();
                    }
                    ui.separator();
                    if ui.button("Exit").clicked() {
                        ctx.send_viewport_cmd(ViewportCommand::Close);
                    }
                });
                ui.menu_button("Image", |ui| {
                    if ui.add(egui::Button::new("Previous").shortcut_text("Left")).clicked() {
                        self.step(ctx, -1);
                    }
                    if ui.add(egui::Button::new("Next").shortcut_text("Right")).clicked() {
                        self.step(ctx, 1);
                    }
                    ui.separator();
                    if ui.add(egui::Button::new("Rotate left").shortcut_text("Shift+R")).clicked() {
                        self.rotate(ctx, false);
                    }
                    if ui.add(egui::Button::new("Rotate right").shortcut_text("R")).clicked() {
                        self.rotate(ctx, true);
                    }
                });
                ui.menu_button("View", |ui| {
                    if ui.add(egui::Button::new("Zoom in").shortcut_text("+")).clicked() {
                        self.zoom_by(1.25);
                    }
                    if ui.add(egui::Button::new("Zoom out").shortcut_text("-")).clicked() {
                        self.zoom_by(0.8);
                    }
                    if ui.add(egui::Button::new("Actual size (100%)").shortcut_text("0")).clicked() {
                        self.set_zoom(1.0);
                    }
                    ui.separator();
                    ui.selectable_value(&mut self.fit, Fit::Manual, "Manual zoom");
                    ui.selectable_value(&mut self.fit, Fit::Fit, "Fit window");
                    ui.selectable_value(&mut self.fit, Fit::BestFit, "Best fit");
                    ui.separator();
                    if ui.add(egui::Button::new("Full screen").shortcut_text("F11")).clicked() {
                        self.set_fullscreen(ctx, !self.fullscreen);
                    }
                });
                ui.menu_button("Sort", |ui| {
                    let mut resort = false;
                    for (v, l) in [(SortBy::Name, "Name"), (SortBy::Size, "Size"), (SortBy::Modified, "Date modified")] {
                        resort |= ui.selectable_value(&mut self.sort, v, l).changed();
                    }
                    ui.separator();
                    resort |= ui.checkbox(&mut self.descending, "Descending").changed();
                    resort |= ui.checkbox(&mut self.shuffle, "Shuffle").changed();
                    if resort {
                        self.sort_files();
                    }
                });
                ui.menu_button("Slideshow", |ui| {
                    let play = if self.slideshow { "Pause" } else { "Start" };
                    if ui.add(egui::Button::new(play).shortcut_text("Space")).clicked() {
                        self.slideshow = !self.slideshow;
                        self.slide_timer = 0.0;
                    }
                });
                ui.separator();
                if ui.button("Prev").clicked() {
                    self.step(ctx, -1);
                }
                if ui.button("Next").clicked() {
                    self.step(ctx, 1);
                }
            });
        });
    }

    fn status_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("bottom").frame(bar_frame()).show(ctx, |ui| {
            ui.horizontal(|ui| {
                let title = self.files.get(self.index).map(|p| name(p)).unwrap_or_else(|| "No image open".into());
                ui.strong(title.as_str());
                if !self.files.is_empty() {
                    ui.colored_label(MUTED, format!("{} of {}", self.index + 1, self.files.len()));
                }
                if let Some(s) = self.image_size() {
                    ui.colored_label(MUTED, format!("{} x {} px", s.x, s.y));
                    ui.colored_label(MUTED, format!("{:.0}%", self.zoom * 100.0));
                }
                if self.install_rx.is_some() {
                    ui.colored_label(ACCENT, "Downloading update...");
                } else if let Some(t) = self.update.clone() {
                    if ui.add(egui::Button::new(format!("Install update {t}")).fill(ACCENT)).clicked() {
                        self.status.clear();
                        self.install_rx = Some(spawn_download(ctx.clone(), t));
                    }
                }
                if !self.status.is_empty() {
                    ui.colored_label(ERROR, self.status.as_str());
                }
            });
        });
    }

    fn canvas(&mut self, ctx: &egui::Context, want_open: &mut bool) {
        let bg = if self.fullscreen { Color32::BLACK } else { CANVAS };
        egui::CentralPanel::default().frame(egui::Frame::default().fill(bg)).show(ctx, |ui| {
            let rect = ui.max_rect();
            // interact() does not move the layout cursor, so the welcome text below stays visible.
            let resp = ui.interact(rect, ui.id().with("canvas"), Sense::click_and_drag());
            let (Some(tex), Some(sz)) = (self.tex.clone(), self.image_size()) else {
                *want_open |= welcome(ui);
                return;
            };
            self.apply_fit(rect.size());
            if resp.hovered() {
                let s = ui.input(|i| i.raw_scroll_delta.y);
                if s > 0.0 {
                    self.zoom_by(1.1);
                } else if s < 0.0 {
                    self.zoom_by(1.0 / 1.1);
                }
            }
            let disp = sz * self.zoom;
            let max = ((disp - rect.size()) * 0.5).max(Vec2::ZERO);
            if resp.dragged() {
                self.pan += resp.drag_delta();
            }
            self.pan = Vec2::new(self.pan.x.clamp(-max.x, max.x), self.pan.y.clamp(-max.y, max.y));
            let r = Rect::from_center_size(rect.center() + self.pan, disp);
            let uv = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
            ui.painter().image(tex.id(), r, uv, Color32::WHITE);
        });
    }
}

impl eframe::App for Viewer {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.screenshot_step(ctx);
        self.handle_keys(ctx);
        if let Some(r) = self.install_rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.install_rx = None;
            // The silent per-user installer replaces the files and relaunches the app, so quit once it starts.
            match r.and_then(|p| std::process::Command::new(p).args(["/SILENT", "/CLOSEAPPLICATIONS"]).spawn().map_err(|_| "Could not start the installer".to_string())) {
                Ok(_) => ctx.send_viewport_cmd(ViewportCommand::Close),
                Err(e) => self.status = e,
            }
        }
        if let Some(t) = self.update_rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.update = Some(t);
        }
        if let Some(p) = ctx.input(|i| i.raw.dropped_files.iter().find_map(|f| f.path.clone())) {
            self.open(ctx, p);
        }
        if self.slideshow && !self.files.is_empty() {
            self.slide_timer += ctx.input(|i| i.unstable_dt);
            if self.slide_timer >= SLIDE_SECS {
                self.slide_timer = 0.0;
                self.step(ctx, 1);
            }
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        let mut want_open = false;
        if !self.fullscreen {
            self.top_bar(ctx, &mut want_open);
            self.status_bar(ctx);
        }
        self.canvas(ctx, &mut want_open);
        if want_open {
            self.open_dialog(ctx);
        }
    }
}

fn theme() -> egui::Visuals {
    let mut v = egui::Visuals::dark();
    v.panel_fill = PANEL;
    v.selection.bg_fill = ACCENT;
    v.hyperlink_color = ACCENT;
    v
}

fn main() -> eframe::Result {
    let mut file = None;
    let mut shot = None;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        if a == "--screenshot" {
            shot = args.next().map(PathBuf::from);
        } else {
            file = Some(PathBuf::from(a));
        }
    }
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Clear View")
        .with_icon(eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).unwrap())
        .with_inner_size([1100.0, 720.0])
        .with_min_inner_size([520.0, 360.0]);
    if shot.is_some() {
        // Screenshot check: draw without taking focus, and stay behind other windows.
        viewport = viewport.with_active(false).with_window_level(WindowLevel::AlwaysOnBottom);
    }
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    eframe::run_native(
        "Clear View",
        options,
        Box::new(move |cc| {
            cc.egui_ctx.set_visuals(theme());
            let check_updates = update_setting().and_then(|p| std::fs::read_to_string(p).ok()).map_or(true, |t| t.trim() != "0");
            let mut app = Viewer { zoom: 1.0, check_updates, shot, ..Default::default() };
            if app.check_updates && app.shot.is_none() {
                app.start_update_check(&cc.egui_ctx);
            }
            if let Some(f) = file {
                app.open(&cc.egui_ctx, f);
            }
            Ok(Box::new(app))
        }),
    )
}
