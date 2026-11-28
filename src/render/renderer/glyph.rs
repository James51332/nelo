//! Tool for rendering glyphs.

use crate::render::renderer::spline::{opacity, trace};
use crate::render::{Encoder, FillBuilder, MeshVertex, Polyline, RenderCommand};
use crate::scene::{Fill, Glyph, Scene};
use glam::Vec2;

/// Renders a set of contours. The fill covers every contour, and the stroke draws its
/// traced fraction of each.
pub(crate) fn glyphs(batch: &mut Encoder, scene: &Scene, time: f32, _size: (u32, u32)) {
    let items = scene.view::<Glyph>();
    items.into_iter().for_each(|(id, glyph)| {
        // Visibility short circuit
        let visibility = scene.component(id);
        let opacity = opacity(visibility, time);
        if opacity <= 0.005 {
            return;
        }

        // World position.
        let affine = scene.world_transform(id, time);

        // No fill and no stroke short circuit.
        let fill = scene.component::<Fill>(id);
        let stroke = scene.component(id);
        if fill.is_none() && stroke.is_none() {
            return;
        }

        // Convert the splines into polylines.
        let scale = scene.sample_height(time);
        let flatten = |trace| -> Vec<(Polyline, bool)> {
            let contours = glyph.contours.iter();
            let map = |s| {
                (
                    Polyline::from_spline(s, affine, scale, time, trace),
                    s.close.sample(time),
                )
            };
            contours.map(map).collect()
        };
        let trace = trace(stroke, time);
        let polylines = flatten(1.0);

        // Get the z-index.
        let z_index = visibility.map_or(0.0, |v| v.z_index.sample(time));

        // Handle filled glyphs.
        if let Some(fill) = fill {
            let mut color = fill.color.sample(time);
            color.alpha *= opacity;
            let map = |pos| MeshVertex::new(pos, Vec2::ZERO, color);

            // Build the mesh geometry.
            let mut builder = FillBuilder::default();
            for (polyline, close) in polylines.iter() {
                let mut points = polyline.points().iter();
                if let Some(pair) = points.next() {
                    builder.begin_subpath(map(pair.1));
                    points.for_each(|pair| builder.line_to(map(pair.1)));
                    builder.end_subpath(*close);
                }
            }

            // Submit the command.
            match builder.finish() {
                Ok(command) => batch.add_command(id, command, z_index),
                Err(e) => log::error!("Failed to tesselate glyph: {e}"),
            };
        }

        // Then submit each splines geometry if we have a stroke.
        if stroke.is_some() && trace > 0.0 {
            let traced = if trace >= 0.999 {
                polylines
            } else {
                flatten(trace)
            };
            for (polyline, close) in traced.into_iter() {
                // Don't fill this since we've handle manually.
                let close = close && trace >= 0.999;
                let commands =
                    RenderCommand::polyline(polyline, close, time, None, stroke, opacity);

                // Submit them.
                for command in commands.into_iter() {
                    batch.add_command(id, command, z_index);
                }
            }
        }
    });
}
