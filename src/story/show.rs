//! Animations to display and hide entities.

use crate::scene::{EntityId, Fill, Stroke, Visibility};
use crate::story::{Action, Stage, Story, Timing};
use crate::timeline::Timeline;

// ----- Show -----

#[derive(Debug, Clone, Copy, Default)]
pub struct Show;

impl Action for Show {
    fn apply(&self, id: EntityId, mut stage: Stage) {
        let time = stage.cursor();
        let duration = stage.duration();
        let easing = stage.easing();

        if let Some(mut entity) = stage.scene().get(id) {
            let visibility = entity.get_or_default::<Visibility>();
            let before = visibility.amount.clone();
            let after = Timeline::keyframes(0.0)
                .at(time, 0.0)
                .ease_at(time + duration, 1.0, easing)
                .build();

            entity.visibility(Timeline::branch(time, before, after));
        }
    }
}

// ----- Hide -----

#[derive(Debug, Clone, Copy, Default)]
pub struct Hide;

impl Action for Hide {
    fn apply(&self, id: EntityId, mut stage: Stage) {
        let time = stage.cursor();
        let duration = stage.duration();
        let easing = stage.easing();

        // Fade out from the current opacity.
        if let Some(mut entity) = stage.scene().get(id) {
            let visibility = entity.get_or_default::<Visibility>();
            let before = visibility.amount.clone();
            let from = before.sample(time);
            let after = Timeline::keyframes(from)
                .at(time, from)
                .ease_at(time + duration, 0.0, easing)
                .build();

            entity.visibility(Timeline::branch(time, before, after));
        }
    }
}

// ----- Write -----

/// Width of the writing pen as a fraction of the camera height, so it looks the same
/// at any zoom.
const PEN: f32 = 0.0012;

/// Fraction of the write spent tracing outlines when there is a fill.
const TRACE: f32 = 0.75;

/// Fraction of the write at which the fill starts fading in behind the pen.
const FILL: f32 = 0.3;

/// Traces the outline, then fades the fill in behind it. Filled entities without a
/// stroke get a pen stroke which lifts away as the fill completes.
#[derive(Debug, Clone, Copy, Default)]
pub struct Write;

impl Action for Write {
    fn apply(&self, id: EntityId, mut stage: Stage) {
        let time = stage.cursor();
        let duration = stage.duration();
        let easing = stage.easing();
        let pen = stage.scene().camera().height.clone().map(|h| PEN * h);

        let Some(mut entity) = stage.scene().get(id) else {
            return;
        };

        // A ramp from 0 to 1 over a fraction of the write.
        let ramp = |from: f32, to: f32| {
            Timeline::keyframes(0.0)
                .at(time + from * duration, 0.0)
                .ease_at(time + to * duration, 1.0, easing)
                .build()
        };

        // Opaque for the whole write.
        let visibility = entity.get_or_default::<Visibility>();
        let before = visibility.amount.clone();
        entity = entity.visibility(Timeline::branch(time, before, 1.0));

        // Fade the fill in behind the pen.
        let fill = entity.get::<Fill>().map(|fill| {
            let alpha = Timeline::branch(time, 1.0, ramp(FILL, 1.0));
            let color = fill.color.clone();
            let old = color.clone();
            fill.color = Timeline::dynamic(move |t| {
                let c = old.sample(t);
                c.with_alpha(c.alpha * alpha.sample(t))
            });
            color
        });

        // Trace an existing stroke, or a pen that lifts away and stops drawing at the end.
        match (entity.get::<Stroke>(), fill) {
            (Some(stroke), fill) => {
                let to = if fill.is_some() { TRACE } else { 1.0 };
                stroke.trace = Timeline::branch(time, stroke.trace.clone(), ramp(0.0, to));
            }
            (None, Some(color)) => {
                let lift = Timeline::keyframes(1.0)
                    .at(time + TRACE * duration, 1.0)
                    .ease_at(time + duration, 0.0, easing)
                    .build();
                let mut stroke = Stroke::new(color, pen.multiply(lift));
                stroke.trace =
                    ramp(0.0, TRACE).multiply(Timeline::branch(time + duration, 1.0, 0.0));
                entity.attach(stroke);
            }
            (None, None) => (),
        }
    }
}

// ----- Story -----

impl Story {
    pub fn show(&mut self, id: EntityId) -> &mut Self {
        self.show_slice(&[id])
    }

    pub fn show_all(&mut self) -> &mut Self {
        self.show_slice(&self.scene.entities())
    }

    pub fn show_slice(&mut self, ids: &[EntityId]) -> &mut Self {
        self.apply(Show::default(), ids)
    }

    pub fn write(&mut self, id: EntityId) -> &mut Self {
        self.write_slice(&[id])
    }

    pub fn write_slice(&mut self, ids: &[EntityId]) -> &mut Self {
        self.apply(Write, ids)
    }

    pub fn hide(&mut self, id: EntityId) -> &mut Self {
        self.hide_slice(&[id])
    }

    pub fn hide_all(&mut self) -> &mut Self {
        let ids = self.scene.entities();
        self.apply_with_timing(&Hide, &ids, &Timing::parallel())
    }

    pub fn hide_slice(&mut self, ids: &[EntityId]) -> &mut Self {
        self.apply(Hide, ids)
    }
}
