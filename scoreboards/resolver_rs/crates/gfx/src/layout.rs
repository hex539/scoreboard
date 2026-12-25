use skia_safe::{Point, Rect, Size};
use std::collections::VecDeque;
use std::f32::consts::PI;
use std::time::{Duration, Instant};

const ANIM_DURATION: Duration = Duration::from_millis(600);
const RANK_COL_FACTOR: f32 = 1.65;
const SCORE_COL_FACTOR: f32 = 2.05;
const LABEL_PADDING_FACTOR: f32 = 0.25;
const ROW_PADDING_FACTOR: f32 = 0.16;

#[derive(Clone, Debug)]
pub struct ScrollBounds {
    pub min_rank: f32,
    pub max_rank: f32,
}

impl ScrollBounds {
    pub fn clamp(&self, rank: f32) -> f32 {
        rank.clamp(self.min_rank, self.max_rank)
    }
}

#[derive(Clone, Debug)]
pub struct LayoutMetrics {
    pub screen: Size,
    pub header_rect: Rect,
    pub body_rect: Rect,
    pub cell_size: Size,
    pub cell_margin: f32,
    pub rank_right_x: f32,
    pub label_left_x: f32,
    pub label_right_x: f32,
    pub score_right_x: f32,
    pub cells_left_x: f32,
    pub row_height: f32,
    pub row_stride: f32,
    pub scroll_origin_y: f32,
    pub scroll_bounds: ScrollBounds,
}

impl LayoutMetrics {
    pub fn compute(screen: Size, num_problems: usize, num_teams: usize) -> Self {
        let screen = Size::new(screen.width.max(1.0), screen.height.max(1.0));
        let max_cols = num_problems.max(1) as f32;

        let cell_w = (screen.width * 0.56 / max_cols).clamp(32.0, 72.0);
        let cell_size = Size::new(cell_w, cell_w * 0.72);
        let cell_margin = (cell_w * 0.12).max(2.0);

        let cells_total_w = max_cols * cell_size.width + (max_cols - 1.0) * cell_margin;
        let right_margin = cell_size.width * 0.35;
        let cells_left_x = screen.width - right_margin - cells_total_w;

        let rank_right_x = cell_size.width * RANK_COL_FACTOR;
        let label_left_x = rank_right_x + cell_size.width * LABEL_PADDING_FACTOR;
        let score_right_x = cells_left_x - cell_size.width * 0.35;
        let label_right_x =
            (score_right_x - cell_size.width * SCORE_COL_FACTOR).max(label_left_x + 40.0);

        let row_height = cell_size.height + cell_size.width * ROW_PADDING_FACTOR;
        let row_stride = row_height + cell_margin * 0.75;
        let header_h = (row_height * 0.92).clamp(34.0, 56.0);

        let header_rect = Rect::from_xywh(0.0, 0.0, screen.width, header_h);
        let body_rect = Rect::from_ltrb(0.0, header_h, screen.width, screen.height);

        let body_h = body_rect.height().max(row_stride);
        let scroll_origin_y = header_h + body_h * 0.5 - row_height * 0.5;

        let visible_rows = (body_h / row_stride).max(1.0);
        let half_visible = (visible_rows - 1.0) * 0.5;
        let max_rank = (num_teams.saturating_sub(1)) as f32;
        let min_rank = half_visible.min(max_rank);
        let max_rank = (max_rank - half_visible).max(min_rank);

        Self {
            screen,
            header_rect,
            body_rect,
            cell_size,
            cell_margin,
            rank_right_x,
            label_left_x,
            label_right_x,
            score_right_x,
            cells_left_x,
            row_height,
            row_stride,
            scroll_origin_y,
            scroll_bounds: ScrollBounds { min_rank, max_rank },
        }
    }

    pub fn row_rect(&self, row_y: f32) -> Rect {
        Rect::from_xywh(0.0, row_y, self.screen.width, self.row_height)
    }

    pub fn rank_rect(&self, row_y: f32) -> Rect {
        Rect::from_ltrb(8.0, row_y, self.rank_right_x, row_y + self.row_height)
    }

    pub fn label_rect(&self, row_y: f32) -> Rect {
        Rect::from_ltrb(
            self.label_left_x,
            row_y,
            self.label_right_x,
            row_y + self.row_height,
        )
    }

    pub fn team_rect(&self, row_y: f32) -> Rect {
        Rect::from_ltrb(
            self.label_left_x,
            row_y + 2.0,
            self.label_right_x,
            row_y + self.row_height * 0.58,
        )
    }

    pub fn org_rect(&self, row_y: f32) -> Rect {
        Rect::from_ltrb(
            self.label_left_x,
            row_y + self.row_height * 0.55,
            self.label_right_x,
            row_y + self.row_height,
        )
    }

    pub fn score_rect(&self, row_y: f32) -> Rect {
        Rect::from_ltrb(
            self.label_right_x + 4.0,
            row_y,
            self.score_right_x,
            row_y + self.row_height,
        )
    }

