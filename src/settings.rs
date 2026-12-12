//! Settings as plain `key=value` lines (no serde), stored in %APPDATA%\Scribble.

use std::{collections::BTreeMap, path::PathBuf};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Theme {
    System,
    Light,
    Dark,
    Solarized,
    Dracula,
    Crab,
    Slate,
    Panda,
    Forest,
    Sakura,
    Ocean,
}

impl Theme {
    pub const ALL: [Theme; 11] = [Theme::Panda, Theme::Forest, Theme::Sakura, Theme::Ocean, Theme::Slate, Theme::Dracula, Theme::Solarized, Theme::Crab, Theme::Dark, Theme::Light, Theme::System];

    /// [editor background, panel, text, accent]; None for egui's own System / Light / Dark.
    pub fn palette(self) -> Option<[[u8; 3]; 4]> {
        Some(match self {
            Theme::Panda => [[30, 31, 32], [16, 16, 17], [236, 236, 230], [142, 196, 90]],
            Theme::Forest => [[24, 40, 30], [15, 28, 21], [222, 236, 214], [176, 212, 92]],
            Theme::Sakura => [[42, 31, 40], [30, 21, 29], [244, 228, 236], [240, 140, 180]],
            Theme::Ocean => [[19, 30, 50], [11, 19, 34], [214, 228, 244], [80, 180, 240]],
            Theme::Slate => [[51, 56, 69], [41, 45, 56], [170, 177, 194], [78, 224, 138]],
            Theme::Dracula => [[40, 42, 54], [33, 34, 44], [248, 248, 242], [189, 147, 249]],
            Theme::Solarized => [[0, 43, 54], [7, 54, 66], [147, 161, 161], [38, 139, 210]],
            Theme::Crab => [[43, 24, 20], [58, 32, 26], [250, 232, 214], [232, 112, 62]],
            Theme::System | Theme::Light | Theme::Dark => return None,
        })
    }

    /// The same four colors for every theme, for drawing its card in Settings.
    pub fn preview(self) -> [[u8; 3]; 4] {
        self.palette().unwrap_or(match self {
            Theme::Light => [[255, 255, 255], [232, 232, 232], [60, 60, 60], [0, 110, 210]],
            Theme::System => [[120, 120, 120], [80, 80, 80], [235, 235, 235], [90, 170, 255]],
            _ => [[10, 10, 10], [27, 27, 27], [180, 180, 180], [90, 170, 255]],
        })
    }
    pub fn name(self) -> &'static str {
        match self {
            Theme::System => "System",
            Theme::Light => "Light",
            Theme::Dark => "Dark",
            Theme::Solarized => "Solarized Dark",
            Theme::Dracula => "Dracula",
            Theme::Crab => "Sunburnt Crab",
            Theme::Slate => "Slate",
            Theme::Panda => "Panda",
            Theme::Forest => "Bamboo Forest",
            Theme::Sakura => "Sakura",
            Theme::Ocean => "Ocean",
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Settings {
    pub theme: Theme,
    pub font: String,
    pub font_size: f32,
    pub line_spacing: f32,
    pub wrap: bool,
    pub line_numbers: bool,
    pub whitespace: bool,
    pub current_line: bool,
    pub typewriter: bool,
    pub auto_indent: bool,
    pub auto_close: bool,
    pub autocomplete: bool,
    pub toolbar: bool,
    /// Editor text color; None follows the theme.
    pub text_color: Option<[u8; 3]>,
    /// Highlight color; None follows the theme.
    pub accent: Option<[u8; 3]>,
    pub bamboo: bool,
    pub spell: bool,
    /// Changed shortcuts by command name; empty text means "no shortcut".
    pub keys: BTreeMap<String, String>,
    pub tab_width: usize,
    pub goal: u32,
    pub recent: Vec<PathBuf>,
    /// x, y, width, height of the window; `maximized` overrides it.
    pub window: Option<[f32; 4]>,
    pub maximized: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Theme::Panda, font: "Monospace".into(), font_size: 15.0, line_spacing: 1.2, wrap: true,
            line_numbers: true, whitespace: false, current_line: true, typewriter: false, auto_indent: true,
            auto_close: true, autocomplete: true, toolbar: true, text_color: None, accent: None, bamboo: true, spell: true, keys: BTreeMap::new(), tab_width: 4, goal: 0, recent: vec![], window: None, maximized: false,
        }
    }
}

impl Settings {
    pub fn dir() -> PathBuf {
        std::env::var_os("APPDATA").map_or_else(|| PathBuf::from("."), PathBuf::from).join("Scribble")
    }

