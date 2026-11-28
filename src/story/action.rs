//! An action is a predefined animation which can be applied to a scene.

use crate::{
    scene::{EntityId, Hierarchy, Scene},
    timeline::Easing,
};

// ----- Action -----

#[derive(Debug, Clone, Copy, Default)]
pub enum Target {
    #[default]
    Roots,
    Leaves,
}

/// An action is a predefined animation that can be applied to an entity at
/// a specific time. Actions may create new entities, or otherwise modify the
/// scene as needed to implement their desired behavior.
pub trait Action {
    /// Apply the action to a specific entity. This should not split groups, as this should be
    /// handled by story, which can choose to respect or ignore the desired target.
    fn apply(&self, id: EntityId, stage: Stage<'_>);

    /// Determines how the action should be split. Can be overriden on application.
    fn target() -> Target {
        Target::Leaves
    }
}

// ----- Timing -----

/// Defines the timing for how an action is applied. This is not seen by actions, but instead
/// applied by the story.
pub struct Timing {
    pub step: f32,
    pub group_step: f32,
    pub duration: f32,
    pub easing: Easing,

    // Optional override for the target of the action.
    pub target: Option<Target>,
}

impl Default for Timing {
    fn default() -> Self {
        Self {
            step: 0.1,
            group_step: 0.9,
            duration: 0.9,
            easing: Easing::CubicInOut,
            target: None,
        }
    }
}

impl Timing {
    /// Everything animates at once. No stagger at either level, and groups are not split,
    /// so an already-flat entity list is applied exactly once per entity.
    pub fn parallel() -> Self {
        Self {
            step: 0.0,
            group_step: 0.0,
            duration: 0.9,
            easing: Easing::CubicInOut,
            target: Some(Target::Roots),
        }
    }

    /// Start times, beginning at `start`, of each entity the action is applied to. Groups split
    /// into their children when targeting leaves. Each animation lasts `duration`, so the
    /// run ends at the last start plus `duration`.
    pub fn schedule(
        &self,
        h: &Hierarchy,
        ids: &[EntityId],
        target: Target,
        start: f32,
    ) -> Vec<(EntityId, f32)> {
        let mut starts = Vec::new();
        self.schedule_from(h, ids, target, start, &mut starts);
        starts
    }

    /// Pushes starts beginning at `t` and returns the start of the last leaf.
    fn schedule_from(
        &self,
        h: &Hierarchy,
        ids: &[EntityId],
        target: Target,
        mut t: f32,
        starts: &mut Vec<(EntityId, f32)>,
    ) -> f32 {
        for (i, &id) in ids.iter().enumerate() {
            let split = matches!(target, Target::Leaves) && h.has_children(id);
            if split {
                t = self.schedule_from(h, &h.children(id), target, t, starts);
            } else {
                starts.push((id, t));
            }

            if i + 1 < ids.len() {
                t += if split { self.group_step } else { self.step };
            }
        }

        t
    }
}

// ----- Stage -----

/// A stage is the context that an action need to apply an action.
pub struct Stage<'a> {
    scene: &'a mut Scene,
    cursor: f32,
    duration: f32,
    easing: Easing,
}

impl<'a> Stage<'a> {
    pub fn new(scene: &'a mut Scene, cursor: f32, duration: f32, easing: Easing) -> Self {
        Self {
            scene,
            cursor,
            duration,
            easing,
        }
    }

    pub fn scene(&mut self) -> &mut Scene {
        self.scene
    }

    pub fn cursor(&self) -> f32 {
        self.cursor
    }

    pub fn duration(&self) -> f32 {
        self.duration
    }

    pub fn easing(&self) -> Easing {
        self.easing
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schedule_staggers_leaves_and_groups() {
        let mut scene = Scene::new();
        let [a, b, c, d] = [(); 4].map(|_| scene.create().id());
        let g1 = scene.group().add(a).add(b).id();
        let g2 = scene.group().add(c).add(d).id();

        let starts = Timing::default().schedule(scene.hierarchy(), &[g1, g2], Target::Leaves, 0.0);
        let expected = [(a, 0.0), (b, 0.1), (c, 1.0), (d, 1.1)];
        assert_eq!(starts.len(), expected.len());
        for ((id, t), (eid, et)) in starts.into_iter().zip(expected) {
            assert_eq!(id, eid);
            assert!((t - et).abs() < 1e-6, "{t} != {et}");
        }

        let roots = Timing::default().schedule(scene.hierarchy(), &[g1, g2], Target::Roots, 0.0);
        assert_eq!(roots, vec![(g1, 0.0), (g2, 0.1)]);
    }
}
