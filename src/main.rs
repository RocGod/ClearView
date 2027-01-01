// Clear View: a calm, dark image viewer. Behaviour follows app/MECHANICS.md.
// Release builds open without a console window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod files;
mod i18n;
mod loader;
#[cfg(windows)]
mod platform;
mod settings;
mod update;

use eframe::egui::{self, Color32, ColorImage, Key, Rect, Sense, TextureHandle, TextureOptions, Vec2, ViewportCommand, WindowLevel};
use i18n::tr;
use files::{is_image, name, natural_cmp, scan, shuffle, EXTS};
use image::{DynamicImage, RgbaImage};
use loader::Decoded;
use settings::{Fit, Settings, SortBy, Theme};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc};
use std::time::Duration;

// Mechanics sheet: short/medium/long jump defaults (pixels, unit estimated).
const SHORT_JUMP: f32 = 500.0;
const MEDIUM_JUMP: f32 = 1000.0;
const LONG_JUMP: f32 = 2000.0;
// Slideshow default is 3 seconds (original dialog 0x1400068d0); now a saved setting.
const SHOT_FRAMES: u32 = 120;
const STRIP_H: f32 = 84.0; // thumbnail strip height
const THUMB: f32 = 72.0; // thumbnail box
const ITEM_W: f32 = 80.0; // thumbnail slot width
// Aurora theme: the accent colour is a saved choice among these presets.
const ACCENTS: [(&str, Color32); 5] = [
    ("Violet", Color32::from_rgb(140, 102, 255)),
    ("Pink", Color32::from_rgb(255, 110, 199)),
    ("Teal", Color32::from_rgb(40, 200, 185)),
    ("Blue", Color32::from_rgb(80, 140, 255)),
    ("Orange", Color32::from_rgb(255, 150, 60)),
];
static ACCENT_IDX: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

fn accent() -> Color32 {
    ACCENTS[ACCENT_IDX.load(std::sync::atomic::Ordering::Relaxed) as usize % ACCENTS.len()].1
}
const ERROR: Color32 = Color32::from_rgb(255, 120, 120);

struct Viewer {
    files: Vec<PathBuf>,
    index: usize,
    // What is on screen: decoded frames, which one is showing, quarter turns applied on top.
    cur: Option<Arc<Decoded>>,
    frame: usize,
    frame_time: f32, // ms spent on the current frame
    turns: u8,
    textures: Vec<Option<TextureHandle>>, // one per frame, built when first shown
    // Decoding happens on background threads. `cache` holds the current and neighbouring images.
    cache: Vec<(PathBuf, Arc<Decoded>)>,
    pending: HashSet<PathBuf>,
    tx: mpsc::Sender<loader::Done>,
    rx: mpsc::Receiver<loader::Done>,
    zoom: f32,
    pan: Vec2,
    slideshow: bool,
    slide_timer: f32,
    fullscreen: bool,
    status: String,
    shot: Option<PathBuf>,
    frames: u32,
    cfg: Settings,
    saved: String, // settings text last written to disk
    update_rx: Option<mpsc::Receiver<Result<Option<String>, String>>>,
    update: Option<String>, // newer release tag, once found
    install_rx: Option<mpsc::Receiver<Result<PathBuf, String>>>, // new exe download in progress
    update_prompt: bool, // ask the user whether to update
    manual_check: bool,  // the check was started from the menu, so report "up to date"
    confirm_delete: bool,
    rename: Option<String>, // new name being typed
    // Thumbnail strip: textures made on demand, decoded on background threads.
    thumbs: HashMap<PathBuf, TextureHandle>,
    thumb_pending: HashSet<PathBuf>,
    thumb_tx: mpsc::Sender<(PathBuf, Option<ColorImage>)>,
    thumb_rx: mpsc::Receiver<(PathBuf, Option<ColorImage>)>,
    strip_index: usize, // image the strip last scrolled to
    info: Vec<(String, String)>, // rows of the info panel, for `info_for`
    info_for: Option<PathBuf>,
    idle: f32, // seconds since the mouse last moved (hides the cursor in full screen)
    sys_zh: bool, // Windows display language is Chinese
    awake: bool,  // sleep prevention currently on
    cropping: bool,
    crop: Option<(egui::Pos2, egui::Pos2)>, // drag in screen coordinates
    img_rect: Rect, // where the image was drawn last frame
}

fn save_png(img: &ColorImage, path: &Path) -> Result<(), String> {
    let raw: Vec<u8> = img.pixels.iter().flat_map(|c| c.to_array()).collect();
    let buf = image::RgbaImage::from_raw(img.size[0] as u32, img.size[1] as u32, raw).ok_or("bad image size")?;
    buf.save(path).map_err(|e| e.to_string())
}

// egui's built-in font has no CJK glyphs: borrow one from Windows so file names in Chinese/Japanese/Korean show.
fn install_fonts(ctx: &egui::Context) {
    let win = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".into());
    let found = ["msyh.ttc", "msyh.ttf", "simsun.ttc", "YuGothR.ttc", "malgun.ttf"]
        .iter()
        .find_map(|f| std::fs::read(Path::new(&win).join("Fonts").join(f)).ok());
    let Some(bytes) = found else { return };
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert("cjk".into(), Arc::new(egui::FontData::from_owned(bytes)));
    for fam in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
        fonts.families.entry(fam).or_default().push("cjk".into()); // last: only fills glyphs the main font lacks
    }
    ctx.set_fonts(fonts);
}

// (canvas, panel, muted text) for the active theme.
fn pal(ctx: &egui::Context) -> (Color32, Color32, Color32) {
    if ctx.style().visuals.dark_mode {
        (Color32::from_rgb(18, 13, 31), Color32::from_rgb(28, 19, 52), Color32::from_rgb(179, 163, 214))
    } else {
        (Color32::from_rgb(255, 245, 251), Color32::from_rgb(255, 255, 255), Color32::from_rgb(138, 119, 181))
    }
}

fn bar_frame(ctx: &egui::Context) -> egui::Frame {
    egui::Frame::default().fill(pal(ctx).1).inner_margin(egui::Margin::symmetric(10, 6))
}

/// Fills `rect` with a four-corner gradient (top-left, top-right, bottom-right, bottom-left).
fn gradient(p: &egui::Painter, rect: Rect, c: [Color32; 4]) {
    let mut m = egui::Mesh::default();
    for (pos, col) in [rect.left_top(), rect.right_top(), rect.right_bottom(), rect.left_bottom()].into_iter().zip(c) {
        m.colored_vertex(pos, col);
    }
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(egui::Shape::mesh(m));
}

fn tool(ui: &mut egui::Ui, icon: &str, tip: &str) -> bool {
    let b = egui::Button::new(egui::RichText::new(icon).size(16.0)).frame(false).min_size(Vec2::new(30.0, 26.0));
    ui.add(b).on_hover_text(tip).clicked()
}

