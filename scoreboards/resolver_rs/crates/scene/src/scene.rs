use crate::header::HeaderBar;
use crate::row::{RowState, RowView};
use resolver_contest::{ProblemId, ResolverEvent, ScoreboardModel, TeamId, TeamRow};
use resolver_gfx::layout::{AnimationQueue, LayoutMetrics};
use resolver_gfx::particles::{ParticleBurst, ParticleSystem};
use resolver_gfx::theme::{DrawResources, Palette};
use resolver_gfx::viewport::Viewport;
use skia_safe::{Canvas, Size};
use std::time::Instant;

#[derive(Clone, Copy, Debug, Default)]
struct FocusState {
    team: Option<TeamId>,
    problem: Option<ProblemId>,
}

/// Top-level scoreboard scene composing viewport, animations, header, rows, and particles.
pub struct Scene {
    layout: LayoutMetrics,
    viewport: Viewport,
    animations: AnimationQueue,
    particles: ParticleSystem,
    resources: DrawResources,
    focus: FocusState,
    /// Lowest 0-based rank that has been finalised (ranks `>= finalised_from` are locked in).
    finalised_from: Option<usize>,
    num_problems: usize,
    num_teams: usize,
    last_frame: Instant,
}

impl Scene {
    pub fn new(screen: Size, model: &ScoreboardModel) -> Self {
        let num_problems = model.problems.len();
        let num_teams = model.rows.len();
        let layout = LayoutMetrics::compute(screen, num_problems, num_teams);
        let viewport = Viewport::new(&layout);

        Self {
            layout,
            viewport,
            animations: AnimationQueue::default(),
            particles: ParticleSystem::new(),
            resources: DrawResources::new(),
            focus: FocusState::default(),
            finalised_from: None,
            num_problems,
            num_teams,
            last_frame: Instant::now(),
        }
    }

    pub fn resize(&mut self, screen: Size) {
        if (self.layout.screen.width - screen.width).abs() < 0.5
            && (self.layout.screen.height - screen.height).abs() < 0.5
        {
            return;
        }
        self.layout = LayoutMetrics::compute(screen, self.num_problems, self.num_teams);
        self.viewport.clamp_to(&self.layout);
    }

    pub fn scroll_by(&mut self, delta_rows: f32) {
        self.viewport.scroll_by(delta_rows, &self.layout);
    }

    pub fn scroll_to_top(&mut self) {
        self.viewport.scroll_to_top(&self.layout);
    }

    pub fn scroll_to_bottom(&mut self) {
        self.viewport.scroll_to_bottom(&self.layout);
    }

    pub fn apply_events(
        &mut self,
        events: &[ResolverEvent],
        model: &ScoreboardModel,
        now: Instant,
    ) {
        // Process rank transitions first so displayed_rank() reflects the move before particles burst.
        for event in events {
            if let ResolverEvent::TeamRankChanged { rank_from, rank_to } = event {
                self.animations.push_move(*rank_from, *rank_to, now);
            }
        }

        for event in events {
            match event {
                ResolverEvent::FocusChanged { team, problem } => {
                    self.focus = FocusState {
                        team: *team,
                        problem: *problem,
                    };
                    if let Some(tid) = *team {
                        self.viewport.follow_rank(model.row(tid).rank, &self.layout);
                    }
                }
                ResolverEvent::ProblemScoreChanged {
                    team,
                    problem,
                    cell,
                } => {
                    if cell.solved {
                        let rank = model.row(*team).rank;
                        let disp = self.animations.displayed_rank(rank, now);
                        let row_y = self.viewport.row_top_y(disp, &self.layout);
                        let bounds = self.layout.cell_rect(row_y, problem.0);
                        self.particles.burst(ParticleBurst { bounds, count: 56 });
                    }
                }
                ResolverEvent::TeamRankFinalised { rank } => {
                    self.finalised_from = Some(match self.finalised_from {
                        Some(cur) => cur.min(*rank),
                        None => *rank,
                    });
                }
                ResolverEvent::TeamRankUnfinalised { rank } => {
                    self.finalised_from = if *rank + 1 < self.num_teams {
                        Some(*rank + 1)
                    } else {
                        None
                    };
                }
                ResolverEvent::TeamRankChanged { .. } => {}
            }
        }
    }

