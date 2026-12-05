#![cfg(any(target_arch = "wasm32", test))]

use orb_rs::{
    World,
    game::{Canvas, Keyboard, Scene},
};

const WIDTH: f64 = 640.;
const HEIGHT: f64 = 480.;
const CEILING: f64 = 50.;
const PADDLE_Y: f64 = 438.;
const PADDLE_HALF: f64 = 42.;
const RADIUS: f64 = 6.;
const INK: &str = "#101c25";
const PAPER: &str = "#fff4d8";
const ROWS: [&str; 5] = ["#ff795b", "#ffad68", "#e7d57a", "#97cfad", "#73b9bb"];

struct Brick {
    x: f64,
    y: f64,
    color: &'static str,
}
const BRICK_W: f64 = 62.;
const BRICK_H: f64 = 18.;

#[derive(Default, Debug, PartialEq)]
enum Phase {
    #[default]
    Ready,
    Playing,
    Won,
    Lost,
}

#[derive(Default)]
struct Breakout {
    paddle: f64,
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    score: u32,
    lives: u8,
    phase: Phase,
}

impl Breakout {
    fn dock(&mut self) {
        self.x = self.paddle;
        self.y = PADDLE_Y - RADIUS;
        self.phase = Phase::Ready;
    }

    fn advance(&mut self, world: &mut World, dt: f64) {
        let old_x = self.x;
        let old_y = self.y;
        self.x += self.vx * dt;
        self.y += self.vy * dt;
        if self.x < RADIUS || self.x > WIDTH - RADIUS {
            self.vx = -self.vx;
            self.x = self.x.clamp(RADIUS, WIDTH - RADIUS);
        }
        if self.y < CEILING + RADIUS {
            self.y = CEILING + RADIUS;
            self.vy = self.vy.abs();
        }
        if self.vy > 0.
            && old_y + RADIUS <= PADDLE_Y
            && self.y + RADIUS >= PADDLE_Y
            && (self.x - self.paddle).abs() <= PADDLE_HALF + RADIUS
        {
            let offset = ((self.x - self.paddle) / PADDLE_HALF).clamp(-1., 1.);
            let angle = offset * 1.05;
            self.vx = 290. * angle.sin();
            self.vy = -290. * angle.cos();
            self.y = PADDLE_Y - RADIUS;
        }
        let hit = world.query1::<Brick>().find_map(|(id, b)| {
            let dx = self.x - self.x.clamp(b.x, b.x + BRICK_W);
            let dy = self.y - self.y.clamp(b.y, b.y + BRICK_H);
            (dx * dx + dy * dy <= RADIUS * RADIUS).then_some((id, b.x, b.y))
        });
        if let Some((id, bx, by)) = hit {
            if old_y + RADIUS <= by || old_y - RADIUS >= by + BRICK_H {
                self.vy = -self.vy;
                self.y = old_y;
            } else if old_x < bx || old_x > bx + BRICK_W {
                self.vx = -self.vx;
                self.x = old_x;
            } else {
                self.vy = -self.vy;
            }
            world.destroy(id);
            self.score += 1;
            if world.query1::<Brick>().next().is_none() {
                self.phase = Phase::Won;
            }
        }
        if self.y - RADIUS > HEIGHT {
            self.lives -= 1;
            if self.lives == 0 {
                self.phase = Phase::Lost;
            } else {
                self.dock();
            }
        }
    }
}

impl Scene for Breakout {
    fn enter(&mut self, world: &mut World) {
        self.lives = 3;
        self.paddle = WIDTH / 2.;
        self.dock();
        for (row, color) in ROWS.iter().enumerate() {
            for column in 0..9 {
                let entity = world.create();
                world
                    .add(
                        entity,
                        Brick {
                            x: 17. + f64::from(column) * 68.,
                            y: 82. + row as f64 * 24.,
                            color,
                        },
                    )
                    .unwrap();
            }
        }
    }