// Seconds since 1970 to "YYYY-MM-DD HH:MM" in UTC (ponytail: no local time zone without a date crate).
fn utc(t: std::time::SystemTime) -> String {
    let s = t.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) as i64;
    let (days, rem) = (s.div_euclid(86400), s.rem_euclid(86400));
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + (m <= 2) as i64;
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02} UTC", rem / 3600, rem % 3600 / 60)
}

fn rot(img: &RgbaImage, turns: u8) -> RgbaImage {
    match turns {
        1 => image::imageops::rotate90(img),
        2 => image::imageops::rotate180(img),
        3 => image::imageops::rotate270(img),
        _ => img.clone(),
    }
}

fn welcome(ui: &mut egui::Ui) -> bool {
    let muted = pal(ui.ctx()).2;
    let mut open = false;
    ui.vertical_centered(|ui| {
        ui.add_space(ui.available_height() * 0.3);
        ui.heading("Clear View");
        ui.label(tr("Drop an image here, or open one to start."));
        ui.add_space(12.0);
        open = ui.add(egui::Button::new(tr("Open image")).fill(accent())).clicked();
        ui.add_space(18.0);
        ui.colored_label(muted, tr("Left/Right browse   +/- zoom   F fit   R rotate   Space slideshow   F11 full screen"));
    });
    open
}

impl Viewer {
    fn new(cfg: Settings, shot: Option<PathBuf>) -> Self {
        let (tx, rx) = mpsc::channel();
        let (thumb_tx, thumb_rx) = mpsc::channel();
        Viewer {
            files: vec![],
            index: 0,
            cur: None,
            frame: 0,
            frame_time: 0.0,
            turns: 0,
            textures: vec![],
            cache: vec![],
            pending: HashSet::new(),
            tx,
            rx,
            zoom: 1.0,
            pan: Vec2::ZERO,
            slideshow: false,
            slide_timer: 0.0,
            fullscreen: false,
            status: String::new(),
            shot,
            frames: 0,
            saved: cfg.text(),
            cfg,
            update_rx: None,
            update: None,
            install_rx: None,
            update_prompt: false,
            manual_check: false,
            confirm_delete: false,
            rename: None,
            thumbs: HashMap::new(),
            thumb_pending: HashSet::new(),
            thumb_tx,
            thumb_rx,
            strip_index: usize::MAX,
            info: vec![],
            info_for: None,
            idle: 0.0,
            #[cfg(windows)]
            sys_zh: platform::system_is_chinese(),
            #[cfg(not(windows))]
            sys_zh: false,
            awake: false,
            cropping: false,
            crop: None,
            img_rect: Rect::NOTHING,
        }
    }

    /// Opens one file (its whole folder becomes the playlist), several files, or a folder.
    fn open_paths(&mut self, ctx: &egui::Context, paths: Vec<PathBuf>) {
        if let [p] = paths.as_slice() {
            if p.is_file() {
                return self.open(ctx, p.clone());
            }
        }
        let mut list: Vec<PathBuf> = vec![];
        for p in paths {
            if p.is_dir() {
                list.extend(scan(&p));
            } else if is_image(&p) {
                list.push(p);
            }
        }
        list.dedup();
        if list.is_empty() {
            self.status = tr("No images found").into();
            return;
        }
        self.files = list;
        self.index = 0;
        self.sort_files();
        self.index = 0;
        self.goto(ctx);
    }

    fn open(&mut self, ctx: &egui::Context, path: PathBuf) {
        let path = path.canonicalize().unwrap_or(path);
        let dir = path.parent().map(Path::to_path_buf).unwrap_or_default();
        self.files = scan(&dir);
        if !self.files.contains(&path) {
            self.files.insert(0, path.clone());
        }
        self.sort_files();
        self.index = self.files.iter().position(|f| *f == path).unwrap_or(0);
        self.goto(ctx);
    }

    fn begin_update(&mut self, ctx: &egui::Context) {
        if let (Some(t), None) = (self.update.clone(), &self.install_rx) {
            self.status.clear();
            self.update_prompt = false;
            self.install_rx = Some(update::spawn_download(ctx.clone(), t));
        }
    }

