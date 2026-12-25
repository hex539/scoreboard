use resolver_contest::ScoreboardModel;
use resolver_gfx::layout::LayoutMetrics;
use resolver_gfx::theme::{parse_hex_color, DrawResources, Palette, TextSpec};
use skia_safe::textlayout::TextAlign;
use skia_safe::{Canvas, RRect, Rect};

const CELL_RADIUS: f32 = 4.0;

pub struct HeaderBar;

impl HeaderBar {
    pub fn draw(
        canvas: &Canvas,
        model: &ScoreboardModel,
        layout: &LayoutMetrics,
        res: &mut DrawResources,
    ) {
        let header = layout.header_rect;
        res.fill_rect(canvas, header, Palette::HEADER_BG);

        let border = Rect::from_ltrb(header.left, header.bottom - 1.0, header.right, header.bottom);
        res.fill_rect(canvas, border, Palette::HEADER_BORDER);

        res.text.draw_in_rect(
            canvas,
            &model.title,
            layout.header_title_rect(),
            TextSpec {
                size: layout.title_text_size(),
                color: Palette::TEXT_PRIMARY,
                align: TextAlign::Left,
                ellipsis: true,
            },
        );

        for (pi, prob) in model.problems.iter().enumerate() {
            let rect = layout.header_cell_rect(pi);
            let rrect = RRect::new_rect_xy(rect, CELL_RADIUS, CELL_RADIUS);
            res.fill_paint.set_color4f(Palette::HEADER_CELL_BG, None);
            canvas.draw_rrect(rrect, &res.fill_paint);

            if let Some(accent) = parse_hex_color(&prob.rgb) {
                let bar = Rect::from_ltrb(
                    rect.left + 2.0,
                    rect.bottom - 3.0,
                    rect.right - 2.0,
                    rect.bottom,
                );
                res.fill_rect(canvas, bar, accent);
            }

            let label = if prob.label.is_empty() {
                &prob.id
            } else {
                &prob.label
            };
            let label_rect = Rect::from_ltrb(rect.left, rect.top, rect.right, rect.bottom - 2.0);
            res.text.draw_in_rect(
                canvas,
                label,
                label_rect,
                TextSpec {
                    size: layout.cell_text_size(),
                    color: Palette::TEXT_PRIMARY,
                    align: TextAlign::Center,
                    ellipsis: false,
                },
            );
        }
    }
}
