use resolver_contest::{ProblemCell, ProblemId, TeamRow};
use resolver_gfx::layout::LayoutMetrics;
use resolver_gfx::theme::{DrawResources, Palette, TextSpec};
use skia_safe::textlayout::TextAlign;
use skia_safe::{Canvas, Color, Color4f, RRect, Rect};
use std::fmt::Write;

const CELL_RADIUS: f32 = 4.0;

#[derive(Clone, Copy, Debug)]
pub struct RowState {
    pub focused: bool,
    pub focused_problem: Option<ProblemId>,
    pub finalised: bool,
}

#[derive(Clone, Copy, Debug)]
struct CellStyle {
    bg: Color4f,
    fg: Color,
    is_blank: bool,
}

pub struct RowView;

impl RowView {
    pub fn draw(
        canvas: &Canvas,
        row: &TeamRow,
        row_y: f32,
        state: RowState,
        layout: &LayoutMetrics,
        res: &mut DrawResources,
    ) {
        let bg = if state.focused {
            Palette::ROW_FOCUSED
        } else if row.rank.is_multiple_of(2) {
            Palette::ROW_EVEN
        } else {
            Palette::ROW_ODD
        };
        let bounds = layout.row_rect(row_y);
        res.fill_rect(canvas, bounds, bg);

        if state.focused {
            let accent = Rect::from_xywh(bounds.left, bounds.top, 6.0, bounds.height());
            res.fill_rect(canvas, accent, Palette::ROW_FOCUSED_EDGE);
        } else if state.finalised {
            let accent = Rect::from_xywh(bounds.left, bounds.top, 4.0, bounds.height());
            res.fill_rect(canvas, accent, Palette::ROW_FINALISED_EDGE);
        }

        res.scratch.clear();
        let _ = write!(&mut res.scratch, "{}", row.rank + 1);
        res.text.draw_in_rect(
            canvas,
            &res.scratch,
            layout.rank_rect(row_y),
            TextSpec {
                size: layout.rank_text_size(),
                color: Palette::TEXT_PRIMARY,
                align: TextAlign::Right,
                ellipsis: false,
            },
        );

        if row.org_name.is_empty() {
            res.text.draw_in_rect(
                canvas,
                &row.team_name,
                layout.label_rect(row_y),
                TextSpec {
                    size: layout.team_text_size(),
                    color: Palette::TEXT_PRIMARY,
                    align: TextAlign::Left,
                    ellipsis: true,
                },
            );
        } else {
            res.text.draw_in_rect(
                canvas,
                &row.team_name,
                layout.team_rect(row_y),
                TextSpec {
                    size: layout.team_text_size(),
                    color: Palette::TEXT_PRIMARY,
                    align: TextAlign::Left,
                    ellipsis: true,
                },
            );
            res.text.draw_in_rect(
                canvas,
                &row.org_name,
                layout.org_rect(row_y),
                TextSpec {
                    size: layout.org_text_size(),
                    color: Palette::TEXT_SECONDARY,
                    align: TextAlign::Left,
                    ellipsis: true,
                },
            );
        }

        res.scratch.clear();
        let _ = write!(&mut res.scratch, "{}  {}", row.num_solved, row.total_time_mins);
        res.text.draw_in_rect(
            canvas,
            &res.scratch,
            layout.score_rect(row_y),
            TextSpec {
                size: layout.rank_text_size(),
                color: Palette::TEXT_PRIMARY,
                align: TextAlign::Right,
                ellipsis: false,
            },
        );

        for (pi, cell) in row.problems.iter().enumerate() {
            let cell_focused = state.focused && state.focused_problem == Some(ProblemId(pi));
            let cell_rect = layout.cell_rect(row_y, pi);
            CellView::draw(canvas, cell, cell_rect, cell_focused, layout, res);
        }
    }
}

pub struct CellView;

impl CellView {
    pub fn draw(
        canvas: &Canvas,
        cell: &ProblemCell,
        rect: Rect,
        is_focused: bool,
        layout: &LayoutMetrics,
        res: &mut DrawResources,
    ) {
        let rrect = RRect::new_rect_xy(rect, CELL_RADIUS, CELL_RADIUS);
        res.scratch.clear();
        let style = format_cell(cell, is_focused, &mut res.scratch);

        res.fill_paint.set_color4f(style.bg, None);
        canvas.draw_rrect(rrect, &res.fill_paint);

        if style.is_blank {
            let bevel = Rect::from_xywh(rect.left + 2.0, rect.top + 1.0, rect.width() - 4.0, 1.5);
            res.fill_rect(canvas, bevel, Palette::CELL_BLANK_HIGHLIGHT);
        }

        if is_focused {
            res.stroke_paint
                .set_color4f(Palette::CELL_FOCUSED_BORDER, None);
            canvas.draw_rrect(rrect, &res.stroke_paint);
        }

        if !res.scratch.is_empty() {
            res.text.draw_in_rect(
                canvas,
                &res.scratch,
                rect,
                TextSpec {
                    size: layout.cell_text_size(),
                    color: style.fg,
                    align: TextAlign::Center,
                    ellipsis: false,
                },
            );
        }
    }
}

fn format_cell(cell: &ProblemCell, is_focused: bool, out: &mut String) -> CellStyle {
    if cell.solved {
        if cell.num_judged > 1 {
            let _ = write!(out, "✔{}", cell.num_judged);
        } else {
            out.push('✔');
        }
        CellStyle {
            bg: Palette::CELL_SOLVED,
            fg: Palette::TEXT_CELL,
            is_blank: false,
        }
    } else if cell.num_pending > 0 {
        let total = cell.num_judged + cell.num_pending;
        let _ = write!(out, "?{total}");
        if is_focused {
            CellStyle {
                bg: Palette::CELL_JUDGING,
                fg: Palette::TEXT_CELL_DARK,
                is_blank: false,
            }
        } else {
            CellStyle {
                bg: Palette::CELL_PENDING,
                fg: Palette::TEXT_CELL,
                is_blank: false,
            }
        }
    } else if cell.num_judged > 0 {
        let _ = write!(out, "✗{}", cell.num_judged);
        CellStyle {
            bg: Palette::CELL_WRONG,
            fg: Palette::TEXT_CELL,
            is_blank: false,
        }
    } else {
        CellStyle {
            bg: Palette::CELL_BLANK,
            fg: Palette::TEXT_CELL,
            is_blank: true,
        }
    }
}
