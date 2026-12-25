use rand::Rng;
use skia_safe::vertices::{Builder, BuilderFlags, VertexMode};
use skia_safe::{BlendMode, Canvas, Color, Paint, Point, Rect, Vector};

const GRAVITY: Vector = Vector::new(0.0, 420.0);
const LAUNCH_LIFT: Vector = Vector::new(0.0, -110.0);
const DRAG: f32 = 0.985;

#[derive(Clone, Copy, Debug)]
pub struct ParticleBurst {
    pub bounds: Rect,
    pub count: usize,
}

#[derive(Clone, Copy, Debug)]
struct Rgb {
    r: u8,
    g: u8,
    b: u8,
}

struct Particle {
    pos: Point,
    vel: Vector,
    size: f32,
    life: f32,
    max_life: f32,
    rgb: Rgb,
}

/// GPU-batched particle emitter rendered in a single `draw_vertices` call.
pub struct ParticleSystem {
    particles: Vec<Particle>,
    paint: Paint,
}

impl ParticleSystem {
    pub fn new() -> Self {
        let mut paint = Paint::default();
        paint.set_anti_alias(false);
        Self {
            particles: Vec::new(),
            paint,
        }
    }

    pub fn burst(&mut self, burst: ParticleBurst) {
        let mut rng = rand::thread_rng();
        let center = burst.bounds.center();
        let half = Vector::new(burst.bounds.width() * 0.45, burst.bounds.height() * 0.45);
        self.particles.reserve(burst.count);
        for _ in 0..burst.count {
            let angle = rng.gen_range(0.0..std::f32::consts::TAU);
            let speed = rng.gen_range(60.0..340.0);
            let max_life = rng.gen_range(0.55..1.25);
            let rgb = match rng.gen_range(0..4) {
                0 => Rgb { r: 90, g: 235, b: 115 },
                1 => Rgb { r: 255, g: 225, b: 80 },
                2 => Rgb { r: 120, g: 210, b: 255 },
                _ => Rgb { r: 255, g: 255, b: 255 },
            };
            let jitter = Vector::new(
                rng.gen_range(-half.x..half.x),
                rng.gen_range(-half.y..half.y),
            );
            let vel = Vector::new(angle.cos() * speed, angle.sin() * speed) + LAUNCH_LIFT;
            self.particles.push(Particle {
                pos: center + jitter,
                vel,
                size: rng.gen_range(2.5..5.5),
                life: max_life,
                max_life,
                rgb,
            });
        }
    }

    pub fn update(&mut self, dt: f32) {
        let drag = DRAG.powf(dt * 60.0);
        let gravity_step = GRAVITY * dt;
        self.particles.retain_mut(|p| {
            p.life -= dt;
            if p.life <= 0.0 {
                return false;
            }
            p.vel = (p.vel + gravity_step) * drag;
            p.pos += p.vel * dt;
            true
        });
    }

    pub fn is_active(&self) -> bool {
        !self.particles.is_empty()
    }

    pub fn draw(&self, canvas: &Canvas) {
        if self.particles.is_empty() {
            return;
        }
        let mut builder = Builder::new(
            VertexMode::Triangles,
            self.particles.len() * 6,
            0,
            BuilderFlags::HAS_COLORS,
        );

        let positions = builder.positions();
        for (i, p) in self.particles.iter().enumerate() {
            let half = p.size * 0.5;
            let rect = Rect::from_ltrb(
                p.pos.x - half,
                p.pos.y - half,
                p.pos.x + half,
                p.pos.y + half,
            );
            let base = i * 6;
            positions[base] = Point::new(rect.left, rect.top);
            positions[base + 1] = Point::new(rect.right, rect.top);
            positions[base + 2] = Point::new(rect.right, rect.bottom);
            positions[base + 3] = Point::new(rect.left, rect.top);
            positions[base + 4] = Point::new(rect.right, rect.bottom);
            positions[base + 5] = Point::new(rect.left, rect.bottom);
        }

        if let Some(colors) = builder.colors() {
            for (i, p) in self.particles.iter().enumerate() {
                let alpha = ((p.life / p.max_life).clamp(0.0, 1.0) * 255.0) as u8;
                let color = Color::from_argb(alpha, p.rgb.r, p.rgb.g, p.rgb.b);
                colors[i * 6..(i + 1) * 6].fill(color);
            }
        }

        let vertices = builder.detach();
        canvas.draw_vertices(&vertices, BlendMode::SrcOver, &self.paint);
    }
}

impl Default for ParticleSystem {
    fn default() -> Self {
        Self::new()
    }
}