    pub fn header_title_rect(&self) -> Rect {
        Rect::from_ltrb(
            self.label_left_x,
            self.header_rect.top,
            self.label_right_x,
            self.header_rect.bottom,
        )
    }

    pub fn cell_rect(&self, row_y: f32, problem_idx: usize) -> Rect {
        let origin = Point::new(
            self.cells_left_x + (problem_idx as f32) * (self.cell_size.width + self.cell_margin),
            row_y + (self.row_height - self.cell_size.height) * 0.5,
        );
        Rect::from_point_and_size(origin, self.cell_size)
    }

    pub fn header_cell_rect(&self, problem_idx: usize) -> Rect {
        let x =
            self.cells_left_x + (problem_idx as f32) * (self.cell_size.width + self.cell_margin);
        let h = (self.header_rect.height() - 10.0).max(16.0);
        Rect::from_point_and_size(Point::new(x, 5.0), Size::new(self.cell_size.width, h))
    }

    pub fn title_text_size(&self) -> f32 {
        self.header_rect.height() * 0.44
    }

    pub fn rank_text_size(&self) -> f32 {
        self.row_height * 0.50
    }

    pub fn team_text_size(&self) -> f32 {
        self.row_height * 0.42
    }

    pub fn org_text_size(&self) -> f32 {
        self.row_height * 0.28
    }

    pub fn cell_text_size(&self) -> f32 {
        self.cell_size.height * 0.46
    }
}

#[derive(Clone, Debug)]
struct RankAnimation {
    rank_from: usize,
    rank_to: usize,
    start: Instant,
    duration: Duration,
}

impl RankAnimation {
    fn progress(&self, now: Instant) -> f32 {
        let elapsed = now.saturating_duration_since(self.start).as_secs_f32();
        let total = self.duration.as_secs_f32().max(1e-6);
        (elapsed / total).clamp(0.0, 1.0)
    }

    fn is_done(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.start) >= self.duration
    }
}

/// Cosine ease-in-out in [0, 1].
pub fn slerp(t: f32) -> f32 {
    0.5 - 0.5 * (t.clamp(0.0, 1.0) * PI).cos()
}

#[derive(Default)]
pub struct AnimationQueue {
    items: VecDeque<RankAnimation>,
}

impl AnimationQueue {
    /// Records a rank transition using 0-based ranks.
    pub fn push_move(&mut self, rank_from: usize, rank_to: usize, start: Instant) {
        if rank_from != rank_to {
            self.items.push_back(RankAnimation {
                rank_from,
                rank_to,
                start,
                duration: ANIM_DURATION,
            });
        }
    }

    pub fn prune(&mut self, now: Instant) {
        while self.items.front().is_some_and(|a| a.is_done(now)) {
            self.items.pop_front();
        }
    }

    pub fn is_active(&self, now: Instant) -> bool {
        self.items.iter().any(|a| !a.is_done(now))
    }

    /// Computes the interpolated 0-based visual rank for a team currently at 0-based `current_rank`.
    pub fn displayed_rank(&self, current_rank: usize, now: Instant) -> f32 {
        let mut rank = current_rank as f32;
        for anim in self.items.iter().rev() {
            let p = slerp(anim.progress(now));
            let from = anim.rank_from as f32;
            let to = anim.rank_to as f32;

            if (rank - to).abs() < 0.5 {
                rank = from + (to - from) * p;
            } else if from > to && rank > to && rank <= from {
                rank -= 1.0 - p;
            } else if from < to && rank >= from && rank < to {
                rank += 1.0 - p;
            }
        }
        rank
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_columns_do_not_overlap() {
        let m = LayoutMetrics::compute(Size::new(1280.0, 720.0), 12, 122);
        assert!(m.header_rect.height() > 0.0);
        assert!(m.rank_right_x < m.label_left_x);
        assert!(m.label_left_x < m.label_right_x);
        assert!(m.label_right_x < m.score_right_x);
        assert!(m.score_right_x < m.cells_left_x);
        assert!(m.scroll_bounds.min_rank <= m.scroll_bounds.max_rank);
    }

    #[test]
    fn rank_animation_interpolates_and_prunes() {
        let t0 = Instant::now();
        let mut q = AnimationQueue::default();
        q.push_move(9, 3, t0);

        assert!((q.displayed_rank(3, t0) - 9.0).abs() < 1e-4);
        assert!((q.displayed_rank(4, t0) - 3.0).abs() < 1e-4);

        let mid = t0 + ANIM_DURATION / 2;
        assert!((q.displayed_rank(3, mid) - 6.0).abs() < 1e-3);

        let end = t0 + ANIM_DURATION;
        assert!((q.displayed_rank(3, end) - 3.0).abs() < 1e-4);
        q.prune(end);
        assert!(!q.is_active(end));
    }
}
