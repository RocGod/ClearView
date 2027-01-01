// Saved settings: %APPDATA%\ClearView\settings.ini, one `key=value` per line.
use std::path::PathBuf;

#[derive(Default, PartialEq, Clone, Copy)]
pub enum Fit {
    Manual,
    #[default]
    Fit,
    BestFit,
}

impl Fit {
    fn from(n: u8) -> Self {
        match n {
            0 => Fit::Manual,
            2 => Fit::BestFit,
            _ => Fit::Fit,
        }
    }
}

#[derive(Default, PartialEq, Clone, Copy)]
pub enum SortBy {
    #[default]
    Name,
    Size,
    Modified,
    Created,
}

impl SortBy {
    fn from(n: u8) -> Self {
        match n {
            1 => SortBy::Size,
            2 => SortBy::Modified,
            3 => SortBy::Created,
            _ => SortBy::Name,
        }
    }
}

#[derive(Default, PartialEq, Clone, Copy)]
pub enum Theme {
    #[default]
    System,
    Dark,
    Light,
}

impl Theme {
    fn from(n: u8) -> Self {
        match n {
            1 => Theme::Dark,
            2 => Theme::Light,
            _ => Theme::System,
        }
    }
}

#[derive(Clone, PartialEq)]
pub struct Settings {
    pub theme: Theme,
    pub strip: bool, // thumbnail strip visible
    pub info: bool,  // info panel visible
    pub bg: u8,      // canvas colour: 0 theme, 1 black, 2 grey, 3 white
    pub accent: u8,  // index into the accent colour presets
    pub lang: u8,    // 0 follow Windows, 1 English, 2 Chinese
    pub slide_secs: u8,
    pub slide_loop: bool,
    pub check_updates: bool,
    pub auto_update: bool, // install new versions without asking
    pub fit: Fit,
    pub sort: SortBy,
    pub descending: bool,
    pub shuffle: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { theme: Theme::System, strip: true, info: false, bg: 0, accent: 0, lang: 0, slide_secs: 3, slide_loop: true, check_updates: true, auto_update: true, fit: Fit::Fit, sort: SortBy::Name, descending: false, shuffle: false }
    }
}

fn dir() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("ClearView"))
}

impl Settings {
    pub fn parse(text: &str) -> Self {
        let mut s = Settings::default();
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            let (k, v) = (k.trim(), v.trim());
            let n = v.parse::<u8>().unwrap_or(0);
            match k {
                "check_updates" => s.check_updates = v != "0",
                "auto_update" => s.auto_update = v != "0",
                "fit" => s.fit = Fit::from(n),
                "sort" => s.sort = SortBy::from(n),
                "descending" => s.descending = v == "1",
                "shuffle" => s.shuffle = v == "1",
                "theme" => s.theme = Theme::from(n),
                "strip" => s.strip = v != "0",
                "info" => s.info = v == "1",
                "bg" => s.bg = n.min(3),
                "lang" => s.lang = n.min(2),
                "accent" => s.accent = n.min(4),
                "slide_secs" => s.slide_secs = n.clamp(1, 120),
                "slide_loop" => s.slide_loop = v != "0",
                _ => {}
            }
        }
        s
    }

    pub fn text(&self) -> String {
        // Manual zoom is per image, so it is saved as "fit window".
        let fit = if self.fit == Fit::Manual { Fit::Fit } else { self.fit };
        format!(
            "check_updates={}\nauto_update={}\nfit={}\nsort={}\ndescending={}\nshuffle={}\ntheme={}\nstrip={}\ninfo={}\nbg={}\naccent={}\nlang={}\nslide_secs={}\nslide_loop={}\n",
            self.check_updates as u8, self.auto_update as u8, fit as u8, self.sort as u8, self.descending as u8, self.shuffle as u8, self.theme as u8, self.strip as u8, self.info as u8, self.bg, self.accent, self.lang, self.slide_secs, self.slide_loop as u8
        )
    }

    pub fn load() -> Self {
        let Some(dir) = dir() else { return Settings::default() };
        if let Ok(t) = std::fs::read_to_string(dir.join("settings.ini")) {
            return Settings::parse(&t);
        }
        // Older versions kept only the update flag in a file of its own.
        let off = std::fs::read_to_string(dir.join("check_updates")).map_or(false, |t| t.trim() == "0");
        Settings { check_updates: !off, ..Settings::default() }
    }

    pub fn save(text: &str) {
        if let Some(dir) = dir() {
            let _ = std::fs::create_dir_all(&dir);
            let _ = std::fs::write(dir.join("settings.ini"), text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        let s = Settings { theme: Theme::Light, strip: false, info: true, bg: 2, accent: 3, lang: 2, slide_secs: 10, slide_loop: false, check_updates: false, auto_update: false, fit: Fit::BestFit, sort: SortBy::Created, descending: true, shuffle: true };
        assert!(Settings::parse(&s.text()) == s);
        assert!(Settings::parse("garbage\nfit=9") == Settings::default());
    }
}