    /// Handles finished checks and downloads: prompt or update on its own, then swap the exe and restart.
    fn poll_update(&mut self, ctx: &egui::Context) {
        if let Some(r) = self.update_rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.update_rx = None;
            let manual = std::mem::take(&mut self.manual_check);
            match r {
                Ok(Some(tag)) => {
                    self.update = Some(tag);
                    if self.cfg.auto_update {
                        self.begin_update(ctx);
                    } else {
                        self.update_prompt = true; // let the user decide
                    }
                }
                Ok(None) if manual => self.status = tr("You are up to date").to_string(),
                Err(e) if manual => self.status = tr(&e).to_string(),
                _ => {}
            }
        }
        if let Some(r) = self.install_rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.install_rx = None;
            let swapped = r.and_then(|new| {
                let exe = std::env::current_exe().map_err(|e| e.to_string())?;
                update::swap(&exe, &new)?;
                std::process::Command::new(&exe).spawn().map_err(|e| e.to_string())
            });
            match swapped {
                Ok(_) => ctx.send_viewport_cmd(ViewportCommand::Close), // the new version is already starting
                Err(e) => self.status = tr(&e).to_string(),
            }
        }
    }

    fn update_dialog(&mut self, ctx: &egui::Context) {
        let Some(tag) = self.update.clone().filter(|_| self.update_prompt) else { return };
        egui::Window::new(tr("Update available")).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            ui.label(format!("Clear View {tag}  ({} {})", tr("New version"), update::VERSION));
            ui.label(tr("Update now?"));
            ui.horizontal(|ui| {
                if ui.add(egui::Button::new(tr("Update now")).fill(accent())).clicked() {
                    self.begin_update(ctx);
                }
                if ui.button(tr("Later")).clicked() {
                    self.update_prompt = false; // the status bar keeps an Install update button
                }
            });
        });
    }

    fn start_update_check(&mut self, ctx: &egui::Context) {
        self.update_rx = Some(update::spawn_check(ctx.clone()));
    }

    fn open_dialog(&mut self, ctx: &egui::Context) {
        if let Some(ps) = rfd::FileDialog::new().add_filter("Images", &EXTS[..]).pick_files() {
            self.open_paths(ctx, ps);
        }
    }

    fn sort_files(&mut self) {
        let cur = self.files.get(self.index).cloned();
        let meta = |p: &PathBuf| p.metadata().ok();
        match self.cfg.sort {
            SortBy::Name => {
                let mut keyed: Vec<_> = self.files.drain(..).map(|p| (name(&p).to_lowercase(), p)).collect();
                keyed.sort_by(|a, b| natural_cmp(&a.0, &b.0));
                self.files = keyed.into_iter().map(|(_, p)| p).collect();
            }
            SortBy::Size => self.files.sort_by_cached_key(|p| meta(p).map(|m| m.len())),
            SortBy::Modified => self.files.sort_by_cached_key(|p| meta(p).and_then(|m| m.modified().ok())),
            SortBy::Created => self.files.sort_by_cached_key(|p| meta(p).and_then(|m| m.created().ok())),
        }
        if self.cfg.descending {
            self.files.reverse();
        }
        if self.cfg.shuffle {
            shuffle(&mut self.files);
        }
        self.index = cur.and_then(|c| self.files.iter().position(|f| *f == c)).unwrap_or(0);
    }

    /// Shows the image at `self.index`: straight from the cache if it is there, else decode it in the background.
    fn goto(&mut self, ctx: &egui::Context) {
        self.status.clear();
        let Some(path) = self.files.get(self.index).cloned() else { return };
        if let Some(d) = self.cache.iter().find(|(p, _)| *p == path).map(|(_, d)| d.clone()) {
            self.show(d);
        } else {
            self.request(ctx, &path); // the previous image stays up until this one is ready
        }
        let n = self.files.len();
        if n > 1 {
            for step in [1, n - 1] {
                let next = self.files[(self.index + step) % n].clone();
                if !self.cache.iter().any(|(p, _)| *p == next) {
                    self.request(ctx, &next); // preload both neighbours
                }
            }
        }
    }

    fn request(&mut self, ctx: &egui::Context, path: &Path) {
        if self.pending.insert(path.to_path_buf()) {
            loader::spawn(ctx, &self.tx, path.to_path_buf());
        }
    }

    fn show(&mut self, d: Arc<Decoded>) {
        self.textures = vec![None; d.frames.len()];
        self.cur = Some(d);
        self.frame = 0;
        self.frame_time = 0.0;
        self.turns = 0;
        self.pan = Vec2::ZERO;
        if self.cfg.fit == Fit::Manual {
            self.cfg.fit = Fit::Fit; // every new image opens fully visible
        }
    }

    /// File and camera details for the info panel, rebuilt when the image changes.
    fn refresh_info(&mut self) {
        let cur = self.current();
        if cur == self.info_for {
            return;
        }
        self.info_for = cur.clone();
        self.info.clear();
        let Some(p) = cur else { return };
        let mut add = |k: &str, v: String| self.info.push((k.to_string(), v));
        add(tr("Name"), name(&p));
        add(tr("Folder"), p.parent().map(|d| d.display().to_string().trim_start_matches(r"\\?\").to_string()).unwrap_or_default());
        if let Ok(m) = p.metadata() {
            add(tr("Size"), format!("{:.1} KB", m.len() as f64 / 1024.0));
            if let Ok(t) = m.modified() {
                add(tr("Modified"), utc(t));
            }
        }
        if let Some(d) = &self.cur {
            let (w, h) = d.frames[0].0.dimensions();
            add(tr("Dimensions"), format!("{w} x {h} px"));
            if d.frames.len() > 1 {
                add(tr("Frames"), d.frames.len().to_string());
            }
        }
        let exif = std::fs::File::open(&p).ok().and_then(|f| exif::Reader::new().read_from_container(&mut std::io::BufReader::new(f)).ok());
        if let Some(e) = exif {
            for (k, tag) in [
                (tr("Camera"), exif::Tag::Model),
                (tr("Lens"), exif::Tag::LensModel),
                (tr("Taken"), exif::Tag::DateTimeOriginal),
                (tr("Exposure"), exif::Tag::ExposureTime),
                (tr("Aperture"), exif::Tag::FNumber),
                (tr("ISO"), exif::Tag::PhotographicSensitivity),
                (tr("Focal length"), exif::Tag::FocalLength),
            ] {
                if let Some(f) = e.get_field(tag, exif::In::PRIMARY) {
                    add(k, f.display_value().with_unit(&e).to_string().trim_matches('"').to_string());
                }
            }
        }
    }

    fn info_panel(&mut self, ctx: &egui::Context) {
        self.refresh_info();
        let (_, panel, muted) = pal(ctx);
        egui::SidePanel::right("info")
            .default_width(240.0)
            .frame(egui::Frame::default().fill(panel).inner_margin(egui::Margin::same(10)))
            .show(ctx, |ui| {
                ui.strong(tr("Info"));
                ui.add_space(6.0);
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for (k, v) in &self.info {
                        ui.colored_label(muted, k);
                        ui.add(egui::Label::new(v).wrap());
                        ui.add_space(4.0);
                    }
                });
            });
    }

    fn poll_thumbs(&mut self, ctx: &egui::Context) {
        while let Ok((path, img)) = self.thumb_rx.try_recv() {
            self.thumb_pending.remove(&path);
            if let Some(img) = img {
                self.thumbs.insert(path, ctx.load_texture("thumb", img, TextureOptions::LINEAR));
            }
        }
        if self.thumbs.len() > 600 {
            self.thumbs.clear(); // ponytail: crude cap on memory; the visible ones are rebuilt next frame
        }
    }

    fn request_thumb(&mut self, ctx: &egui::Context, path: &Path) {
        if self.thumb_pending.len() >= 6 || !self.thumb_pending.insert(path.to_path_buf()) {
            return;
        }
        let (tx, ctx, path) = (self.thumb_tx.clone(), ctx.clone(), path.to_path_buf());
        std::thread::spawn(move || {
            // ponytail: decodes the whole file; JPEG scaled decoding would be faster for huge photos.
            let img = loader::decode(&path).ok().map(|d| {
                let t = image::imageops::thumbnail(&d.frames[0].0, THUMB as u32 * 2, THUMB as u32 * 2);
                ColorImage::from_rgba_unmultiplied([t.width() as usize, t.height() as usize], t.as_raw())
            });
            let _ = tx.send((path, img));
            ctx.request_repaint();
        });
    }

    fn strip(&mut self, ctx: &egui::Context) {
        let (canvas, panel, _) = pal(ctx);
        egui::TopBottomPanel::bottom("strip")
            .exact_height(STRIP_H)
            .frame(egui::Frame::default().fill(panel).inner_margin(egui::Margin::symmetric(6, 4)))
            .show(ctx, |ui| {
                let n = self.files.len();
                let follow = self.strip_index != self.index;
                egui::ScrollArea::horizontal().auto_shrink([false, false]).show_viewport(ui, |ui, vp| {
                    ui.set_width(n as f32 * ITEM_W);
                    let top = ui.min_rect().min;
                    if follow {
                        let r = Rect::from_min_size(top + Vec2::new(self.index as f32 * ITEM_W, 0.0), Vec2::new(ITEM_W, THUMB));
                        ui.scroll_to_rect(r, Some(egui::Align::Center));
                    }
                    let first = (vp.min.x / ITEM_W).floor().max(0.0) as usize;
                    let last = ((vp.max.x / ITEM_W).ceil() as usize + 1).min(n);
                    for i in first..last {
                        let slot = Rect::from_min_size(top + Vec2::new(i as f32 * ITEM_W, 0.0), Vec2::new(ITEM_W - 4.0, THUMB + 4.0));
                        let path = self.files[i].clone();
                        let resp = ui.interact(slot, ui.id().with(("thumb", i)), Sense::click());
                        let current = i == self.index;
                        ui.painter().rect_filled(slot, 12.0, if current { accent().gamma_multiply(0.35) } else { canvas });
                        match self.thumbs.get(&path) {
                            Some(t) => {
                                let s = t.size_vec2();
                                let k = ((THUMB - 4.0) / s.x).min((THUMB - 4.0) / s.y);
                                let r = Rect::from_center_size(slot.center(), s * k);
                                ui.painter().image(t.id(), r, Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
                            }
                            None => self.request_thumb(ctx, &path),
                        }
                        if current {
                            ui.painter().rect_stroke(slot, 12.0, egui::Stroke::new(2.0_f32, accent()), egui::StrokeKind::Inside);
                        }
                        if resp.on_hover_text(name(&path)).clicked() && !current {
                            self.index = i;
                            self.goto(ctx);
                        }
                    }
                });
                self.strip_index = self.index;
            });
    }

    /// Takes finished decodes from the background threads.
    fn poll_loader(&mut self) {
        while let Ok((path, res)) = self.rx.try_recv() {
            self.pending.remove(&path);
            let is_cur = self.files.get(self.index) == Some(&path);
            match res {
                Ok(d) => {
                    self.cache.retain(|(p, _)| *p != path);
                    self.cache.push((path, d.clone()));
                    if is_cur {
                        self.show(d);
                    }
                }
                Err(e) if is_cur => self.status = format!("{} {}: {e}", tr("Could not open"), name(&path)),
                Err(_) => {}
            }
        }
        // Keep only the current image and its two neighbours.
        let n = self.files.len();
        if n > 0 {
            let keep: Vec<&PathBuf> = [0, 1, n - 1].iter().map(|d| &self.files[(self.index + d) % n]).collect();
            self.cache.retain(|(p, _)| keep.contains(&p));
        }
    }

    fn step(&mut self, ctx: &egui::Context, delta: i32) {
        let n = self.files.len() as i32;
        if n == 0 {
            return;
        }
        self.index = (self.index as i32 + delta).rem_euclid(n) as usize;
        self.goto(ctx);
    }

    /// Moves to the next animation frame when its delay has passed.
    fn animate(&mut self, ctx: &egui::Context) {
        let Some(d) = self.cur.clone() else { return };
        if d.frames.len() < 2 {
            return;
        }
        self.frame_time += ctx.input(|i| i.unstable_dt).min(0.25) * 1000.0;
        loop {
            let delay = d.frames[self.frame].1 as f32;
            if self.frame_time < delay {
                ctx.request_repaint_after(Duration::from_millis((delay - self.frame_time).ceil().max(1.0) as u64));
                break;
            }
            self.frame_time -= delay;
            self.frame = (self.frame + 1) % d.frames.len();
        }
    }

    fn frame_texture(&mut self, ctx: &egui::Context) -> Option<TextureHandle> {
        let d = self.cur.as_ref()?;
        let slot = self.textures.get_mut(self.frame)?;
        if slot.is_none() {
            let src = &d.frames[self.frame].0;
            let rotated = match self.turns {
                1 => Some(image::imageops::rotate90(src)),
                2 => Some(image::imageops::rotate180(src)),
                3 => Some(image::imageops::rotate270(src)),
                _ => None,
            };
            let img = rotated.as_ref().unwrap_or(src);
            let color = ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
            *slot = Some(ctx.load_texture("frame", color, TextureOptions::LINEAR));
        }
        slot.clone()
    }

    fn rotate(&mut self, clockwise: bool) {
        if self.cur.is_some() {
            self.turns = (self.turns + if clockwise { 1 } else { 3 }) % 4;
            self.textures.iter_mut().for_each(|t| *t = None);
            self.pan = Vec2::ZERO;
        }
    }

    fn image_size(&self) -> Option<Vec2> {
        let (w, h) = self.cur.as_ref()?.frames[0].0.dimensions();
        Some(if self.turns % 2 == 1 { Vec2::new(h as f32, w as f32) } else { Vec2::new(w as f32, h as f32) })
    }

    fn set_zoom(&mut self, z: f32) {
        self.cfg.fit = Fit::Manual;
        self.zoom = z.clamp(0.05, 32.0);
    }

    fn zoom_by(&mut self, f: f32) {
        self.set_zoom(self.zoom * f);
    }

    fn apply_fit(&mut self, avail: Vec2) {
        let Some(sz) = self.image_size() else { return };
        let fit = (avail.x / sz.x).min(avail.y / sz.y).clamp(0.05, 32.0);
        match self.cfg.fit {
            Fit::Manual => {}
            Fit::Fit => self.zoom = fit,
            Fit::BestFit => self.zoom = fit.min(1.0),
        }
    }

    fn set_fullscreen(&mut self, ctx: &egui::Context, on: bool) {
        self.fullscreen = on;
        ctx.send_viewport_cmd(ViewportCommand::Fullscreen(on));
    }

    fn current(&self) -> Option<PathBuf> {
        self.files.get(self.index).cloned()
    }

    /// The frame on screen with the quarter turns applied.
    fn shown(&self) -> Option<RgbaImage> {
        Some(rot(&self.cur.as_ref()?.frames[self.frame].0, self.turns))
    }

    /// Replaces the open image's frames (rotation baked in first, then `f`). The cache keeps the original: edits last until you save or leave.
    fn transform(&mut self, f: impl Fn(&RgbaImage) -> RgbaImage) {
        let Some(d) = self.cur.clone() else { return };
        let frames: Vec<_> = d.frames.iter().map(|(im, ms)| (f(&rot(im, self.turns)), *ms)).collect();
        self.frame = self.frame.min(frames.len() - 1);
        self.textures = vec![None; frames.len()];
        self.cur = Some(Arc::new(Decoded { frames }));
        self.turns = 0;
        self.pan = Vec2::ZERO;
    }

    fn apply_crop(&mut self) {
        self.cropping = false;
        let Some((a, b)) = self.crop.take() else { return };
        let (r, z) = (self.img_rect, self.zoom);
        let sel = Rect::from_two_pos(a, b).intersect(r);
        if sel.width() < 2.0 || sel.height() < 2.0 {
            return;
        }
        let (x, y) = (((sel.min.x - r.min.x) / z).round() as u32, ((sel.min.y - r.min.y) / z).round() as u32);
        let (w, h) = ((sel.width() / z).round() as u32, (sel.height() / z).round() as u32);
        self.transform(|im| {
            let (x, y) = (x.min(im.width() - 1), y.min(im.height() - 1));
            image::imageops::crop_imm(im, x, y, w.min(im.width() - x).max(1), h.min(im.height() - y).max(1)).to_image()
        });
    }

    fn save_as(&mut self) {
        let (Some(img), Some(cur)) = (self.shown(), self.current()) else { return };
        let stem = cur.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let mut dlg = rfd::FileDialog::new()
            .add_filter("PNG", &["png"])
            .add_filter("JPEG", &["jpg", "jpeg"])
            .add_filter("BMP", &["bmp"])
            .add_filter("WebP", &["webp"])
            .set_file_name(format!("{stem}.png"));
        if let Some(dir) = cur.parent() {
            dlg = dlg.set_directory(dir);
        }
        let Some(mut path) = dlg.save_file() else { return };
        if path.extension().is_none() {
            path.set_extension("png");
        }
        let jpeg = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("jpg") || e.eq_ignore_ascii_case("jpeg"));
        let dynimg = DynamicImage::ImageRgba8(img);
        // ponytail: saves the frame on screen only (an animation becomes a still); JPEG has no alpha.
        let res = if jpeg { DynamicImage::ImageRgb8(dynimg.to_rgb8()).save(&path) } else { dynimg.save(&path) };
        self.status = match res {
            Ok(()) => format!("{}: {}", tr("Saved"), name(&path)),
            Err(e) => format!("{}: {e}", tr("Could not save")),
        };
    }

    fn copy_image(&mut self, ctx: &egui::Context) {
        let Some(img) = self.shown() else { return };
        ctx.copy_image(ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw()));
        self.status = tr("Image copied").into();
    }

    fn delete_current(&mut self, ctx: &egui::Context) {
        let Some(p) = self.current() else { return };
        #[cfg(windows)]
        let ok = platform::recycle(&p);
        #[cfg(not(windows))]
        let ok = std::fs::remove_file(&p).is_ok();
        if !ok {
            self.status = format!("{} {}", tr("Could not delete"), name(&p));
            return;
        }
        self.files.remove(self.index);
        self.cache.retain(|(c, _)| *c != p);
        if self.files.is_empty() {
            self.cur = None;
            self.textures.clear();
        } else {
            self.index = self.index.min(self.files.len() - 1);
            self.goto(ctx);
        }
    }

    fn rename_current(&mut self, new: &str) {
        let Some(p) = self.current() else { return };
        let to = p.with_file_name(new);
        if new.is_empty() || to.exists() && to != p {
            self.status = tr("Name is empty or already exists").into();
        } else if let Err(e) = std::fs::rename(&p, &to) {
            self.status = format!("{}: {e}", tr("Rename failed"));
        } else {
            self.files[self.index] = to.clone();
            for (c, _) in self.cache.iter_mut().filter(|(c, _)| *c == p) {
                *c = to.clone();
            }
        }
    }

    /// Actions shared by the File menu and the right-click menu.
    fn file_actions(&mut self, ui: &mut egui::Ui) {
        let has = self.current().is_some();
        ui.add_enabled_ui(has, |ui| {
            if ui.add(egui::Button::new(tr("Copy image")).shortcut_text("Ctrl+C")).clicked() {
                self.copy_image(ui.ctx());
                ui.close_menu();
            }
            if ui.button(tr("Copy file path")).clicked() {
                ui.ctx().copy_text(self.current().map(|p| p.display().to_string()).unwrap_or_default());
                ui.close_menu();
            }
            if ui.button(tr("Copy file name")).clicked() {
                ui.ctx().copy_text(self.current().map(|p| name(&p)).unwrap_or_default());
                ui.close_menu();
            }
            ui.separator();
            if ui.add(egui::Button::new(tr("Rename...")).shortcut_text("F2")).clicked() {
                self.rename = self.current().map(|p| name(&p));
                ui.close_menu();
            }
            if ui.add(egui::Button::new(tr("Delete")).shortcut_text("Del")).clicked() {
                self.confirm_delete = true;
                ui.close_menu();
            }
            #[cfg(windows)]
            {
                ui.separator();
                let p = self.current().unwrap_or_default();
                if ui.button(tr("Show in folder")).clicked() {
                    platform::show_in_folder(&p);
                    ui.close_menu();
                }
                if ui.button(tr("Properties")).clicked() {
                    platform::properties(&p);
                    ui.close_menu();
                }
                if ui.button(tr("Print...")).clicked() {
                    platform::print(&p);
                    ui.close_menu();
                }
                if ui.button(tr("Set as desktop wallpaper")).clicked() {
                    platform::set_wallpaper(&p);
                    ui.close_menu();
                }
            }
        });
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        if self.confirm_delete {
            let n = self.current().map(|p| name(&p)).unwrap_or_default();
            egui::Window::new(tr("Delete")).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
                ui.strong(n.as_str());
                ui.label(tr("Move to the Recycle Bin?"));
                ui.horizontal(|ui| {
                    if ui.button(tr("Delete")).clicked() || ctx.input(|i| i.key_pressed(Key::Enter)) {
                        self.confirm_delete = false;
                        self.delete_current(ctx);
                    }
                    if ui.button(tr("Cancel")).clicked() || ctx.input(|i| i.key_pressed(Key::Escape)) {
                        self.confirm_delete = false;
                    }
                });
            });
        }
        if let Some(mut text) = self.rename.take() {
            let mut keep = true;
            egui::Window::new(tr("Rename")).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
                let r = ui.add(egui::TextEdit::singleline(&mut text).desired_width(320.0));
                r.request_focus();
                ui.horizontal(|ui| {
                    if ui.button(tr("Rename")).clicked() || ctx.input(|i| i.key_pressed(Key::Enter)) {
                        self.rename_current(text.trim());
                        keep = false;
                    }
                    if ui.button(tr("Cancel")).clicked() || ctx.input(|i| i.key_pressed(Key::Escape)) {
                        keep = false;
                    }
                });
            });
            if keep {
                self.rename = Some(text);
            }
        }
    }

    fn handle_keys(&mut self, ctx: &egui::Context) {
        if self.confirm_delete || self.rename.is_some() {
            return; // a dialog has the keyboard
        }
        let m = ctx.input(|i| i.modifiers);
        let k = |key: Key| ctx.input(|i| i.key_pressed(key));
        if self.cropping {
            if k(Key::Enter) {
                self.apply_crop();
            } else if k(Key::Escape) {
                self.cropping = false;
                self.crop = None;
            }
            return;
        }
        if k(Key::ArrowRight) || k(Key::PageDown) {
            self.step(ctx, 1);
        }
        if k(Key::ArrowLeft) || k(Key::PageUp) || k(Key::Backspace) {
            self.step(ctx, -1);
        }
        if k(Key::Home) && !self.files.is_empty() {
            self.index = 0;
            self.goto(ctx);
        }
        if k(Key::End) && !self.files.is_empty() {
            self.index = self.files.len() - 1;
            self.goto(ctx);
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
            self.cfg.fit = match self.cfg.fit {
                Fit::Manual => Fit::Fit,
                Fit::Fit => Fit::BestFit,
                Fit::BestFit => Fit::Manual,
            };
        }
        if k(Key::R) {
            self.rotate(!m.shift);
        }
        if k(Key::Space) {
            self.slideshow = !self.slideshow;
            self.slide_timer = 0.0;
        }
        if k(Key::F11) || (k(Key::Escape) && self.fullscreen) {
            self.set_fullscreen(ctx, !self.fullscreen);
        }
        if k(Key::Delete) {
            self.confirm_delete = self.current().is_some();
        }
        if k(Key::F2) {
            self.rename = self.current().map(|p| name(&p));
        }
        if ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Copy))) {
            self.copy_image(ctx);
        }
        if k(Key::I) && !m.ctrl {
            self.cfg.info = !self.cfg.info;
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
        egui::TopBottomPanel::top("top").frame(bar_frame(ctx)).show(ctx, |ui| {
            egui::menu::bar(ui, |ui| {
                ui.menu_button(tr("File"), |ui| {
                    if ui.add(egui::Button::new(tr("Open...")).shortcut_text("Ctrl+O")).clicked() {
                        *want_open = true;
                    }
                    ui.separator();
                    self.file_actions(ui);
                    ui.separator();
                    if ui.checkbox(&mut self.cfg.check_updates, tr("Check for updates")).changed() && self.cfg.check_updates {
                        self.start_update_check(ctx);
                    }
                    ui.add_enabled(self.cfg.check_updates, egui::Checkbox::new(&mut self.cfg.auto_update, tr("Update automatically")));
                    if ui.button(tr("Check for updates now")).clicked() {
                        self.manual_check = true;
                        self.start_update_check(ctx);
                        ui.close_menu();
                    }
                    #[cfg(windows)]
                    if ui.button(tr("Set as default image viewer")).clicked() {
                        platform::set_default_app();
                    }
                    ui.separator();
                    if ui.button(tr("Exit")).clicked() {
                        ctx.send_viewport_cmd(ViewportCommand::Close);
                    }
                });
                ui.menu_button(tr("Image"), |ui| {
                    if ui.add(egui::Button::new(tr("Previous")).shortcut_text("Left")).clicked() {
                        self.step(ctx, -1);
                    }
                    if ui.add(egui::Button::new(tr("Next")).shortcut_text("Right")).clicked() {
                        self.step(ctx, 1);
                    }
                    ui.separator();
                    if ui.add(egui::Button::new(tr("Rotate left")).shortcut_text("Shift+R")).clicked() {
                        self.rotate(false);
                    }
                    if ui.add(egui::Button::new(tr("Rotate right")).shortcut_text("R")).clicked() {
                        self.rotate(true);
                    }
                    ui.separator();
                    let has = self.cur.is_some();
                    ui.add_enabled_ui(has, |ui| {
                        if ui.button(tr("Flip horizontal")).clicked() {
                            self.transform(|i| image::imageops::flip_horizontal(i));
                            ui.close_menu();
                        }
                        if ui.button(tr("Flip vertical")).clicked() {
                            self.transform(|i| image::imageops::flip_vertical(i));
                            ui.close_menu();
                        }
                        if ui.button(tr("Crop...")).clicked() {
                            self.cropping = true;
                            self.crop = None;
                            ui.close_menu();
                        }
                        if ui.button(tr("Save as...")).clicked() {
                            ui.close_menu();
                            self.save_as();
                        }
                    });
                });
                ui.menu_button(tr("View"), |ui| {
                    if ui.add(egui::Button::new(tr("Zoom in")).shortcut_text("+")).clicked() {
                        self.zoom_by(1.25);
                    }
                    if ui.add(egui::Button::new(tr("Zoom out")).shortcut_text("-")).clicked() {
                        self.zoom_by(0.8);
                    }
                    if ui.add(egui::Button::new(tr("Actual size (100%)")).shortcut_text("0")).clicked() {
                        self.set_zoom(1.0);
                    }
                    ui.separator();
                    ui.selectable_value(&mut self.cfg.fit, Fit::Manual, tr("Manual zoom"));
                    ui.selectable_value(&mut self.cfg.fit, Fit::Fit, tr("Fit window"));
                    ui.selectable_value(&mut self.cfg.fit, Fit::BestFit, tr("Best fit"));
                    ui.separator();
                    if ui.add(egui::Button::new(tr("Full screen")).shortcut_text("F11")).clicked() {
                        self.set_fullscreen(ctx, !self.fullscreen);
                    }
                    ui.separator();
                    ui.checkbox(&mut self.cfg.strip, tr("Thumbnail strip"));
                    ui.add(egui::Checkbox::new(&mut self.cfg.info, tr("Info panel"))).on_hover_text("Shortcut: I");
                    ui.menu_button(tr("Background"), |ui| {
                        for (v, l) in [(0, tr("Theme")), (1, tr("Black")), (2, tr("Grey")), (3, tr("White"))] {
                            ui.selectable_value(&mut self.cfg.bg, v, l);
                        }
                    });
                    ui.menu_button(tr("Accent colour"), |ui| {
                        for (i, (n, c)) in ACCENTS.iter().enumerate() {
                            ui.selectable_value(&mut self.cfg.accent, i as u8, egui::RichText::new(tr(n)).color(*c));
                        }
                    });
                    ui.menu_button(tr("Language"), |ui| {
                        for (v, l) in [(0, tr("Auto")), (1, "English"), (2, "简体中文")] {
                            ui.selectable_value(&mut self.cfg.lang, v, l);
                        }
                    });
                    ui.menu_button(tr("Theme"), |ui| {
                        for (v, l) in [(Theme::System, tr("System")), (Theme::Dark, tr("Dark")), (Theme::Light, tr("Light"))] {
                            ui.selectable_value(&mut self.cfg.theme, v, l);
                        }
                    });
                });
                ui.menu_button(tr("Sort"), |ui| {
                    let mut resort = false;
                    for (v, l) in [(SortBy::Name, tr("Name")), (SortBy::Size, tr("Size")), (SortBy::Modified, tr("Date modified")), (SortBy::Created, tr("Date created"))] {
                        resort |= ui.selectable_value(&mut self.cfg.sort, v, l).changed();
                    }
                    ui.separator();
                    resort |= ui.checkbox(&mut self.cfg.descending, tr("Descending")).changed();
                    resort |= ui.checkbox(&mut self.cfg.shuffle, tr("Shuffle")).changed();
                    if resort {
                        self.sort_files();
                    }
                });
                ui.menu_button(tr("Slideshow"), |ui| {
                    let play = if self.slideshow { tr("Pause") } else { tr("Start") };
                    if ui.add(egui::Button::new(play).shortcut_text("Space")).clicked() {
                        self.slideshow = !self.slideshow;
                        self.slide_timer = 0.0;
                    }
                    ui.separator();
                    ui.add(egui::Slider::new(&mut self.cfg.slide_secs, 1..=60).text(tr("Interval")).suffix(" s"));
                    ui.checkbox(&mut self.cfg.slide_loop, tr("Loop"));
                });
            });
        });
        egui::TopBottomPanel::top("tools").frame(bar_frame(ctx)).show(ctx, |ui| {
            let top = ui.max_rect().left_top();
            let w = ui.max_rect().width();
            ui.horizontal(|ui| {
                if tool(ui, "\u{23CF}", tr("Open (Ctrl+O)")) {
                    *want_open = true;
                }
                ui.separator();
                if tool(ui, "\u{25C0}", tr("Previous (Left)")) {
                    self.step(ctx, -1);
                }
                if tool(ui, "\u{25B6}", tr("Next (Right)")) {
                    self.step(ctx, 1);
                }
                ui.separator();
                if tool(ui, "\u{2796}", tr("Zoom out (-)")) {
                    self.zoom_by(0.8);
                }
                if tool(ui, "\u{2795}", tr("Zoom in (+)")) {
                    self.zoom_by(1.25);
                }
                if tool(ui, "1:1", tr("Actual size (0)")) {
                    self.set_zoom(1.0);
                }
                if tool(ui, "\u{2B1C}", tr("Fit window (F)")) {
                    self.cfg.fit = Fit::Fit;
                }
                ui.separator();
                if tool(ui, "\u{21BA}", tr("Rotate left (Shift+R)")) {
                    self.rotate(false);
                }
                if tool(ui, "\u{21BB}", tr("Rotate right (R)")) {
                    self.rotate(true);
                }
                if tool(ui, "\u{1F5D0}", tr("Copy image (Ctrl+C)")) {
                    self.copy_image(ctx);
                }
                if tool(ui, "\u{1F5D1}", tr("Delete (Del)")) {
                    self.confirm_delete = self.current().is_some();
                }
                ui.separator();
                if tool(ui, if self.slideshow { "\u{23F8}" } else { "\u{23F5}" }, tr("Slideshow (Space)")) {
                    self.slideshow = !self.slideshow;
                    self.slide_timer = 0.0;
                }
                if tool(ui, "\u{26F6}", tr("Full screen (F11)")) {
                    self.set_fullscreen(ctx, !self.fullscreen);
                }
                // Theme toggle, at the right end: dark <-> light (System stays available in View -> Theme).
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let dark = ctx.style().visuals.dark_mode;
                    if tool(ui, "\u{25D1}", tr("Switch theme")) {
                        self.cfg.theme = if dark { Theme::Light } else { Theme::Dark };
                    }
                });
            });
            let y = ui.min_rect().bottom() + 5.0;
            gradient(ui.painter(), Rect::from_min_max(egui::pos2(top.x - 10.0, y - 2.0), egui::pos2(top.x + w + 10.0, y)), [accent(), accent().gamma_multiply(0.15), accent().gamma_multiply(0.15), accent()]);
        });
    }

    fn status_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("bottom").frame(bar_frame(ctx)).show(ctx, |ui| {
            let muted = pal(ctx).2;
            ui.horizontal(|ui| {
                let title = self.files.get(self.index).map(|p| name(p)).unwrap_or_else(|| tr("No image open").into());
                ui.strong(title.as_str());
                if !self.files.is_empty() {
                    ui.colored_label(muted, format!("{} {} {}", self.index + 1, tr("of"), self.files.len()));
                }
                if let Some(s) = self.image_size() {
                    ui.colored_label(muted, format!("{} x {} px", s.x, s.y));
                    ui.colored_label(muted, format!("{:.0}%", self.zoom * 100.0));
                }
                if self.cropping {
                    ui.colored_label(accent(), tr("Drag to select the area, Enter to apply, Esc to cancel"));
                }
                if self.install_rx.is_some() {
                    ui.colored_label(accent(), tr("Downloading update..."));
                } else if let Some(t) = self.update.clone() {
                    if ui.add(egui::Button::new(format!("{} {t}", tr("Install update"))).fill(accent())).clicked() {
                        self.begin_update(ctx);
                    }
                }
                if !self.status.is_empty() {
                    ui.colored_label(ERROR, self.status.as_str());
                }
            });
        });
    }

    fn canvas(&mut self, ctx: &egui::Context, want_open: &mut bool) {
        let bg = if self.fullscreen {
            Color32::BLACK
        } else {
            match self.cfg.bg {
                1 => Color32::BLACK,
                2 => Color32::from_gray(110),
                3 => Color32::WHITE,
                _ => pal(ctx).0,
            }
        };
        let grad = !self.fullscreen && self.cfg.bg == 0;
        let frame_fill = if grad { Color32::TRANSPARENT } else { bg };
        egui::CentralPanel::default().frame(egui::Frame::default().fill(frame_fill)).show(ctx, |ui| {
            let rect = ui.max_rect();
            if grad {
                let (a, b, c) = if ctx.style().visuals.dark_mode {
                    (Color32::from_rgb(42, 18, 72), Color32::from_rgb(15, 42, 68), Color32::from_rgb(12, 59, 58))
                } else {
                    (Color32::from_rgb(255, 227, 245), Color32::from_rgb(230, 226, 255), Color32::from_rgb(216, 251, 245))
                };
                let flat = pal(ctx).0;
                let soft = |x: Color32| x.lerp_to_gamma(flat, 0.65); // ponytail: mostly flat, just a hint of colour
                gradient(ui.painter(), rect, [soft(a), soft(b), soft(c), soft(b)]);
            }
            // interact() does not move the layout cursor, so the welcome text below stays visible.
            let resp = ui.interact(rect, ui.id().with("canvas"), Sense::click_and_drag());
            let (Some(tex), Some(sz)) = (self.frame_texture(ui.ctx()), self.image_size()) else {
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
            // Mouse: double-click = full screen, middle click = fit/actual size, back/forward buttons browse.
            if resp.double_clicked() && !self.cropping {
                self.set_fullscreen(ctx, !self.fullscreen);
            }
            if resp.middle_clicked() {
                if self.cfg.fit == Fit::Manual { self.cfg.fit = Fit::Fit } else { self.set_zoom(1.0) }
            }
            let (back, fwd) = ctx.input(|i| (i.pointer.button_clicked(egui::PointerButton::Extra1), i.pointer.button_clicked(egui::PointerButton::Extra2)));
            if back {
                self.step(ctx, -1);
            }
            if fwd {
                self.step(ctx, 1);
            }
            if resp.dragged() && !self.cropping {
                self.pan += resp.drag_delta();
            }
            self.pan = Vec2::new(self.pan.x.clamp(-max.x, max.x), self.pan.y.clamp(-max.y, max.y));
            let r = Rect::from_center_size(rect.center() + self.pan, disp);
            let uv = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
            ui.painter().image(tex.id(), r, uv, Color32::WHITE);
            self.img_rect = r;
            if self.cropping {
                if resp.drag_started() {
                    self.crop = ctx.pointer_interact_pos().map(|p| (p, p));
                }
                if let (true, Some(c), Some(p)) = (resp.dragged(), self.crop.as_mut(), ctx.pointer_interact_pos()) {
                    c.1 = p;
                }
                if let Some((a, b)) = self.crop {
                    let s = Rect::from_two_pos(a, b);
                    ui.painter().rect_filled(s, 0.0, accent().gamma_multiply(0.15));
                    ui.painter().rect_stroke(s, 0.0, egui::Stroke::new(2.0_f32, accent()), egui::StrokeKind::Middle);
                }
            }
            resp.context_menu(|ui| self.file_actions(ui));
        });
    }
}