    fn update(
        &mut self,
        world: &mut World,
        keys: &dyn Keyboard,
        dt: f64,
    ) -> Option<Box<dyn Scene>> {
        if matches!(self.phase, Phase::Won | Phase::Lost) {
            return keys
                .pressed("Space")
                .then(|| Box::new(Self::default()) as Box<dyn Scene>);
        }
        let direction = i32::from(keys.held("ArrowRight")) - i32::from(keys.held("ArrowLeft"));
        self.paddle = (self.paddle + f64::from(direction) * 375. * dt)
            .clamp(PADDLE_HALF, WIDTH - PADDLE_HALF);
        if self.phase == Phase::Ready {
            self.dock();
            if keys.pressed("Space") {
                self.vx = 120.;
                self.vy = -260.;
                self.phase = Phase::Playing;
            }
        } else {
            self.advance(world, dt);
        }
        None
    }

    fn draw(&self, world: &World, c: &mut dyn Canvas, _alpha: f64) {
        c.clear(INK);
        c.text(18., 32., 16., &format!("SCORE  {:02}", self.score), PAPER);
        c.text(518., 32., 16., &format!("LIVES  {}", self.lives), PAPER);
        c.rect(0., CEILING - 1., WIDTH, 1., "#405058");
        for (_, brick) in world.query1::<Brick>() {
            c.rect(brick.x, brick.y, BRICK_W, BRICK_H, brick.color);
        }
        c.rect(
            self.paddle - PADDLE_HALF,
            PADDLE_Y,
            2. * PADDLE_HALF,
            10.,
            PAPER,
        );
        c.circle(self.x, self.y, RADIUS, PAPER);
        let prompt = match self.phase {
            Phase::Ready => "SPACE TO SERVE",
            Phase::Won => "BOARD CLEARED  /  SPACE TO RESTART",
            Phase::Lost => "GAME OVER  /  SPACE TO RESTART",
            Phase::Playing => return,
        };
        c.text(18., 310., 19., prompt, PAPER);
    }
}

#[cfg(target_arch = "wasm32")]
orb_rs::browser_game!(Breakout::default());

#[cfg(test)]
mod tests {
    use super::*;
    struct Space;
    impl Keyboard for Space {
        fn held(&self, _: &str) -> bool {
            false
        }
        fn pressed(&self, code: &str) -> bool {
            code == "Space"
        }
    }

    #[test]
    fn final_brick_wins_and_restart_populates_a_fresh_world() {
        let mut scene = Breakout::default();
        let mut world = World::new();
        scene.enter(&mut world);
        let brick_ids: Vec<_> = world.query1::<Brick>().map(|(id, _)| id).collect();
        for &id in &brick_ids[1..] {
            world.destroy(id);
        }
        scene.phase = Phase::Playing;
        scene.x = 40.;
        scene.y = 82. + BRICK_H + RADIUS + 1.;
        scene.vy = -260.;
        scene.advance(&mut world, 1. / 120.);
        assert_eq!(scene.phase, Phase::Won);
        assert_eq!(scene.score, 1);
        assert_eq!(world.query1::<Brick>().count(), 0);
        let mut next = scene.update(&mut world, &Space, 1. / 120.).unwrap();
        let mut fresh_world = World::new();
        next.enter(&mut fresh_world);
        assert_eq!(fresh_world.query1::<Brick>().count(), 45);
        assert!(!fresh_world.is_alive(brick_ids[0]));
    }

    #[test]
    fn three_misses_end_the_round() {
        let mut scene = Breakout::default();
        let mut world = World::new();
        scene.enter(&mut world);
        for lives in (0..3).rev() {
            scene.update(&mut world, &Space, 1. / 120.);
            assert_eq!(scene.phase, Phase::Playing);
            scene.y = HEIGHT + 20.;
            scene.advance(&mut world, 1. / 120.);
            assert_eq!(scene.lives, lives);
        }
        assert_eq!(scene.phase, Phase::Lost);
    }
}
