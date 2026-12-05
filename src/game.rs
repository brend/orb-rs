//! Scene lifecycle and the host services available to game code.
use crate::World;

/// Keys are physical browser KeyboardEvent.code names, such as "KeyA" or "Space".
pub trait Keyboard {
    fn held(&self, code: &str) -> bool;
    /// True for one simulation tick, including a tap between ticks.
    fn pressed(&self, code: &str) -> bool;
}

/// Coordinates and font sizes are in logical canvas pixels. Text uses a left baseline.
pub trait Canvas {
    fn clear(&mut self, color: &str);
    fn rect(&mut self, x: f64, y: f64, width: f64, height: f64, color: &str);
    fn circle(&mut self, x: f64, y: f64, radius: f64, color: &str);
    fn text(&mut self, x: f64, baseline: f64, size: f64, text: &str, color: &str);
}

pub trait Scene {
    /// Called once with this scene's new, empty world before update or draw.
    fn enter(&mut self, _world: &mut World) {}
    /// Return a scene to replace this one after the current fixed step.
    fn update(
        &mut self,
        world: &mut World,
        keys: &dyn Keyboard,
        seconds: f64,
    ) -> Option<Box<dyn Scene>>;
    /// alpha is the fraction of a fixed step accumulated since the last update.
    fn draw(&self, world: &World, canvas: &mut dyn Canvas, alpha: f64);
}

pub struct Game {
    scene: Box<dyn Scene>,
    world: World,
}

impl Game {
    pub fn new(mut scene: Box<dyn Scene>) -> Self {
        let mut world = World::new();
        scene.enter(&mut world);
        Self { scene, world }
    }

    pub fn update(&mut self, keys: &dyn Keyboard, seconds: f64) {
        if let Some(next) = self.scene.update(&mut self.world, keys, seconds) {
            *self = Self::new(next);
        }
    }

    pub fn draw(&self, canvas: &mut dyn Canvas, alpha: f64) {
        self.scene.draw(&self.world, canvas, alpha);
    }
}
