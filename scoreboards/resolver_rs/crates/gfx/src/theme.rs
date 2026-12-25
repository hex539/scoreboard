use skia_safe::textlayout::{
    FontCollection, ParagraphBuilder, ParagraphStyle, TextAlign, TextStyle, TypefaceFontProvider,
};
use skia_safe::{paint::Style, Canvas, Color, Color4f, FontMgr, Paint, Rect};
use std::path::PathBuf;

pub struct Palette;

impl Palette {
    pub const BACKGROUND: Color4f = Color4f::new(0.08, 0.09, 0.11, 1.0);
    pub const HEADER_BG: Color4f = Color4f::new(0.06, 0.07, 0.09, 1.0);
    pub const HEADER_BORDER: Color4f = Color4f::new(0.20, 0.23, 0.29, 1.0);
    pub const HEADER_CELL_BG: Color4f = Color4f::new(0.15, 0.17, 0.21, 1.0);

    pub const ROW_EVEN: Color4f = Color4f::new(0.11, 0.12, 0.15, 1.0);
    pub const ROW_ODD: Color4f = Color4f::new(0.14, 0.15, 0.18, 1.0);
    pub const ROW_FOCUSED: Color4f = Color4f::new(0.14, 0.30, 0.56, 1.0);
    pub const ROW_FOCUSED_EDGE: Color4f = Color4f::new(0.26, 0.52, 0.88, 1.0);
    pub const ROW_FINALISED_EDGE: Color4f = Color4f::new(0.18, 0.56, 0.34, 0.85);

    pub const CELL_BLANK: Color4f = Color4f::new(0.20, 0.21, 0.25, 1.0);
    pub const CELL_BLANK_HIGHLIGHT: Color4f = Color4f::new(0.26, 0.28, 0.33, 1.0);
    pub const CELL_SOLVED: Color4f = Color4f::new(0.17, 0.62, 0.28, 1.0);
    pub const CELL_WRONG: Color4f = Color4f::new(0.70, 0.20, 0.20, 1.0);
    pub const CELL_PENDING: Color4f = Color4f::new(0.78, 0.58, 0.12, 1.0);
    pub const CELL_JUDGING: Color4f = Color4f::new(0.95, 0.78, 0.18, 1.0);
    pub const CELL_FOCUSED_BORDER: Color4f = Color4f::new(1.0, 1.0, 1.0, 0.92);

    pub const TEXT_PRIMARY: Color = Color::from_rgb(242, 245, 250);
    pub const TEXT_SECONDARY: Color = Color::from_rgb(173, 184, 199);
    pub const TEXT_CELL: Color = Color::from_rgb(250, 250, 252);
    pub const TEXT_CELL_DARK: Color = Color::from_rgb(26, 26, 31);
}

#[derive(Clone, Copy, Debug)]
pub struct TextSpec {
    pub size: f32,
    pub color: Color,
    pub align: TextAlign,
    pub ellipsis: bool,
}

/// Parses a CSS hex colour (`#rrggbb` or `rrggbb`) into a Skia `Color4f`.
pub fn parse_hex_color(rgb: &str) -> Option<Color4f> {
    let hex = rgb.trim().strip_prefix('#').unwrap_or(rgb.trim());
    if hex.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some(Color4f::new(
        f32::from(r) / 255.0,
        f32::from(g) / 255.0,
        f32::from(b) / 255.0,
        1.0,
    ))
}

/// Reusable Skia drawing resources shared across UI components.
pub struct DrawResources {
    pub text: TextRenderer,
    pub fill_paint: Paint,
    pub stroke_paint: Paint,
    pub scratch: String,
}

impl DrawResources {
    pub fn new() -> Self {
        let mut fill_paint = Paint::default();
        fill_paint.set_anti_alias(true);

        let mut stroke_paint = Paint::default();
        stroke_paint.set_anti_alias(true);
        stroke_paint.set_style(Style::Stroke);
        stroke_paint.set_stroke_width(2.0);

        Self {
            text: TextRenderer::new(),
            fill_paint,
            stroke_paint,
            scratch: String::with_capacity(32),
        }
    }

    pub fn fill_rect(&mut self, canvas: &Canvas, rect: Rect, color: Color4f) {
        self.fill_paint.set_color4f(color, None);
        canvas.draw_rect(rect, &self.fill_paint);
    }
}

impl Default for DrawResources {
    fn default() -> Self {
        Self::new()
    }
}

/// HarfBuzz-backed text shaper using Skia `Paragraph` + system/optional repo fonts.
pub struct TextRenderer {
    font_collection: FontCollection,
    families: Vec<String>,
}

impl TextRenderer {
    pub fn new() -> Self {
        let mgr = FontMgr::new();
        let mut font_collection = FontCollection::new();
        let mut families = Vec::new();

        // Optionally register repo fonts at runtime if present (without embedding 38 MB in binary).
        let mut provider = TypefaceFontProvider::new();
        let mut loaded_any = false;
        let font_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../../resolver/src/resources/fonts");
        for filename in [
            "NotoSansDisplay-Regular.ttf",
            "NotoSansSymbols-Regular.ttf",
            "Symbola.ttf",
        ] {
            if let Ok(bytes) = std::fs::read(font_dir.join(filename)) {
                if let Some(tf) = mgr.new_from_data(&bytes, None) {
                    let family = tf.family_name();
                    if !families.contains(&family) {
                        families.push(family);
                    }
                    provider.register_typeface(tf, None);
                    loaded_any = true;
                }
            }
        }

        if loaded_any {
            font_collection.set_asset_font_manager(Some(provider.into()));
        }
        font_collection.set_default_font_manager(Some(mgr), None);
        for fallback in ["Noto Sans", "DejaVu Sans", "Liberation Sans", "sans-serif"] {
            if !families.iter().any(|f| f == fallback) {
                families.push(fallback.to_string());
            }
        }

        Self {
            font_collection,
            families,
        }
    }

    /// Draws a single line of shaped text, vertically centered inside `bounds`.
    pub fn draw_in_rect(&self, canvas: &Canvas, text: &str, bounds: Rect, spec: TextSpec) {
        if text.is_empty() || bounds.width() <= 1.0 {
            return;
        }
        let mut pstyle = ParagraphStyle::new();
        pstyle.set_text_align(spec.align);
        pstyle.set_max_lines(1);
        if spec.ellipsis {
            pstyle.set_ellipsis("…");
        }

        let mut tstyle = TextStyle::new();
        tstyle.set_color(spec.color);
        tstyle.set_font_size(spec.size);
        tstyle.set_font_families(&self.families);

        let mut builder = ParagraphBuilder::new(&pstyle, &self.font_collection);
        builder.push_style(&tstyle);
        builder.add_text(text);
        let mut paragraph = builder.build();
        paragraph.layout(bounds.width());

        let top = bounds.top + (bounds.height() - paragraph.height()) * 0.5;
        paragraph.paint(canvas, (bounds.left, top));
    }
}

impl Default for TextRenderer {
    fn default() -> Self {
        Self::new()
    }
}