impl eframe::App for Viewer {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.screenshot_step(ctx);
        self.handle_keys(ctx);
        self.poll_update(ctx);
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect());
        if !dropped.is_empty() {
            self.open_paths(ctx, dropped);
        }
        if ACCENT_IDX.swap(self.cfg.accent, std::sync::atomic::Ordering::Relaxed) != self.cfg.accent {
            style(ctx); // rebuild the widget colours around the new accent
        }
        i18n::set_chinese(match self.cfg.lang {
            1 => false,
            2 => true,
            _ => self.sys_zh,
        });
        if self.slideshow != self.awake {
            self.awake = self.slideshow;
            #[cfg(windows)]
            platform::keep_awake(self.awake); // no sleep or screen-off while a slideshow runs
        }
        self.poll_loader();
        self.poll_thumbs(ctx);
        // Full screen: hide the cursor after 2 s without movement.
        if ctx.input(|i| i.pointer.delta() != Vec2::ZERO) {
            self.idle = 0.0;
        } else {
            self.idle += ctx.input(|i| i.unstable_dt);
        }
        if self.fullscreen && self.idle > 2.0 {
            ctx.set_cursor_icon(egui::CursorIcon::None);
        } else if self.fullscreen {
            ctx.request_repaint_after(Duration::from_millis(500));
        }
        self.animate(ctx);
        ctx.set_theme(match self.cfg.theme {
            Theme::System => egui::ThemePreference::System,
            Theme::Dark => egui::ThemePreference::Dark,
            Theme::Light => egui::ThemePreference::Light,
        });
        if self.slideshow && !self.files.is_empty() {
            self.slide_timer += ctx.input(|i| i.unstable_dt);
            if self.slide_timer >= self.cfg.slide_secs as f32 {
                self.slide_timer = 0.0;
                if !self.cfg.slide_loop && self.index + 1 >= self.files.len() {
                    self.slideshow = false;
                } else {
                    self.step(ctx, 1);
                }
            }
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        let mut want_open = false;
        if !self.fullscreen {
            self.top_bar(ctx, &mut want_open);
            self.status_bar(ctx);
            if self.cfg.info {
                self.info_panel(ctx);
            }
            if self.cfg.strip && self.files.len() > 1 {
                self.strip(ctx);
            }
        }
        self.canvas(ctx, &mut want_open);
        self.dialogs(ctx);
        self.update_dialog(ctx);
        if want_open {
            self.open_dialog(ctx);
        }
        let text = self.cfg.text();
        if text != self.saved {
            Settings::save(&text);
            self.saved = text;
        }
    }
}