    pub fn to_text(&self) -> String {
        let b = |v: bool| if v { 1 } else { 0 };
        let mut s = format!(
            "theme={}\nfont={}\nfont_size={}\nline_spacing={}\nwrap={}\nline_numbers={}\nwhitespace={}\ncurrent_line={}\ntypewriter={}\nauto_indent={}\nauto_close={}\nautocomplete={}\ntoolbar={}\ntab_width={}\ngoal={}\nmaximized={}\n",
            self.theme.name(), self.font, self.font_size, self.line_spacing, b(self.wrap), b(self.line_numbers),
            b(self.whitespace), b(self.current_line), b(self.typewriter), b(self.auto_indent), b(self.auto_close), b(self.autocomplete), b(self.toolbar),
            self.tab_width, self.goal, b(self.maximized),
        );
        if let Some([r, g, b]) = self.text_color {
            s += &format!("text_color={r},{g},{b}\n");
        }
        if let Some([r, g, b]) = self.accent {
            s += &format!("accent={r},{g},{b}\n");
        }
        s += &format!("bamboo={}\nspell={}\n", b(self.bamboo), b(self.spell));
        if let Some([x, y, w, h]) = self.window {
            s += &format!("window={x},{y},{w},{h}\n");
        }
        for (cmd, combo) in &self.keys {
            s += &format!("key.{cmd}={combo}\n");
        }
        for p in &self.recent {
            s += &format!("recent={}\n", p.display());
        }
        s
    }

    pub fn parse(text: &str) -> Self {
        let mut s = Self::default();
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            let on = v == "1";
            match k {
                "theme" => s.theme = Theme::ALL.into_iter().find(|t| t.name() == v).unwrap_or(s.theme),
                "font" => s.font = v.into(),
                "font_size" => s.font_size = v.parse().map_or(s.font_size, |f: f32| f.clamp(6.0, 96.0)),
                "line_spacing" => s.line_spacing = v.parse().map_or(s.line_spacing, |f: f32| f.clamp(1.0, 3.0)),
                "wrap" => s.wrap = on,
                "line_numbers" => s.line_numbers = on,
                "whitespace" => s.whitespace = on,
                "current_line" => s.current_line = on,
                "typewriter" => s.typewriter = on,
                "auto_indent" => s.auto_indent = on,
                "auto_close" => s.auto_close = on,
                "autocomplete" => s.autocomplete = on,
                "toolbar" => s.toolbar = on,
                "text_color" => {
                    let n: Vec<u8> = v.split(',').filter_map(|p| p.parse().ok()).collect();
                    if let [r, g, b] = n[..] {
                        s.text_color = Some([r, g, b]);
                    }
                }
                "accent" => {
                    let n: Vec<u8> = v.split(',').filter_map(|p| p.parse().ok()).collect();
                    if let [r, g, b] = n[..] {
                        s.accent = Some([r, g, b]);
                    }
                }
                "bamboo" => s.bamboo = on,
                "spell" => s.spell = on,
                "tab_width" => s.tab_width = v.parse().map_or(s.tab_width, |n: usize| n.clamp(1, 16)),
                "goal" => s.goal = v.parse().unwrap_or(0),
                "maximized" => s.maximized = on,
                "window" => {
                    let n: Vec<f32> = v.split(',').filter_map(|p| p.parse().ok()).collect();
                    // Reject minimized-window sentinels (-32000) and tiny sizes.
                    if let [x, y, w, h] = n[..] {
                        if w >= 200.0 && h >= 150.0 && x > -5000.0 && y > -5000.0 {
                            s.window = Some([x, y, w, h]);
                        }
                    }
                }
                "recent" => s.recent.push(v.into()),
                _ => {
                    if let Some(cmd) = k.strip_prefix("key.") {
                        s.keys.insert(cmd.into(), v.into());
                    }
                }
            }
        }
        s
    }

    pub fn load() -> Self {
        std::fs::read_to_string(Self::dir().join("settings.txt")).map(|t| Self::parse(&t)).unwrap_or_default()
    }

    pub fn save(&self) {
        let dir = Self::dir();
        if std::fs::create_dir_all(&dir).is_ok() {
            let _ = std::fs::write(dir.join("settings.txt"), self.to_text());
        }
    }

    pub fn remember(&mut self, p: PathBuf) {
        self.recent.retain(|r| *r != p);
        self.recent.insert(0, p);
        self.recent.truncate(10);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_round_trip() {
        let mut s = Settings { keys: [("New".into(), "Alt+N".into()), ("Save".into(), String::new())].into(), accent: Some([1, 2, 3]), bamboo: false, theme: Theme::Forest, font_size: 18.0, wrap: false, goal: 500, ..Default::default() };
        s.window = Some([10.0, 20.0, 900.0, 700.0]);
        s.text_color = Some([250, 200, 40]);
        s.toolbar = false;
        s.remember("C:/a.txt".into());
        assert_eq!(Settings::parse(&s.to_text()), s);
    }

    #[test]
    fn bad_values_fall_back() {
        let s = Settings::parse("font_size=abc\nwindow=-32000,-32000,160,28\ntheme=Nope\njunk");
        assert_eq!(s, Settings::default());
    }

    #[test]
    fn recent_is_deduped_and_capped() {
        let mut s = Settings::default();
        for i in 0..15 {
            s.remember(format!("f{i}").into());
        }
        s.remember("f14".into());
        assert_eq!((s.recent.len(), s.recent[0].to_str()), (10, Some("f14")));
    }
}
