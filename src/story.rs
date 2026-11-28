//! Sequence tool for actions on entities in a scene

pub mod action;
pub mod color;
pub mod demo;
pub mod morph;
pub mod show;
pub mod transform;

pub use action::{Action, Stage, Target, Timing};
pub use show::{Hide, Show};

use crate::{
    scene::{EntityId, Playback, Scene},
    timeline::Easing,
};

// ----- Story -----

/// A story is an optional utility to sequence animations within a scene.
/// Create it from a Scene using the `.story()` function.
pub struct Story {
    scene: Scene,
    cursor: f32,
    prev_cursor: Option<f32>,

    // Track the marks that have been made.
    marks: Vec<(String, f32)>,
}

impl Story {
    pub fn wait(&mut self, time: f32) -> &mut Self {
        self.prev_cursor = Some(self.cursor);

        // Disallow negative waits.
        self.cursor += time.max(0.0);
        self
    }

    pub fn apply_with_timing<T: Action>(
        &mut self,
        action: &T,
        ids: &[EntityId],
        timing: &Timing,
    ) -> &mut Self {
        // Specified target takes precedent, but usually None.
        let target = timing.target.unwrap_or(T::target());
        let start = self.cursor;
        let starts = timing.schedule(self.scene.hierarchy(), ids, target, start);

        for &(id, t) in starts.iter() {
            let stage = Stage::new(&mut self.scene, t, timing.duration, timing.easing);
            action.apply(id, stage);
        }

        if let Some(&(_, last)) = starts.last() {
            self.cursor = last + timing.duration;
        }
        self.prev_cursor = Some(start);

        self
    }

    /// Apply an action with the default timing.
    pub fn apply(&mut self, action: impl Action, ids: &[EntityId]) -> &mut Self {
        self.apply_with_timing(&action, ids, &Timing::default())
    }

    // Moves the cursor to the last position to enable simultaneous animations.
    pub fn together(&mut self) -> &mut Self {
        if let Some(prev_cursor) = self.prev_cursor {
            self.cursor = prev_cursor;
            self.prev_cursor = None;
        }

        self
    }

    // Start the next animation with an offset from the previous.
    pub fn delay(&mut self, delay: f32) -> &mut Self {
        self.together().wait(delay)
    }

    pub fn clear(&mut self) -> &mut Self {
        let timing = Timing {
            step: 0.0,
            group_step: 0.0,
            duration: 0.0,
            easing: Easing::Step,
            target: Some(Target::Leaves),
        };
        self.apply_with_timing(&Hide, &self.scene.entities(), &timing)
    }

    pub fn mark(&mut self, name: &str) -> &mut Self {
        self.marks.push((name.into(), self.cursor));
        self
    }
}

impl Scene {
    /// Creates a new story using this scene.
    pub fn story(self) -> Story {
        Story {
            scene: self,
            cursor: 0.0,
            prev_cursor: None,
            marks: Vec::new(),
        }
    }
}

impl From<Story> for Playback {
    fn from(story: Story) -> Playback {
        Playback::new(story.scene, Some(story.cursor), None, Some(story.marks))
    }
}