fn style(ctx: &egui::Context) {
    for (theme, mut v) in [(egui::Theme::Dark, egui::Visuals::dark()), (egui::Theme::Light, egui::Visuals::light())] {
        v.selection.bg_fill = accent();
        v.hyperlink_color = accent();
        let dark = theme == egui::Theme::Dark;
        v.panel_fill = if dark { Color32::from_rgb(28, 19, 52) } else { Color32::WHITE };
        v.window_fill = v.panel_fill;
        v.window_corner_radius = egui::CornerRadius::same(22);
        v.menu_corner_radius = egui::CornerRadius::same(16);
        v.window_stroke = egui::Stroke::new(1.0_f32, accent().gamma_multiply(0.5));
        for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
            w.corner_radius = egui::CornerRadius::same(12);
        }
        v.widgets.hovered.bg_fill = accent().gamma_multiply(if dark { 0.35 } else { 0.22 });
        v.widgets.hovered.weak_bg_fill = v.widgets.hovered.bg_fill;
        v.widgets.active.bg_fill = accent().gamma_multiply(0.6);
        v.widgets.active.weak_bg_fill = v.widgets.active.bg_fill;
        if dark {
            v.override_text_color = Some(Color32::from_rgb(246, 237, 255));
        } else {
            v.override_text_color = Some(Color32::from_rgb(43, 29, 77));
        }
        ctx.set_visuals_of(theme, v);
    }
}

