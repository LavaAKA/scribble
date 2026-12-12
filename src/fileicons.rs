//! Hand-drawn explorer icons: a two-tone folder and a colored badge per file type.

use eframe::egui::{pos2, vec2, Align2, Color32, CornerRadius, FontId, Painter, Pos2, Rect, Shape, Stroke, StrokeKind};

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

const BLUE: Color32 = rgb(92, 160, 245);
const GREEN: Color32 = rgb(78, 205, 130);
const YELLOW: Color32 = rgb(232, 194, 76);
const ORANGE: Color32 = rgb(236, 137, 74);
const RED: Color32 = rgb(232, 98, 112);
const PURPLE: Color32 = rgb(170, 130, 240);
const TEAL: Color32 = rgb(70, 190, 200);
const GRAY: Color32 = rgb(150, 158, 176);

/// (short mark, color) for a file name. An empty mark draws plain text lines.
pub fn badge(name: &str) -> (&'static str, Color32) {
    let lower = name.to_ascii_lowercase();
    if lower == "gradlew" || lower.ends_with(".gradle") || lower.ends_with(".gradle.kts") {
        return ("G", TEAL);
    }
    if lower.starts_with("readme") {
        return ("i", BLUE);
    }
    if lower.starts_with(".git") {
        return ("git", ORANGE);
    }
    match lower.rsplit_once('.').map_or("", |(_, e)| e) {
        "rs" => ("rs", ORANGE),
        "kt" | "kts" => ("K", PURPLE),
        "java" => ("J", RED),
        "py" => ("py", BLUE),
        "js" | "jsx" | "mjs" => ("JS", YELLOW),
        "ts" | "tsx" => ("TS", BLUE),
        "c" | "h" => ("C", BLUE),
        "cpp" | "hpp" => ("C+", BLUE),
        "cs" => ("C#", PURPLE),
        "go" => ("go", TEAL),
        "html" | "htm" | "xml" => ("<>", ORANGE),
        "css" | "scss" => ("#", PURPLE),
        "json" => ("{}", YELLOW),
        "yml" | "yaml" => ("Y", RED),
        "toml" | "ini" | "cfg" | "properties" => ("=", GRAY),
        "md" | "markdown" => ("M", BLUE),
        "bat" | "cmd" | "sh" | "ps1" => (">_", GREEN),
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "ico" => ("▲", GREEN),
        "zip" | "jar" | "gz" | "7z" => ("Z", YELLOW),
        "lock" => ("L", GRAY),
        _ => ("", GRAY),
    }
}

/// A rounded, tinted square carrying the file type's mark, centered on `c`.
pub fn file(p: &Painter, c: Pos2, name: &str) {
    let (mark, color) = badge(name);
    let r = Rect::from_center_size(c, vec2(18.0, 18.0));
    p.rect_filled(r, CornerRadius::same(8), color.gamma_multiply(0.18));
    if mark.is_empty() {
        for (dy, w) in [(-3.5, 9.0), (0.0, 9.0), (3.5, 6.0)] {
            p.line_segment([pos2(c.x - 4.5, c.y + dy), pos2(c.x - 4.5 + w, c.y + dy)], Stroke::new(1.3, color));
        }
    } else {
        let size = if mark.chars().count() > 2 { 8.0 } else if mark.chars().count() == 2 { 9.5 } else { 11.5 };
        p.text(c, Align2::CENTER_CENTER, mark, FontId::proportional(size), color);
    }
}

/// Folders people recognize get their own color.
pub fn folder_color(name: &str) -> Color32 {
    match name.to_ascii_lowercase().as_str() {
        "src" | "source" | "lib" => GREEN,
        "build" | "dist" | "out" | "bin" => ORANGE,
        "gradle" | ".gradle" => TEAL,
        "website" | "web" | "public" | "docs" => BLUE,
        "assets" | "images" | "img" | "res" | "resources" => PURPLE,
        "test" | "tests" => YELLOW,
        _ => GRAY,
    }
}

/// A filled folder, with its front flap tipped forward when open.
pub fn folder(p: &Painter, c: Pos2, color: Color32, open: bool) {
    let at = |x: f32, y: f32| pos2(c.x + x, c.y + y);
    let round = CornerRadius::same(3);
    let back = color.gamma_multiply(0.55);
    p.rect_filled(Rect::from_min_max(at(-9.0, -7.0), at(-1.0, -3.0)), round, back);
    p.rect_filled(Rect::from_min_max(at(-9.0, -5.0), at(9.0, 7.0)), round, back);
    if open {
        p.add(Shape::convex_polygon(vec![at(-6.0, -1.0), at(11.0, -1.0), at(8.0, 7.0), at(-9.0, 7.0)], color, Stroke::NONE));
    } else {
        p.rect_filled(Rect::from_min_max(at(-9.0, -2.5), at(9.0, 7.0)), round, color);
        p.rect_stroke(Rect::from_min_max(at(-9.0, -2.5), at(9.0, 7.0)), round, Stroke::new(0.5, color), StrokeKind::Inside);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn badges_follow_the_file_name() {
        assert_eq!(badge("build.gradle.kts").0, "G");
        assert_eq!(badge("Main.KT").0, "K");
        assert_eq!(badge("gradlew").0, "G");
        assert_eq!(badge("README.md").0, "i");
        assert_eq!(badge("a.json").0, "{}");
        assert_eq!(badge("noext").0, "");
    }
}