    pub fn is_animating(&self, now: Instant) -> bool {
        self.animations.is_active(now)
            || self.particles.is_active()
            || self.viewport.is_moving()
    }

    pub fn render(&mut self, canvas: &Canvas, model: &ScoreboardModel, now: Instant) {
        let dt = now
            .saturating_duration_since(self.last_frame)
            .as_secs_f32()
            .clamp(0.0, 0.05);
        self.last_frame = now;

        self.animations.prune(now);
        self.particles.update(dt);
        if let Some(tid) = self.focus.team {
            self.viewport
                .track_if_auto(model.row(tid).rank, &self.layout);
        }
        self.viewport.update(dt);

        canvas.clear(Palette::BACKGROUND);

        canvas.save();
        canvas.clip_rect(self.layout.body_rect, None, false);
        self.draw_rows(canvas, model, now);
        self.particles.draw(canvas);
        canvas.restore();

        HeaderBar::draw(canvas, model, &self.layout, &mut self.resources);
    }

    fn draw_rows(&mut self, canvas: &Canvas, model: &ScoreboardModel, now: Instant) {
        let mut focused_idx = None;
        for (idx, row) in model.rows.iter().enumerate() {
            if self.focus.team == Some(row.id) {
                focused_idx = Some(idx);
                continue;
            }
            self.draw_row_if_visible(canvas, row, false, now);
        }
        if let Some(idx) = focused_idx {
            self.draw_row_if_visible(canvas, &model.rows[idx], true, now);
        }
    }

    fn draw_row_if_visible(
        &mut self,
        canvas: &Canvas,
        row: &TeamRow,
        focused: bool,
        now: Instant,
    ) {
        let disp = self.animations.displayed_rank(row.rank, now);
        let row_y = self.viewport.row_top_y(disp, &self.layout);
        if !self.viewport.is_row_visible(row_y, &self.layout) {
            return;
        }
        let state = RowState {
            focused,
            focused_problem: focused.then_some(self.focus.problem).flatten(),
            finalised: self.finalised_from.is_some_and(|from| row.rank >= from),
        };
        RowView::draw(canvas, row, row_y, state, &self.layout, &mut self.resources);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use resolver_contest::{load_contest, Resolution, ResolverController};
    use skia_safe::{surfaces, ColorType, ImageInfo};
    use std::path::PathBuf;

    fn snapshot_pixels(surface: &mut skia_safe::Surface) -> Vec<u8> {
        let info = ImageInfo::new(
            (surface.width(), surface.height()),
            ColorType::RGBA8888,
            skia_safe::AlphaType::Premul,
            None,
        );
        let mut buf = vec![0u8; (surface.width() * surface.height() * 4) as usize];
        assert!(surface.read_pixels(&info, &mut buf, (surface.width() * 4) as usize, (0, 0)));
        buf
    }

    #[test]
    fn renders_nwerc_2018_scene_and_updates_pixels() {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../../../javatests/resources/contests/nwerc2018.pb");
        let contest = load_contest(&path).unwrap();
        let mut controller = ResolverController::new(contest, None, false);
        let mut scene = Scene::new(Size::new(1280.0, 720.0), controller.model());

        let now = Instant::now();
        let mut surface = surfaces::raster_n32_premul((1280, 720)).expect("skia raster surface");

        scene.render(surface.canvas(), controller.model(), now);
        let before = snapshot_pixels(&mut surface);
        assert!(before.as_chunks::<4>().0.iter().any(|px| px != &before[0..4]));

        for _ in 0..80 {
            let (res, events) = controller.advance();
            scene.apply_events(&events, controller.model(), now);
            if res == Resolution::SolvedProblem {
                break;
            }
        }

        scene.render(surface.canvas(), controller.model(), now);
        let after = snapshot_pixels(&mut surface);
        assert_ne!(before, after, "advancing resolution should update rendered frame");
    }
}