fn main() -> eframe::Result {
    // Switches: --fullscreen, --slideshow, --interval N, --sort name|size|modified|created, --desc, --shuffle. Other arguments are files or folders.
    let mut paths = vec![];
    let mut shot = None;
    let (mut full, mut slide) = (false, false);
    let mut cfg = Settings::load();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--screenshot" => shot = args.next().map(PathBuf::from),
            "--fullscreen" | "-f" => full = true,
            "--slideshow" => slide = true,
            "--desc" => cfg.descending = true,
            "--shuffle" => cfg.shuffle = true,
            "--interval" => cfg.slide_secs = args.next().and_then(|v| v.parse::<u8>().ok()).map_or(cfg.slide_secs, |n| n.clamp(1, 120)),
            "--sort" => {
                cfg.sort = match args.next().as_deref() {
                    Some("size") => SortBy::Size,
                    Some("modified") => SortBy::Modified,
                    Some("created") => SortBy::Created,
                    _ => SortBy::Name,
                }
            }
            _ => paths.push(PathBuf::from(a)),
        }
    }
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Clear View")
        .with_icon(eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).unwrap())
        .with_inner_size([1100.0, 720.0])
        .with_min_inner_size([520.0, 360.0])
        .with_fullscreen(full);
    if shot.is_some() {
        // Screenshot check: draw without taking focus, and stay behind other windows.
        viewport = viewport.with_active(false).with_window_level(WindowLevel::AlwaysOnBottom);
    }
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    eframe::run_native(
        "Clear View",
        options,
        Box::new(move |cc| {
            update::cleanup(); // leftovers of a finished update
            ACCENT_IDX.store(cfg.accent, std::sync::atomic::Ordering::Relaxed);
            style(&cc.egui_ctx);
            install_fonts(&cc.egui_ctx);
            let mut app = Viewer::new(cfg, shot);
            app.fullscreen = full;
            app.slideshow = slide;
            if app.cfg.check_updates && app.shot.is_none() {
                app.start_update_check(&cc.egui_ctx);
            }
            if !paths.is_empty() {
                app.open_paths(&cc.egui_ctx, paths);
            }
            Ok(Box::new(app))
        }),
    )
}
