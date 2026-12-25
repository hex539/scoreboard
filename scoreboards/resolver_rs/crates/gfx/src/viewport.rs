use crate::layout::LayoutMetrics;

const SCROLL_EPSILON: f32 = 0.002;
const SCROLL_RATE: f32 = 9.0;

/// Owns vertical scoreboard scroll state, smooth camera tracking, and row visibility checks.
pub struct Viewport {
    scroll_rank: f32,
    target_rank: f32,
    manual: bool,
}

impl Viewport {
    pub fn new(layout: &LayoutMetrics) -> Self {
        let initial = layout.scroll_bounds.max_rank;
        Self {
            scroll_rank: initial,
            target_rank: initial,
            manual: false,
        }
    }

    pub fn clamp_to(&mut self, layout: &LayoutMetrics) {
        self.scroll_rank = layout.scroll_bounds.clamp(self.scroll_rank);
        self.target_rank = layout.scroll_bounds.clamp(self.target_rank);
    }

    pub fn follow_rank(&mut self, rank: usize, layout: &LayoutMetrics) {
        self.manual = false;
        self.target_rank = layout.scroll_bounds.clamp(rank as f32);
    }

    pub fn track_if_auto(&mut self, rank: usize, layout: &LayoutMetrics) {
        if !self.manual {
            self.target_rank = layout.scroll_bounds.clamp(rank as f32);
        }
    }

    pub fn scroll_by(&mut self, delta_rows: f32, layout: &LayoutMetrics) {
        self.manual = true;
        self.target_rank = layout.scroll_bounds.clamp(self.target_rank + delta_rows);
    }

    pub fn scroll_to_top(&mut self, layout: &LayoutMetrics) {
        self.manual = true;
        self.target_rank = layout.scroll_bounds.min_rank;
    }

    pub fn scroll_to_bottom(&mut self, layout: &LayoutMetrics) {
        self.manual = true;
        self.target_rank = layout.scroll_bounds.max_rank;
    }

    pub fn update(&mut self, dt: f32) {
        let diff = self.target_rank - self.scroll_rank;
        if diff.abs() <= SCROLL_EPSILON {
            self.scroll_rank = self.target_rank;
        } else {
            self.scroll_rank += diff * (1.0 - (-SCROLL_RATE * dt).exp());
        }
    }

    pub fn is_moving(&self) -> bool {
        (self.scroll_rank - self.target_rank).abs() > SCROLL_EPSILON
    }

    pub fn row_top_y(&self, displayed_rank: f32, layout: &LayoutMetrics) -> f32 {
        layout.scroll_origin_y + (displayed_rank - self.scroll_rank) * layout.row_stride
    }

    pub fn is_row_visible(&self, row_y: f32, layout: &LayoutMetrics) -> bool {
        row_y + layout.row_height >= layout.body_rect.top && row_y <= layout.body_rect.bottom
    }
}
